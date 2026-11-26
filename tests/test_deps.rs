use catch::deps::{
    cached_git_source_path, detect_dependency_conflicts, global_cache_dir,
    version_reqs_could_overlap,
};
use catch::config::DependencyConfig;
use semver::VersionReq;
use tempfile::TempDir;

fn git_dep(url: &str, tag: Option<&str>, branch: Option<&str>) -> DependencyConfig {
    DependencyConfig {
        git: Some(url.to_string()),
        path: None,
        vcpkg: None,
        conan: None,
        tag: tag.map(|s| s.to_string()),
        branch: branch.map(|s| s.to_string()),
        rev: None,
        version: None,
        target: None,
    }
}

fn path_dep(path: &str) -> DependencyConfig {
    DependencyConfig {
        git: None,
        path: Some(path.to_string()),
        vcpkg: None,
        conan: None,
        tag: None,
        branch: None,
        rev: None,
        version: None,
        target: None,
    }
}

// ── Conflict detection ───────────────────────────────────────────────────────

#[test]
fn test_conflict_detection_no_conflicts() {
    let specs = vec![
        (
            "root".to_string(),
            "fmt".to_string(),
            git_dep("https://github.com/fmtlib/fmt.git", Some("10.0.0"), None),
        ),
        (
            "root".to_string(),
            "spdlog".to_string(),
            git_dep("https://github.com/gabime/spdlog.git", Some("v1.12.0"), None),
        ),
    ];
    let result = detect_dependency_conflicts(&specs);
    assert!(result.is_ok(), "unexpected conflict: {:?}", result);
}

#[test]
fn test_conflict_detection_same_url_different_ref() {
    // Two different alias names pointing to the same git URL but different tags → conflict
    let specs = vec![
        (
            "root".to_string(),
            "fmt-a".to_string(),
            git_dep("https://github.com/fmtlib/fmt.git", Some("9.0.0"), None),
        ),
        (
            "root".to_string(),
            "fmt-b".to_string(),
            git_dep("https://github.com/fmtlib/fmt.git", Some("10.0.0"), None),
        ),
    ];
    let result = detect_dependency_conflicts(&specs);
    assert!(result.is_err(), "expected conflict for same URL / different ref");
    let msg = result.unwrap_err().to_string().to_lowercase();
    assert!(
        msg.contains("fmt") || msg.contains("conflict"),
        "unexpected message: {msg}"
    );
}

#[test]
fn test_conflict_detection_same_url_same_ref_ok() {
    // Two names pointing to same URL + same tag: not a conflict
    let specs = vec![
        (
            "root".to_string(),
            "fmt-a".to_string(),
            git_dep("https://github.com/fmtlib/fmt.git", Some("10.0.0"), None),
        ),
        (
            "pkg-b".to_string(),
            "fmt-a".to_string(),
            git_dep("https://github.com/fmtlib/fmt.git", Some("10.0.0"), None),
        ),
    ];
    // Same dep name, same url, same ref → OK
    let result = detect_dependency_conflicts(&specs);
    assert!(result.is_ok(), "same ref should not be a conflict: {:?}", result);
}

#[test]
fn test_conflict_detection_different_kind_same_name() {
    // Same dep name required by two packages with different sources → conflict
    let specs = vec![
        (
            "pkg-a".to_string(),
            "fmt".to_string(),
            git_dep("https://github.com/fmtlib/fmt.git", Some("10.0.0"), None),
        ),
        (
            "pkg-b".to_string(),
            "fmt".to_string(),
            path_dep("../fmt"),
        ),
    ];
    let result = detect_dependency_conflicts(&specs);
    assert!(result.is_err(), "expected conflict for different sources of same dep name");
}

#[test]
fn test_conflict_detection_path_vs_git_different_names_ok() {
    let specs = vec![
        (
            "root".to_string(),
            "fmt".to_string(),
            git_dep("https://github.com/fmtlib/fmt.git", Some("10.0.0"), None),
        ),
        (
            "root".to_string(),
            "mylib".to_string(),
            path_dep("../mylib"),
        ),
    ];
    let result = detect_dependency_conflicts(&specs);
    assert!(result.is_ok(), "different-named deps should not conflict");
}

// ── version_reqs_could_overlap ───────────────────────────────────────────────

#[test]
fn test_version_reqs_overlap_compatible() {
    let a = VersionReq::parse("^10").unwrap();
    let b = VersionReq::parse("^10.1").unwrap();
    assert!(version_reqs_could_overlap(&a, &b), "^10 and ^10.1 should overlap");
}

#[test]
fn test_version_reqs_overlap_disjoint() {
    let a = VersionReq::parse("^10").unwrap();
    let b = VersionReq::parse("^11").unwrap();
    assert!(!version_reqs_could_overlap(&a, &b), "^10 and ^11 should not overlap");
}

#[test]
fn test_version_reqs_overlap_patch() {
    let a = VersionReq::parse(">=1.0.0, <2.0.0").unwrap();
    let b = VersionReq::parse(">=1.5.0").unwrap();
    assert!(version_reqs_could_overlap(&a, &b));
}

// ── Cache path structure ─────────────────────────────────────────────────────

#[test]
fn test_cached_git_source_path_structure() {
    let tmp = TempDir::new().unwrap();
    let cache = tmp.path();
    let result = cached_git_source_path(cache, "fmt", "abcdef1234567890");
    // Must be under <cache>/sources/
    assert!(result.starts_with(cache.join("sources")));
    // Must contain "fmt"
    let name = result.file_name().unwrap().to_string_lossy();
    assert!(name.contains("fmt"), "expected 'fmt' in '{name}'");
    // Must contain (prefix of) the commit
    assert!(name.contains("abcdef12"), "expected commit prefix in '{name}'");
}

#[test]
fn test_cached_git_source_path_sanitises_special_chars() {
    let tmp = TempDir::new().unwrap();
    let cache = tmp.path();
    let result = cached_git_source_path(cache, "org/my-lib", "deadbeef");
    let name = result.file_name().unwrap().to_string_lossy();
    // Must not contain '/' on any platform
    assert!(!name.contains('/'));
}

#[test]
fn test_cached_git_source_path_commit_truncated() {
    let tmp = TempDir::new().unwrap();
    let cache = tmp.path();
    let long_commit = "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0";
    let result = cached_git_source_path(cache, "dep", long_commit);
    let name = result.file_name().unwrap().to_string_lossy();
    assert!(name.len() < 60, "path component too long: {name}");
}

// ── Global cache dir ─────────────────────────────────────────────────────────

#[test]
fn test_global_cache_dir_respects_env_var() {
    let tmp = TempDir::new().unwrap();
    let custom = tmp.path().to_str().unwrap().to_string();
    std::env::set_var("CATCH_CACHE_DIR", &custom);
    let dir = global_cache_dir();
    std::env::remove_var("CATCH_CACHE_DIR");
    assert_eq!(dir.unwrap().to_str().unwrap(), custom);
}

#[test]
fn test_global_cache_dir_non_empty_home() {
    std::env::remove_var("CATCH_CACHE_DIR");
    if cfg!(unix) {
        let dir = global_cache_dir();
        assert!(dir.is_some(), "expected a cache dir on Unix");
        let path = dir.unwrap();
        assert!(path.to_string_lossy().contains("catch"));
    }
}
