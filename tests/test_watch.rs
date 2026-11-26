use catch::watch::{collect_watch_snapshot, diff_snapshots};
use std::fs;
use std::time::{Duration, SystemTime};
use tempfile::TempDir;

// ── Snapshot collection ──────────────────────────────────────────────────────

#[test]
fn test_collect_snapshot_finds_cpp() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let src_dir = root.join("src");
    fs::create_dir_all(&src_dir).unwrap();
    fs::write(src_dir.join("main.cpp"), "int main(){}").unwrap();

    let snap = collect_watch_snapshot(root);
    assert!(
        snap.keys().any(|p| p.to_string_lossy().ends_with("main.cpp")),
        "snapshot should contain main.cpp; got: {:?}",
        snap.keys().collect::<Vec<_>>()
    );
}

#[test]
fn test_collect_snapshot_finds_cu_files() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/kernel.cu"), "__global__ void k(){}").unwrap();

    let snap = collect_watch_snapshot(root);
    assert!(snap.keys().any(|p| p.to_string_lossy().ends_with("kernel.cu")));
}

#[test]
fn test_collect_snapshot_excludes_build_dir() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let build_dir = root.join("build").join("src");
    fs::create_dir_all(&build_dir).unwrap();
    fs::write(build_dir.join("generated.cpp"), "// generated").unwrap();
    // Also create a legit src file
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/real.cpp"), "int main(){}").unwrap();

    let snap = collect_watch_snapshot(root);
    // The build dir file must NOT appear
    assert!(
        !snap.keys().any(|p| p.starts_with("build")),
        "build dir should be excluded"
    );
    // The real file should appear
    assert!(snap.keys().any(|p| p.to_string_lossy().contains("real.cpp")));
}

#[test]
fn test_collect_snapshot_includes_catch_toml() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("catch.toml"),
        "[package]\nname=\"x\"\n",
    )
    .unwrap();

    let snap = collect_watch_snapshot(root);
    assert!(
        snap.contains_key(std::path::Path::new("catch.toml")),
        "catch.toml should be in snapshot"
    );
}

#[test]
fn test_collect_snapshot_includes_td_files() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("include")).unwrap();
    fs::write(root.join("include/MyDialect.td"), "def MyOp {}").unwrap();

    let snap = collect_watch_snapshot(root);
    assert!(snap.keys().any(|p| p.to_string_lossy().ends_with(".td")));
}

// ── Diff logic ───────────────────────────────────────────────────────────────

#[test]
fn test_diff_snapshots_no_changes() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.cpp"), "int main(){}").unwrap();

    let snap = collect_watch_snapshot(root);
    let diff = diff_snapshots(&snap, &snap);
    assert!(diff.is_empty(), "identical snapshots should have no diff");
}

#[test]
fn test_diff_snapshots_detects_new_file() {
    let before = catch::watch::WatchSnapshot::new();
    let mut after = catch::watch::WatchSnapshot::new();
    after.insert(
        std::path::PathBuf::from("src/new_file.cpp"),
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000),
    );

    let diff = diff_snapshots(&before, &after);
    assert!(!diff.is_empty(), "new file should appear in diff");
    assert!(diff.iter().any(|p| p.to_string_lossy().contains("new_file.cpp")));
}

#[test]
fn test_diff_snapshots_detects_removed_file() {
    let mut before = catch::watch::WatchSnapshot::new();
    before.insert(
        std::path::PathBuf::from("src/old.cpp"),
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000),
    );
    let after = catch::watch::WatchSnapshot::new();

    let diff = diff_snapshots(&before, &after);
    assert!(!diff.is_empty(), "removed file should appear in diff");
}

#[test]
fn test_diff_snapshots_detects_mtime_change() {
    let path = std::path::PathBuf::from("src/main.cpp");
    let t1 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let t2 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_001);

    let mut before = catch::watch::WatchSnapshot::new();
    before.insert(path.clone(), t1);

    let mut after = catch::watch::WatchSnapshot::new();
    after.insert(path.clone(), t2);

    let diff = diff_snapshots(&before, &after);
    assert!(!diff.is_empty(), "mtime change should appear in diff");
    assert!(diff.contains(&path));
}
