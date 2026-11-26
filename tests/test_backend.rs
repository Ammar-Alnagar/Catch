use catch::backend::{read_cached_generator, resolve_generator, GeneratorPreference};
use std::fs;
use tempfile::TempDir;

#[test]
fn parses_generator_preferences() {
    assert_eq!(
        GeneratorPreference::parse("auto").unwrap(),
        GeneratorPreference::Auto
    );
    assert_eq!(
        GeneratorPreference::parse("NINJA").unwrap(),
        GeneratorPreference::Ninja
    );
    assert_eq!(
        GeneratorPreference::parse("make").unwrap(),
        GeneratorPreference::Make
    );
    assert_eq!(
        GeneratorPreference::parse("Unix Makefiles").unwrap(),
        GeneratorPreference::Make
    );
}

#[test]
fn rejects_unknown_generator() {
    let err = GeneratorPreference::parse("msbuild")
        .unwrap_err()
        .to_string();
    assert!(err.contains("Unsupported generator"));
    assert!(err.contains("auto, ninja, make"));
}

#[test]
fn auto_reuses_cached_generator() {
    let selected = resolve_generator(
        GeneratorPreference::Auto,
        Some("Unix Makefiles"),
        true,
        Some("Unix Makefiles"),
    )
    .unwrap();

    assert_eq!(selected, None);
}

#[test]
fn auto_prefers_ninja() {
    let selected = resolve_generator(
        GeneratorPreference::Auto,
        None,
        true,
        Some("Unix Makefiles"),
    )
    .unwrap();

    assert_eq!(selected.as_deref(), Some("Ninja"));
}

#[test]
fn auto_falls_back_to_make() {
    let selected = resolve_generator(
        GeneratorPreference::Auto,
        None,
        false,
        Some("Unix Makefiles"),
    )
    .unwrap();

    assert_eq!(selected.as_deref(), Some("Unix Makefiles"));
}

#[test]
fn auto_lets_cmake_choose_when_no_backend_is_available() {
    let selected = resolve_generator(GeneratorPreference::Auto, None, false, None).unwrap();
    assert_eq!(selected, None);
}

#[test]
fn explicit_ninja_reuses_ninja_build_dir() {
    let selected = resolve_generator(
        GeneratorPreference::Ninja,
        Some("Ninja Multi-Config"),
        true,
        None,
    )
    .unwrap();

    assert_eq!(selected, None);
}

#[test]
fn explicit_ninja_rejects_make_build_dir() {
    let err = resolve_generator(
        GeneratorPreference::Ninja,
        Some("Unix Makefiles"),
        true,
        Some("Unix Makefiles"),
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("already configured"));
    assert!(err.contains("Unix Makefiles"));
}

#[test]
fn explicit_make_reuses_makefiles_build_dir() {
    let selected = resolve_generator(
        GeneratorPreference::Make,
        Some("MinGW Makefiles"),
        false,
        Some("MinGW Makefiles"),
    )
    .unwrap();

    assert_eq!(selected, None);
}

#[test]
fn explicit_make_requires_make() {
    let err = resolve_generator(GeneratorPreference::Make, None, true, None)
        .unwrap_err()
        .to_string();

    assert!(err.contains("Make was requested"));
}

#[test]
fn cached_ninja_build_dir_requires_ninja() {
    let err = resolve_generator(
        GeneratorPreference::Auto,
        Some("Ninja"),
        false,
        Some("Unix Makefiles"),
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("ninja"));
    assert!(err.contains("not found"));
}

#[test]
fn reads_generator_from_cmake_cache() {
    let tmp = TempDir::new().unwrap();
    let build_dir = tmp.path().join("build");
    fs::create_dir_all(&build_dir).unwrap();
    fs::write(
        build_dir.join("CMakeCache.txt"),
        "# This is the CMakeCache file.\n\
         CMAKE_BUILD_TYPE:STRING=Debug\n\
         CMAKE_GENERATOR:INTERNAL=Unix Makefiles\n\
         CMAKE_GENERATOR_PLATFORM:INTERNAL=\n",
    )
    .unwrap();

    assert_eq!(
        read_cached_generator(&build_dir).as_deref(),
        Some("Unix Makefiles")
    );
}

#[test]
fn missing_cmake_cache_has_no_generator() {
    let tmp = TempDir::new().unwrap();
    assert_eq!(read_cached_generator(&tmp.path().join("build")), None);
}
