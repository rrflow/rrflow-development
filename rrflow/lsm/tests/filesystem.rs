use rrflow_lsm::filesystem::{AnchoredPath, OpenOptions, SourceLeaf};
use std::io::{Read, Write};

#[test]
fn metadata_never_reports_absence_during_atomic_replacement() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Barrier,
    };
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let published = anchor.join("published");
    let pending = anchor.join("pending");
    std::fs::write(fixture.path().join("published"), b"first").unwrap();
    let finished = AtomicBool::new(false);
    let ready = Barrier::new(5);
    std::thread::scope(|scope| {
        let mut readers = Vec::new();
        for _ in 0..4 {
            readers.push(scope.spawn(|| {
                ready.wait();
                let mut looks = 0;
                let mut absent = None;
                while !finished.load(Ordering::Acquire) {
                    match published.metadata() {
                        Ok(metadata) => {
                            assert!(metadata.is_file());
                            looks += 1;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                            absent = Some(error);
                            break;
                        }
                        Err(_) => {}
                    }
                }
                (looks, absent)
            }));
        }
        ready.wait();
        let written = (|| -> std::io::Result<()> {
            for _ in 0..5_000 {
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&pending)?;
                file.write_all(b"next")?;
                drop(file);
                pending.rename_to(&published)?;
            }
            Ok(())
        })();
        finished.store(true, Ordering::Release);
        written.unwrap();
        for reader in readers {
            let (looks, absent) = reader.join().unwrap();
            assert!(
                absent.is_none(),
                "published metadata falsely absent: {absent:?}"
            );
            assert!(looks > 0);
        }
    });
}

#[test]
fn replacement_keeps_open_readers_valid_and_publishes_new_bytes() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let published = anchor.join("published");
    let pending = anchor.join("pending");
    std::fs::write(fixture.path().join("published"), b"first").unwrap();
    let mut first_reader = published.open_read().unwrap();
    std::fs::write(fixture.path().join("pending"), b"second").unwrap();
    pending.rename_to(&published).unwrap();
    assert_eq!(published.read().unwrap(), b"second");
    assert!(first_reader.metadata().unwrap().is_file());
    let mut second_reader = published.open_read().unwrap();
    std::fs::write(fixture.path().join("pending"), b"third").unwrap();
    pending.rename_to(&published).unwrap();
    assert_eq!(published.read().unwrap(), b"third");
    let mut first = Vec::new();
    first_reader.read_to_end(&mut first).unwrap();
    assert_eq!(first, b"first");
    let mut second = Vec::new();
    second_reader.read_to_end(&mut second).unwrap();
    assert_eq!(second, b"second");
    assert!(!pending.try_exists().unwrap());
}

#[test]
fn directory_publication_retains_contents_and_exclusive_winner() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let pending = anchor.join("pending");
    pending.create_dir().unwrap();
    std::fs::write(fixture.path().join("pending/value"), b"retained").unwrap();
    let published = anchor.join("published");
    pending.rename_to(&published).unwrap();
    assert_eq!(published.join("value").read().unwrap(), b"retained");
    pending.create_dir().unwrap();
    assert_eq!(
        pending.rename_new_to(&published).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert!(pending.metadata().unwrap().is_dir());
    assert_eq!(published.join("value").read().unwrap(), b"retained");
}

#[cfg(windows)]
#[test]
fn exclusive_publication_preserves_a_winner_without_delete_sharing() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    std::fs::write(fixture.path().join("winner"), b"winner").unwrap();
    std::fs::write(fixture.path().join("pending"), b"candidate").unwrap();
    let mut held = std::fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(fixture.path().join("winner"))
        .unwrap();
    assert_eq!(
        anchor
            .join("pending")
            .rename_new_to(&anchor.join("winner"))
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::AlreadyExists
    );
    let mut bytes = Vec::new();
    held.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"winner");
    assert_eq!(anchor.join("pending").read().unwrap(), b"candidate");
}

#[test]
fn source_observation_binds_native_object_without_moving_the_read_cursor() {
    use rrflow_lsm::filesystem::SourceKind;
    use std::io::Seek;
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    std::fs::write(fixture.path().join("source"), b"actual file bytes").unwrap();
    let path = anchor.join("source");
    let before = path.source_observation().unwrap();
    let mut file = path.open_read().unwrap();
    let mut first = [0; 3];
    file.read_exact(&mut first).unwrap();
    assert_eq!(first, *b"act");
    assert_eq!(path.source_observation_for_file(&file).unwrap(), before);
    assert_eq!(file.stream_position().unwrap(), 3);
    assert_eq!(before.kind(), SourceKind::File);
    assert_eq!(before.bytes(), 17);
    assert_eq!(
        before.revision_sha256().unwrap(),
        path.source_observation()
            .unwrap()
            .revision_sha256()
            .unwrap()
    );
    assert_eq!(
        anchor.source_observation().unwrap().kind(),
        SourceKind::Directory
    );
}

#[test]
fn source_observation_detects_replacement_with_equal_length_and_mtime() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let source = fixture.path().join("source");
    std::fs::write(&source, b"before").unwrap();
    let modified = std::fs::metadata(&source).unwrap().modified().unwrap();
    let before = anchor.join("source").source_observation().unwrap();
    // Retain the old object under another name to prevent inode/file-ID reuse.
    std::fs::rename(&source, fixture.path().join("retained")).unwrap();
    std::fs::write(&source, b"after!").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&source)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(modified))
        .unwrap();
    assert_eq!(
        std::fs::metadata(&source).unwrap().modified().unwrap(),
        modified
    );
    let after = anchor.join("source").source_observation().unwrap();
    assert_eq!(before.bytes(), after.bytes());
    assert_ne!(
        before.object_identity_sha256().unwrap(),
        after.object_identity_sha256().unwrap()
    );
    assert_ne!(
        before.revision_sha256().unwrap(),
        after.revision_sha256().unwrap()
    );
    let retained = anchor.join("retained").open_read().unwrap();
    assert_eq!(
        anchor
            .join("source")
            .source_observation_for_file(&retained)
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn native_directory_identity_survives_child_creation_but_detects_replacement() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let path = fixture.path().join("engram");
    std::fs::create_dir(&path).unwrap();
    let before = anchor.join("engram").source_observation().unwrap();
    std::fs::write(path.join("new-child"), b"new").unwrap();
    let changed = anchor.join("engram").source_observation().unwrap();
    assert_eq!(
        before.object_identity_sha256().unwrap(),
        changed.object_identity_sha256().unwrap()
    );
    std::fs::rename(&path, fixture.path().join("retained-engram")).unwrap();
    std::fs::create_dir(&path).unwrap();
    let replacement = anchor.join("engram").source_observation().unwrap();
    assert_ne!(
        before.object_identity_sha256().unwrap(),
        replacement.object_identity_sha256().unwrap()
    );
}

#[test]
fn source_observation_rejects_racy_reuse_and_detects_a_timestamp_preserved_edit() {
    use std::time::{Duration, SystemTime};
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let source = fixture.path().join("source");
    std::fs::write(&source, b"before").unwrap();
    let modified = std::fs::metadata(&source).unwrap().modified().unwrap();
    let before = anchor.join("source").source_observation().unwrap();
    let observed_at = SystemTime::now();
    assert!(!before.predates(observed_at, Duration::ZERO));
    assert!(!before.predates(observed_at, Duration::from_secs(2)));
    // This is native timestamp characterization, not a production retry loop.
    // Coarse/unknown filesystems must force engine content revalidation instead.
    std::thread::sleep(Duration::from_millis(30));
    let mut writer = std::fs::File::options().write(true).open(&source).unwrap();
    writer.write_all(b"after!").unwrap();
    writer
        .set_times(std::fs::FileTimes::new().set_modified(modified))
        .unwrap();
    writer.sync_all().unwrap();
    drop(writer);
    let after = anchor.join("source").source_observation().unwrap();
    assert_eq!(
        std::fs::metadata(&source).unwrap().modified().unwrap(),
        modified
    );
    assert_eq!(before.bytes(), after.bytes());
    assert_ne!(
        before.revision_sha256().unwrap(),
        after.revision_sha256().unwrap()
    );
}

#[test]
fn source_observation_retains_escape_and_hard_link_denial() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(fixture.path().join("outside"), b"outside").unwrap();
    let anchor = AnchoredPath::open_root(&root).unwrap();
    assert!(anchor.join("../outside").source_observation().is_err());
    std::fs::hard_link(fixture.path().join("outside"), root.join("linked")).unwrap();
    assert_eq!(
        anchor
            .join("linked")
            .source_observation()
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::PermissionDenied
    );
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "required native CI attaches and cleans a test-owned APFS image"]
fn mounted_volume_crossing_is_denied_before_any_effect() {
    use std::os::unix::fs::MetadataExt;
    assert_eq!(
        std::env::var("RRFLOW_PRIVATE_MOUNT_FIXTURE").as_deref(),
        Ok("1")
    );
    let fixture = std::path::PathBuf::from(std::env::var_os("RRFLOW_MAC_MOUNT_FIXTURE").unwrap());
    let root = fixture.join("project");
    let mount = root.join("mounted");
    let anchor = AnchoredPath::open_root(&root).unwrap();
    let device = std::fs::metadata(&root).unwrap().dev();
    // The outer runner owns bounded execution and detaches this exact image,
    // including on panic or process death. No developer volume is involved.
    assert!(std::process::Command::new("/usr/bin/hdiutil")
        .args([
            "attach",
            "-nobrowse",
            "-noautoopen",
            "-owners",
            "on",
            "-mountpoint"
        ])
        .arg(&mount)
        .arg("-quiet")
        .arg(fixture.join("fixture.sparseimage"))
        .status()
        .unwrap()
        .success());
    assert_ne!(std::fs::metadata(&mount).unwrap().dev(), device);
    let sentinel = mount.join("sentinel");
    std::fs::write(&sentinel, b"outside").unwrap();
    assert_eq!(
        anchor.join("mounted").source_leaf().unwrap(),
        SourceLeaf::Mount
    );
    let target = anchor.join("mounted/sentinel");
    assert_eq!(
        target.open_read().unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert!(OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&target)
        .is_err());
    assert!(anchor.join("mounted/new").create_dir().is_err());
    assert!(target.remove_file().is_err());
    std::fs::write(root.join("pending"), b"owned").unwrap();
    assert!(anchor.join("pending").rename_to(&target).is_err());
    assert_eq!(std::fs::read(&sentinel).unwrap(), b"outside");
    assert!(!mount.join("new").exists());
    assert_eq!(anchor.join("pending").read().unwrap(), b"owned");
}

#[test]
fn lexical_escape_and_hard_link_denial_preserve_outside_bytes() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    std::fs::create_dir(&root).unwrap();
    let outside = fixture.path().join("outside");
    std::fs::write(&outside, b"outside sentinel").unwrap();
    let anchor = AnchoredPath::open_root(&root).unwrap();
    for escaped in [anchor.join("../outside"), anchor.join(&outside)] {
        assert!(escaped.read().is_err());
        assert!(OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&escaped)
            .is_err());
    }
    std::fs::hard_link(&outside, root.join("linked")).unwrap();
    let linked = anchor.join("linked");
    let error = linked.read().unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(error.to_string().contains("observed=2"));
    assert!(error.to_string().contains("\"linked\""));
    assert!(!error
        .to_string()
        .contains(&root.to_string_lossy().to_string()));
    assert!(OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&linked)
        .is_err());
    assert_eq!(std::fs::read(&outside).unwrap(), b"outside sentinel");
}

#[cfg(unix)]
#[test]
fn unlinked_open_handle_is_distinguished_without_relaxing_admission() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let name = fixture.path().join("unlinked");
    std::fs::write(&name, b"retained bytes").unwrap();
    let file = std::fs::File::open(&name).unwrap();
    std::fs::remove_file(&name).unwrap();
    let error = anchor
        .join("unlinked")
        .open_file_with(|_, _| Ok(file))
        .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(error.to_string().contains("observed=0"));
    assert!(error.to_string().contains("\"unlinked\""));
}

#[test]
fn root_replacement_cannot_redirect_a_retained_authority() {
    let fixture = tempfile::tempdir().unwrap();
    let original = fixture.path().join("original");
    let retained = fixture.path().join("retained");
    std::fs::create_dir(&original).unwrap();
    let anchor = AnchoredPath::open_root(&original).unwrap();
    match std::fs::rename(&original, &retained) {
        Ok(()) => {
            std::fs::create_dir(&original).unwrap();
            std::fs::write(original.join("sentinel"), b"replacement").unwrap();
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&anchor.join("owned"))
                .unwrap();
            file.write_all(b"authorized").unwrap();
            assert!(!original.join("owned").exists());
            assert_eq!(
                std::fs::read(retained.join("owned")).unwrap(),
                b"authorized"
            );
            assert_eq!(
                std::fs::read(original.join("sentinel")).unwrap(),
                b"replacement"
            );
        }
        Err(error) => {
            // Windows directory capabilities deny deletion/renaming while held.
            #[cfg(not(windows))]
            panic!("unexpected rename denial: {error}");
            #[cfg(windows)]
            {
                assert!(matches!(error.raw_os_error(), Some(5 | 32)));
                drop(anchor);
                std::fs::rename(&original, &retained).unwrap();
            }
        }
    }
}

#[test]
fn opened_file_remains_the_validated_object_after_name_replacement() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    std::fs::write(fixture.path().join("value"), b"original").unwrap();
    let mut file = anchor.join("value").open_read().unwrap();
    std::fs::rename(fixture.path().join("value"), fixture.path().join("prior")).unwrap();
    std::fs::write(fixture.path().join("value"), b"replacement").unwrap();
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"original");
}

#[cfg(unix)]
#[test]
fn symlink_components_and_nonregular_leaves_are_denied() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    let outside = fixture.path().join("outside");
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("sentinel"), b"outside").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("linked")).unwrap();
    let anchor = AnchoredPath::open_root(&root).unwrap();
    assert!(anchor.join("linked/sentinel").read().is_err());
    assert!(anchor.join("linked/created").create_dir().is_err());
    assert!(anchor.join("linked/sentinel").remove_file().is_err());
    assert!(AnchoredPath::open_root(&root.join("linked")).is_err());
    assert_eq!(std::fs::read(outside.join("sentinel")).unwrap(), b"outside");
    assert_eq!(std::fs::read_dir(outside).unwrap().count(), 1);
    assert!(anchor.open_read().is_err());
}

#[test]
fn failed_publication_cleans_only_the_temporary_file_it_created() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let temporary = anchor.join("pending");
    let target = anchor.join("directory");
    target.create_dir().unwrap();
    assert!(rrflow_lsm::filesystem::persist_rename(&temporary, &target, b"candidate").is_err());
    assert!(!temporary.try_exists().unwrap());
    assert!(target.metadata().unwrap().is_dir());
    std::fs::write(fixture.path().join("pending"), b"another owner").unwrap();
    assert!(rrflow_lsm::filesystem::persist_rename(&temporary, &target, b"candidate").is_err());
    assert_eq!(temporary.read().unwrap(), b"another owner");
}

#[test]
fn exclusive_publication_and_cleanup_remain_under_retained_ancestors() {
    let fixture = tempfile::tempdir().unwrap();
    let nested = fixture.path().join("parent/child");
    std::fs::create_dir_all(&nested).unwrap();
    let anchor = AnchoredPath::open_root(&nested).unwrap();
    let temporary = anchor.join("temporary");
    let winner = anchor.join("winner");
    std::fs::write(nested.join("temporary"), b"candidate").unwrap();
    std::fs::write(nested.join("winner"), b"winner").unwrap();
    assert_eq!(
        temporary.rename_new_to(&winner).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert_eq!(winner.read().unwrap(), b"winner");
    #[cfg(windows)]
    {
        let error = std::fs::rename(
            fixture.path().join("parent"),
            fixture.path().join("replaced"),
        )
        .unwrap_err();
        #[cfg(windows)]
        assert!(matches!(error.raw_os_error(), Some(5 | 32)));
    }
    temporary.remove_file().unwrap();
    assert_eq!(winner.read().unwrap(), b"winner");
}

#[cfg(windows)]
#[test]
fn junction_substitution_denies_read_create_publication_and_cleanup() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    let outside = fixture.path().join("outside");
    std::fs::create_dir_all(root.join("child")).unwrap();
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("sentinel"), b"outside").unwrap();
    let anchor = AnchoredPath::open_root(&root).unwrap();
    std::fs::rename(root.join("child"), root.join("original-child")).unwrap();
    let result = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", "New-Item -ItemType Junction -Path $env:RRFLOW_TEST_LINK -Target $env:RRFLOW_TEST_TARGET -ErrorAction Stop | Out-Null"])
        .env("RRFLOW_TEST_LINK", root.join("child")).env("RRFLOW_TEST_TARGET", &outside).output().unwrap();
    assert!(
        result.status.success(),
        "junction fixture failed: {result:?}"
    );
    let child = anchor.join("child");
    assert_eq!(child.source_leaf().unwrap(), SourceLeaf::Symlink);
    assert!(child.join("sentinel").source_leaf().is_err());
    assert!(child.join("sentinel").read().is_err());
    assert!(OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&child.join("sentinel"))
        .is_err());
    assert!(child.join("new").create_dir().is_err());
    assert!(child.join("sentinel").remove_file().is_err());
    std::fs::write(root.join("pending"), b"owned").unwrap();
    assert!(anchor
        .join("pending")
        .rename_to(&child.join("sentinel"))
        .is_err());
    assert_eq!(std::fs::read(outside.join("sentinel")).unwrap(), b"outside");
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
    assert_eq!(anchor.join("pending").read().unwrap(), b"owned");
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "required native CI runs this in a private privileged mount namespace"]
fn bind_mount_crossing_is_denied_before_any_effect() {
    assert_eq!(
        std::env::var("RRFLOW_PRIVATE_MOUNT_FIXTURE").as_deref(),
        Ok("1"),
        "use scripts/ci/run_filesystem_containment.py"
    );
    assert_ne!(
        std::fs::read_link("/proc/self/ns/mnt").unwrap(),
        std::fs::read_link("/proc/1/ns/mnt").unwrap()
    );
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    let outside = fixture.path().join("outside");
    let mount = root.join("mounted");
    std::fs::create_dir_all(&mount).unwrap();
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("sentinel"), b"outside").unwrap();
    let anchor = AnchoredPath::open_root(&root).unwrap();
    assert!(std::process::Command::new("mount")
        .arg("--bind")
        .arg(&outside)
        .arg(&mount)
        .status()
        .unwrap()
        .success());
    struct Unmount(std::path::PathBuf);
    impl Drop for Unmount {
        fn drop(&mut self) {
            assert!(std::process::Command::new("umount")
                .arg(&self.0)
                .status()
                .unwrap()
                .success());
        }
    }
    let _unmount = Unmount(mount);
    assert_eq!(
        anchor.join("mounted").source_leaf().unwrap(),
        SourceLeaf::Mount
    );
    let target = anchor.join("mounted/sentinel");
    assert_eq!(
        target.open_read().unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert!(OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&target)
        .is_err());
    assert!(anchor.join("mounted/new").create_dir().is_err());
    assert!(target.remove_file().is_err());
    std::fs::write(root.join("pending"), b"owned").unwrap();
    assert!(anchor.join("pending").rename_to(&target).is_err());
    assert_eq!(std::fs::read(outside.join("sentinel")).unwrap(), b"outside");
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
    assert_eq!(anchor.join("pending").read().unwrap(), b"owned");
}

#[test]
fn source_leaf_preserves_ordinary_observations_and_denies_hardlink_aliases() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    std::fs::create_dir(&root).unwrap();
    let anchor = AnchoredPath::open_root(&root).unwrap();
    std::fs::write(root.join("source"), b"ordinary source").unwrap();
    let path = anchor.join("source");
    assert_eq!(
        path.source_leaf().unwrap(),
        SourceLeaf::Ordinary(path.source_observation().unwrap())
    );
    assert_eq!(
        anchor.source_leaf().unwrap(),
        SourceLeaf::Ordinary(anchor.source_observation().unwrap())
    );
    assert!(anchor.join("../outside").source_leaf().is_err());
    std::fs::hard_link(root.join("source"), fixture.path().join("alias")).unwrap();
    assert!(path.source_leaf().is_err());
    assert!(path.open_read().is_err());
}

#[cfg(unix)]
#[test]
fn source_leaf_records_dangling_loop_and_socket_without_following_or_opening_content() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    std::os::unix::fs::symlink("missing", fixture.path().join("dangling")).unwrap();
    std::os::unix::fs::symlink("loop", fixture.path().join("loop")).unwrap();
    let socket = std::os::unix::net::UnixListener::bind(fixture.path().join("socket")).unwrap();
    for name in ["dangling", "loop"] {
        assert_eq!(
            anchor.join(name).source_leaf().unwrap(),
            SourceLeaf::Symlink
        );
        assert!(anchor.join(name).open_read().is_err());
    }
    assert_eq!(
        anchor.join("socket").source_leaf().unwrap(),
        SourceLeaf::Special
    );
    assert!(anchor.join("socket").open_read().is_err());
    drop(socket);
}

#[test]
fn a_tree_is_removed_whole_and_a_directory_only_when_it_is_empty() {
    let fixture = tempfile::tempdir().unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    let nested = fixture.path().join("tree").join("a").join("b");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("file"), b"data").unwrap();
    std::fs::write(fixture.path().join("beside"), b"kept").unwrap();
    assert!(anchor.join("tree").remove_dir().is_err());
    assert!(nested.join("file").is_file());
    anchor.join("tree").remove_tree().unwrap();
    assert!(!fixture.path().join("tree").exists());
    assert_eq!(
        std::fs::read(fixture.path().join("beside")).unwrap(),
        b"kept"
    );
    assert!(anchor.join("beside").remove_dir().is_err());
    assert_eq!(
        anchor.join("tree").remove_tree().unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[cfg(unix)]
#[test]
fn a_link_in_a_tree_stops_its_removal_and_is_never_followed() {
    let fixture = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("theirs"), b"kept").unwrap();
    let tree = fixture.path().join("tree");
    std::fs::create_dir(&tree).unwrap();
    std::os::unix::fs::symlink(outside.path(), tree.join("linked")).unwrap();
    let anchor = AnchoredPath::open_root(fixture.path()).unwrap();
    assert!(anchor.join("tree").remove_tree().is_err());
    assert_eq!(
        std::fs::read(outside.path().join("theirs")).unwrap(),
        b"kept"
    );
}
