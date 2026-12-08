use super::*;

#[test]
fn directory_bytes_counts_nested_files() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::create_dir(directory.path().join("a")).unwrap();
    std::fs::write(directory.path().join("a/one"), [0u8; 10]).unwrap();
    std::fs::write(directory.path().join("two"), [0u8; 5]).unwrap();
    assert_eq!(directory_bytes(directory.path()), 15);
}

#[cfg(target_os = "linux")]
#[test]
fn this_process_reports_its_own_memory() {
    let memory = process_memory(std::process::id()).unwrap();
    assert!(memory.resident_bytes > 0);
    assert!(memory.peak_resident_bytes >= memory.resident_bytes);
}

#[cfg(target_os = "linux")]
#[test]
fn a_listener_is_found_by_its_port() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    assert_eq!(listening_pid(port), Some(std::process::id()));
}
