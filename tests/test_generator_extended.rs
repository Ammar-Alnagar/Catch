use tempfile::TempDir;
use catch::config::parse_config;
use catch::generator::generate_cmakelists;

fn make_project(tmp: &TempDir, toml: &str, test_content: Option<&str>) -> std::path::PathBuf {
    let project_dir = tmp.path().to_path_buf();
    std::fs::create_dir_all(project_dir.join("src")).unwrap();
    std::fs::write(project_dir.join("src/main.cpp"), "int main(){}\n").unwrap();
    if let Some(tc) = test_content {
        std::fs::create_dir_all(project_dir.join("tests")).unwrap();
        std::fs::write(project_dir.join("tests/test_main.cpp"), tc).unwrap();
    }
    std::fs::write(project_dir.join("catch.toml"), toml).unwrap();
    project_dir
}

// ── Format version ───────────────────────────────────────────────────────────

#[test]
fn test_generator_format_version_2() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "fmt_ver_test"
version = "0.1.0"
"#, None);
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    // The generated file must carry the format version marker
    assert!(
        cmake.contains("catch-cmake-format: 2") || cmake.contains("format: 2"),
        "expected format version 2 header; got:\n{cmake}"
    );
}

// ── GoogleTest discovery ─────────────────────────────────────────────────────

#[test]
fn test_generator_googletest_via_config_framework() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "gtest_proj"
version = "0.1.0"

[test]
framework = "googletest"
"#, Some("// placeholder\n"));
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    assert!(
        cmake.contains("gtest_discover_tests") || cmake.contains("GTest"),
        "expected gtest_discover_tests; got:\n{cmake}"
    );
}

#[test]
fn test_generator_googletest_via_dep_name() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "gtest_dep_proj"
version = "0.1.0"

[dependencies.googletest]
git = "https://github.com/google/googletest.git"
tag = "v1.14.0"
"#, Some("// placeholder\n"));
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    assert!(
        cmake.contains("gtest_discover_tests") || cmake.contains("GTest"),
        "expected GoogleTest integration; got:\n{cmake}"
    );
}

#[test]
fn test_generator_googletest_via_include_header() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "gtest_header_proj"
version = "0.1.0"
"#, Some("#include <gtest/gtest.h>\nTEST(Suite,Case){}\n"));
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    assert!(
        cmake.contains("gtest_discover_tests") || cmake.contains("GTest"),
        "expected GoogleTest integration via header detection; got:\n{cmake}"
    );
}

// ── Catch2 discovery ─────────────────────────────────────────────────────────

#[test]
fn test_generator_catch2_via_config_framework() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "catch2_proj"
version = "0.1.0"

[test]
framework = "catch2"
"#, Some("// placeholder\n"));
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    assert!(
        cmake.contains("catch_discover_tests") || cmake.contains("Catch2"),
        "expected catch_discover_tests; got:\n{cmake}"
    );
}

#[test]
fn test_generator_catch2_via_header_detection() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "catch2_header_proj"
version = "0.1.0"
"#, Some("#include <catch2/catch_all.hpp>\n"));
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    assert!(
        cmake.contains("catch_discover_tests") || cmake.contains("Catch2"),
        "expected Catch2 integration via header; got:\n{cmake}"
    );
}

// ── vcpkg dependency ─────────────────────────────────────────────────────────

#[test]
fn test_generator_vcpkg_dep_generates_find_package() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "vcpkg_proj"
version = "0.1.0"

[dependencies.fmt]
vcpkg = "fmt"
target = "fmt::fmt"
"#, None);
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    assert!(
        cmake.contains("find_package"),
        "expected find_package for vcpkg dep; got:\n{cmake}"
    );
    // Should reference fmt target
    assert!(cmake.contains("fmt"), "expected 'fmt' in cmake output");
}

// ── CUDA arch preset expansion ───────────────────────────────────────────────

#[test]
fn test_generator_cuda_arch_ampere_preset() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "cuda_proj"
version = "0.1.0"

[build]
languages = ["CXX", "CUDA"]

[cuda]
arch = ["ampere"]
std = "17"
"#, None);
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    // "ampere" should expand to 80;86
    assert!(
        cmake.contains("80") && cmake.contains("86"),
        "expected ampere → '80' and '86' in CUDA architectures; got:\n{cmake}"
    );
}

#[test]
fn test_generator_cuda_arch_hopper_preset() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "cuda_hopper"
version = "0.1.0"

[build]
languages = ["CXX", "CUDA"]

[cuda]
arch = ["hopper"]
"#, None);
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    assert!(
        cmake.contains("90"),
        "expected hopper → '90' in CUDA architectures; got:\n{cmake}"
    );
}

// ── TableGen emission ────────────────────────────────────────────────────────

#[test]
fn test_generator_tablegen_emits_mlir_tablegen_call() {
    let tmp = TempDir::new().unwrap();
    let dir = make_project(&tmp, r#"
[package]
name = "td_proj"
version = "0.1.0"

[llvm]
dir = "/opt/llvm"
mlir = true
components = ["Support"]

[[llvm.tablegen]]
td = "include/MyDialect.td"
output = "MyDialect.h.inc"
flags = ["--gen-op-decls"]
target = "MLIRMyDialectOpsIncGen"
"#, None);
    let cfg = parse_config(&dir.join("catch.toml")).unwrap();
    let cmake = generate_cmakelists(&cfg, &dir, None);
    assert!(
        cmake.contains("mlir_tablegen") || cmake.contains("MyDialect") || cmake.contains("tablegen"),
        "expected tablegen call in cmake output; got:\n{cmake}"
    );
}
