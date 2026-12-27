//! The installed project's Git branches, read from its `.git` directory.
//!
//! Names and commit ids only: `HEAD`, loose refs, `packed-refs`, the branch
//! sections of `config`, and the `HEAD` of each worktree the repository
//! records. No Git command runs and no object is opened. Every path is joined
//! under the project's admitted root; a `.git` that is a file points out of
//! the project and is refused, not followed.

use super::*;
use rrd_contract::{
    DeveloperFeature, ProjectBranch, ProjectBranches, ProjectHead, ProjectRemoteBranch,
    ProjectWorktree, ReadProjectBranches, RequestContext, MAX_PROJECT_BRANCHES,
    MAX_PROJECT_BRANCH_NAME_BYTES,
};
use rrflow_kv::filesystem::AnchoredPath;

const MAX_SMALL_FILE_BYTES: u64 = 64 * 1024;
const MAX_PACKED_REFS_BYTES: u64 = 32 * 1024 * 1024;
const MAX_REF_DEPTH: usize = 16;
const MAX_REF_FILES: usize = 65_536;

impl RrdEngine {
    pub fn read_project_branches(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ReadProjectBranches,
        context: &RequestContext,
        now: u64,
    ) -> Result<ProjectBranches> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize(
            session_id,
            token,
            SecurityAction::DeveloperFeatureUse,
            now,
            context.request_id.as_str(),
            context.operation_id.as_str(),
        )?;
        let scope = self.query_scope(&request.scope)?;
        self.require_developer_feature(&scope, DeveloperFeature::ProjectBranches, now)?;
        let root = self.installed_project_root.as_ref().ok_or_else(|| {
            ServiceError::Contract("only an installed project has branches to read".into())
        })?;
        let branches = read_branches(root, &request.scope, now)?;
        branches
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        Ok(branches)
    }
}

pub(in crate::engine) fn read_branches(
    root: &AnchoredPath,
    scope: &str,
    now: u64,
) -> Result<ProjectBranches> {
    let git = root.join(".git");
    let none = || ProjectBranches {
        scope: scope.to_owned(),
        repository: false,
        head: None,
        branches: Vec::new(),
        remote_branches: Vec::new(),
        worktrees: Vec::new(),
        truncated: false,
        read_at_unix_ms: now,
    };
    match git.metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(none()),
        Err(error) => return Err(unreadable(".git", &error)),
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => {
            return Err(ServiceError::Contract(
                "the project's .git is a pointer to a repository outside the project (a linked worktree); it is not followed".into(),
            ))
        }
    }
    if exists(&git.join("reftable"))? {
        return Err(ServiceError::Contract(
            "the project's repository keeps its branches in the reftable format, which this read does not understand".into(),
        ));
    }

    let mut refs = BTreeMap::new();
    if let Some(packed) = read_bounded(&git.join("packed-refs"), MAX_PACKED_REFS_BYTES)? {
        parse_packed_refs(&packed, &mut refs);
    }
    let mut files = 0usize;
    for area in ["refs/heads", "refs/remotes"] {
        walk_refs(&git.join(area), area, 0, &mut files, &mut refs)?;
    }

    let head =
        read_bounded(&git.join("HEAD"), MAX_SMALL_FILE_BYTES)?.map(|text| parse_head(&text, &refs));
    let current = head.as_ref().and_then(|head| head.branch.clone());
    let upstreams = read_bounded(&git.join("config"), MAX_SMALL_FILE_BYTES * 16)?
        .map(|text| parse_upstreams(&text))
        .unwrap_or_default();

    let mut branches = Vec::new();
    let mut remote_branches = Vec::new();
    for (name, commit) in &refs {
        if let Some(branch) = name.strip_prefix("refs/heads/") {
            let upstream = upstreams.get(branch).cloned();
            let at_upstream = upstream
                .as_ref()
                .map(|upstream| refs.get(&format!("refs/remotes/{upstream}")) == Some(commit));
            branches.push(ProjectBranch {
                name: branch.to_owned(),
                commit: commit.clone(),
                current: current.as_deref() == Some(branch),
                upstream,
                at_upstream,
            });
        } else if let Some((remote, branch)) = name
            .strip_prefix("refs/remotes/")
            .and_then(|rest| rest.split_once('/'))
        {
            if branch != "HEAD" {
                remote_branches.push(ProjectRemoteBranch {
                    remote: remote.to_owned(),
                    name: branch.to_owned(),
                    commit: commit.clone(),
                });
            }
        }
    }
    // The current branch is kept whatever the limit leaves out.
    let truncated = branches.len() + remote_branches.len() > MAX_PROJECT_BRANCHES;
    if truncated {
        branches.sort_by_key(|branch| !branch.current);
        branches.truncate(MAX_PROJECT_BRANCHES);
        branches.sort_by(|left, right| left.name.cmp(&right.name));
        remote_branches.truncate(MAX_PROJECT_BRANCHES - branches.len());
    }

    let mut worktrees = Vec::new();
    let recorded = git.join("worktrees");
    if recorded.metadata().is_ok_and(|metadata| metadata.is_dir()) {
        let mut entries = recorded
            .read_dir()
            .map_err(|error| unreadable(".git/worktrees", &error))?;
        entries.sort_by(|left, right| left.relative_path().cmp(right.relative_path()));
        for entry in entries.into_iter().take(1_024) {
            let Some(name) = file_name(&entry) else {
                continue;
            };
            let head = read_bounded(&entry.join("HEAD"), MAX_SMALL_FILE_BYTES)?
                .map(|text| parse_head(&text, &refs));
            worktrees.push(ProjectWorktree {
                name,
                branch: head.as_ref().and_then(|head| head.branch.clone()),
                commit: head.and_then(|head| head.commit),
            });
        }
    }

    Ok(ProjectBranches {
        scope: scope.to_owned(),
        repository: true,
        head,
        branches,
        remote_branches,
        worktrees,
        truncated,
        read_at_unix_ms: now,
    })
}

/// `HEAD` names a branch (`ref: refs/heads/x`) or holds a commit id.
fn parse_head(text: &str, refs: &BTreeMap<String, String>) -> ProjectHead {
    let text = text.trim();
    match text.strip_prefix("ref:").map(str::trim) {
        Some(target) => ProjectHead {
            branch: target.strip_prefix("refs/heads/").map(str::to_owned),
            commit: refs.get(target).cloned(),
        },
        None => ProjectHead {
            branch: None,
            commit: commit_id(text),
        },
    }
}

/// One `<commit> <ref>` per line; `#` starts a header and `^` a peeled tag.
fn parse_packed_refs(text: &str, refs: &mut BTreeMap<String, String>) {
    for line in text.lines() {
        if line.starts_with('#') || line.starts_with('^') {
            continue;
        }
        let Some((commit, name)) = line.split_once(' ') else {
            continue;
        };
        let name = name.trim();
        if !(name.starts_with("refs/heads/") || name.starts_with("refs/remotes/"))
            || name.len() > MAX_PROJECT_BRANCH_NAME_BYTES
        {
            continue;
        }
        if let Some(commit) = commit_id(commit) {
            refs.insert(name.to_owned(), commit);
        }
    }
}

/// Loose refs replace packed ones of the same name. A symbolic ref (such as
/// a remote's `HEAD`) holds no commit id and is skipped.
fn walk_refs(
    directory: &AnchoredPath,
    name: &str,
    depth: usize,
    files: &mut usize,
    refs: &mut BTreeMap<String, String>,
) -> Result<()> {
    let metadata = match directory.metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(unreadable(name, &error)),
        Ok(metadata) => metadata,
    };
    if !metadata.is_dir() || depth > MAX_REF_DEPTH {
        return Ok(());
    }
    for entry in directory
        .read_dir()
        .map_err(|error| unreadable(name, &error))?
    {
        let Some(leaf) = file_name(&entry) else {
            continue;
        };
        let child = format!("{name}/{leaf}");
        if child.len() > MAX_PROJECT_BRANCH_NAME_BYTES {
            continue;
        }
        match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => walk_refs(&entry, &child, depth + 1, files, refs)?,
            Ok(metadata) if metadata.is_file() => {
                *files += 1;
                if *files > MAX_REF_FILES {
                    return Ok(());
                }
                if let Some(commit) = read_bounded(&entry, MAX_SMALL_FILE_BYTES)?
                    .as_deref()
                    .and_then(commit_id)
                {
                    refs.insert(child, commit);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// `[branch "name"]` sections of the repository's config: the remote branch
/// each local branch follows, as `remote/name`.
fn parse_upstreams(text: &str) -> BTreeMap<String, String> {
    let mut upstreams = BTreeMap::new();
    let mut section: Option<String> = None;
    let (mut remote, mut merge): (Option<String>, Option<String>) = (None, None);
    let mut close =
        |section: &mut Option<String>, remote: &mut Option<String>, merge: &mut Option<String>| {
            if let (Some(branch), Some(remote), Some(merge)) =
                (section.take(), remote.take(), merge.take())
            {
                if remote != "." {
                    if let Some(name) = merge.strip_prefix("refs/heads/") {
                        upstreams.insert(branch, format!("{remote}/{name}"));
                    }
                }
            }
            *remote = None;
            *merge = None;
        };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            close(&mut section, &mut remote, &mut merge);
            section = line
                .strip_prefix("[branch \"")
                .and_then(|rest| rest.strip_suffix("\"]"))
                .map(str::to_owned);
        } else if section.is_some() {
            if let Some((key, value)) = line.split_once('=') {
                match key.trim() {
                    "remote" => remote = Some(value.trim().to_owned()),
                    "merge" => merge = Some(value.trim().to_owned()),
                    _ => {}
                }
            }
        }
    }
    close(&mut section, &mut remote, &mut merge);
    upstreams
}

/// A SHA-1 or SHA-256 object id in lowercase hexadecimal, or nothing.
fn commit_id(text: &str) -> Option<String> {
    let text = text.trim();
    ((text.len() == 40 || text.len() == 64)
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    .then(|| text.to_owned())
}

fn file_name(path: &AnchoredPath) -> Option<String> {
    path.relative_path()
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
}

fn exists(path: &AnchoredPath) -> Result<bool> {
    match path.metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(unreadable("the repository", &error)),
    }
}

/// A regular file's text, or nothing when it is absent, too large, not a
/// regular file or not UTF-8.
fn read_bounded(path: &AnchoredPath, limit: u64) -> Result<Option<String>> {
    match path.metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(unreadable("a repository file", &error)),
        Ok(metadata) if !metadata.is_file() || metadata.len() > limit => Ok(None),
        Ok(_) => match path.read() {
            Ok(bytes) => Ok(String::from_utf8(bytes).ok()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(unreadable("a repository file", &error)),
        },
    }
}

fn unreadable(what: &str, error: &std::io::Error) -> ServiceError {
    ServiceError::Storage(format!("the project's {what} could not be read: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C: &str = "cccccccccccccccccccccccccccccccccccccccc";

    fn write(root: &std::path::Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(root: &std::path::Path) -> Result<ProjectBranches> {
        read_branches(&AnchoredPath::open_root(root).unwrap(), "instance:test", 7)
    }

    #[test]
    fn a_folder_with_no_repository_has_no_branches() {
        let root = tempfile::tempdir().unwrap();
        let branches = read(root.path()).unwrap();
        assert!(!branches.repository);
        assert!(branches.head.is_none() && branches.branches.is_empty());
        branches.validate().unwrap();
    }

    #[test]
    fn branches_come_from_loose_and_packed_refs_with_what_each_follows() {
        let root = tempfile::tempdir().unwrap();
        let git = root.path();
        write(git, ".git/HEAD", "ref: refs/heads/main\n");
        write(git, ".git/refs/heads/main", &format!("{B}\n"));
        write(git, ".git/refs/heads/repo/memories", &format!("{C}\n"));
        write(
            git,
            ".git/refs/remotes/development/HEAD",
            "ref: refs/remotes/development/main\n",
        );
        write(
            git,
            ".git/packed-refs",
            &format!(
                "# pack-refs with: peeled fully-peeled sorted\n{A} refs/heads/main\n{A} refs/heads/old\n{B} refs/remotes/development/main\n{A} refs/remotes/development/repo/memories\n{A} refs/tags/v1\n^{C}\n"
            ),
        );
        write(
            git,
            ".git/config",
            "[core]\n\tbare = false\n[branch \"main\"]\n\tremote = development\n\tmerge = refs/heads/main\n[branch \"repo/memories\"]\n\tremote = development\n\tmerge = refs/heads/repo/memories\n[branch \"old\"]\n\tremote = .\n\tmerge = refs/heads/main\n",
        );
        write(
            git,
            ".git/worktrees/side/HEAD",
            "ref: refs/heads/repo/memories\n",
        );
        write(git, ".git/worktrees/loose/HEAD", &format!("{A}\n"));

        let branches = read(git).unwrap();
        branches.validate().unwrap();
        assert!(branches.repository && !branches.truncated);
        assert_eq!(
            branches.head,
            Some(ProjectHead {
                branch: Some("main".into()),
                commit: Some(B.into()),
            }),
            "the loose ref replaces the packed one"
        );
        let local: Vec<_> = branches
            .branches
            .iter()
            .map(|branch| {
                (
                    branch.name.as_str(),
                    branch.commit.as_str(),
                    branch.current,
                    branch.upstream.as_deref(),
                    branch.at_upstream,
                )
            })
            .collect();
        assert_eq!(
            local,
            vec![
                ("main", B, true, Some("development/main"), Some(true)),
                ("old", A, false, None, None),
                (
                    "repo/memories",
                    C,
                    false,
                    Some("development/repo/memories"),
                    Some(false)
                ),
            ]
        );
        let remote: Vec<_> = branches
            .remote_branches
            .iter()
            .map(|branch| (branch.remote.as_str(), branch.name.as_str()))
            .collect();
        assert_eq!(
            remote,
            vec![("development", "main"), ("development", "repo/memories")],
            "a remote's HEAD pointer and tags are not branches"
        );
        assert_eq!(
            branches.worktrees,
            vec![
                ProjectWorktree {
                    name: "loose".into(),
                    branch: None,
                    commit: Some(A.into()),
                },
                ProjectWorktree {
                    name: "side".into(),
                    branch: Some("repo/memories".into()),
                    commit: Some(C.into()),
                },
            ]
        );
    }

    #[test]
    fn a_detached_checkout_and_a_branch_with_no_commit_are_told_apart() {
        let root = tempfile::tempdir().unwrap();
        write(root.path(), ".git/HEAD", &format!("{A}\n"));
        let detached = read(root.path()).unwrap().head.unwrap();
        assert_eq!((detached.branch, detached.commit), (None, Some(A.into())));

        write(root.path(), ".git/HEAD", "ref: refs/heads/main\n");
        let unborn = read(root.path()).unwrap().head.unwrap();
        assert_eq!((unborn.branch, unborn.commit), (Some("main".into()), None));
    }

    /// Real data: the repository this code is built from.
    #[test]
    fn this_repository_has_a_checkout_and_names_its_commit() {
        // Two folders up from this crate, named without `..`: the contained
        // path type refuses a path that is not made of ordinary parts.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("the crate sits two folders below the repository")
            .to_path_buf();
        if !root.join(".git").is_dir() {
            // Built from a source archive or a linked worktree: nothing to read.
            return;
        }
        let branches = read(&root).unwrap();
        branches.validate().unwrap();
        assert!(branches.repository);
        let head = branches.head.clone().expect("a checkout has a HEAD");
        println!(
            "HEAD {:?} at {:?}; {} local, {} remote, {} worktrees",
            head.branch,
            head.commit,
            branches.branches.len(),
            branches.remote_branches.len(),
            branches.worktrees.len()
        );
        for branch in &branches.branches {
            println!(
                "  {}{} {} follows {:?} (same commit: {:?})",
                if branch.current { "* " } else { "  " },
                branch.name,
                &branch.commit[..10],
                branch.upstream,
                branch.at_upstream
            );
        }
        assert!(head.commit.is_some() || head.branch.is_some());
        if let Some(name) = &head.branch {
            assert!(branches
                .branches
                .iter()
                .any(|branch| &branch.name == name && branch.current));
        }
    }

    #[test]
    fn a_pointer_out_of_the_project_is_refused_not_followed() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            ".git",
            "gitdir: ../elsewhere/.git/worktrees/x\n",
        );
        assert!(matches!(read(root.path()), Err(ServiceError::Contract(_))));
    }
}
