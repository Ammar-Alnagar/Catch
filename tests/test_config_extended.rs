use catch::config::parse_config;
use tempfile::TempDir;

// ── vcpkg / conan dependency parsing ────────────────────────────────────────

#[test]
fn test_parse_vcpkg_dependency() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "vcpkg_test"

[dependencies.fmt]
vcpkg = "fmt"
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    let fmt = &cfg.dependencies["fmt"];
    assert!(fmt.is_vcpkg());
    assert!(!fmt.is_git());
    assert!(!fmt.is_path());
    assert_eq!(fmt.vcpkg.as_deref(), Some("fmt"));
    assert_eq!(fmt.kind_label(), "vcpkg");
}

#[test]
fn test_parse_conan_dependency() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "conan_test"

[dependencies.fmt]
conan = "fmt/10.2.1"
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    let fmt = &cfg.dependencies["fmt"];
    assert!(fmt.is_conan());
    assert!(!fmt.is_git());
    assert_eq!(fmt.conan.as_deref(), Some("fmt/10.2.1"));
    assert_eq!(fmt.kind_label(), "conan");
}

// ── [test] section ───────────────────────────────────────────────────────────

#[test]
fn test_parse_test_framework_googletest() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "fw_test"

[test]
framework = "googletest"
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    let test_cfg = cfg.test.expect("[test] section should be present");
    assert_eq!(test_cfg.framework, "googletest");
}

#[test]
fn test_parse_test_framework_catch2() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "catch2_test"

[test]
framework = "catch2"
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    assert_eq!(cfg.test.unwrap().framework, "catch2");
}

#[test]
fn test_parse_test_framework_default_is_auto() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "auto_test"

[test]
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    assert_eq!(cfg.test.unwrap().framework, "auto");
}

// ── [profile.*] section ──────────────────────────────────────────────────────

#[test]
fn test_parse_cross_compilation_profile() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "cross_test"

[profile.arm]
system_name = "Linux"
system_processor = "aarch64"
c_compiler = "aarch64-linux-gnu-gcc"
cxx_compiler = "aarch64-linux-gnu-g++"
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    let arm = cfg.profile.get("arm").expect("[profile.arm] should exist");
    assert_eq!(arm.system_name.as_deref(), Some("Linux"));
    assert_eq!(arm.system_processor.as_deref(), Some("aarch64"));
    assert_eq!(arm.cxx_compiler.as_deref(), Some("aarch64-linux-gnu-g++"));
}

#[test]
fn test_parse_profile_with_cmake_args() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "cmake_args_test"

[profile.embedded]
cmake_args = ["-DCMAKE_SYSROOT=/sysroot", "-DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY"]
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    let embedded = cfg.profile.get("embedded").expect("[profile.embedded] should exist");
    assert_eq!(embedded.cmake_args.len(), 2);
    assert!(embedded.cmake_args[0].contains("SYSROOT"));
}

// ── [[llvm.tablegen]] section ─────────────────────────────────────────────────

#[test]
fn test_parse_tablegen_config() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "td_test"

[llvm]
dir = "/opt/llvm"
mlir = true
components = ["Support"]

[[llvm.tablegen]]
td = "include/MyDialect.td"
output = "MyDialect.h.inc"
flags = ["--gen-op-decls"]
target = "MLIRMyDialectOpsIncGen"
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    let llvm = cfg.llvm.expect("[llvm] section should exist");
    assert_eq!(llvm.tablegen.len(), 1);
    let td = &llvm.tablegen[0];
    assert_eq!(td.td, "include/MyDialect.td");
    assert_eq!(td.output, "MyDialect.h.inc");
    assert_eq!(td.flags, vec!["--gen-op-decls"]);
    assert_eq!(td.target.as_deref(), Some("MLIRMyDialectOpsIncGen"));
}

// ── Path dependency ──────────────────────────────────────────────────────────

#[test]
fn test_parse_path_dependency() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "path_test"

[dependencies.vecmath]
path = "../vecmath"
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    let dep = &cfg.dependencies["vecmath"];
    assert!(dep.is_path());
    assert!(!dep.is_git());
    assert_eq!(dep.path.as_deref(), Some("../vecmath"));
    assert_eq!(dep.kind_label(), "path");
}

// ── CUDA arch presets in config ──────────────────────────────────────────────

#[test]
fn test_parse_cuda_named_arch_preset() {
    let tmp = TempDir::new().unwrap();
    let toml = r#"
[package]
name = "cuda_preset"

[build]
languages = ["CXX", "CUDA"]

[cuda]
arch = ["ampere", "hopper"]
std = "17"
"#;
    let config_file = tmp.path().join("catch.toml");
    std::fs::write(&config_file, toml).unwrap();

    let cfg = parse_config(&config_file).unwrap();
    let cuda = cfg.cuda.expect("[cuda] section should exist");
    assert!(cuda.arch.contains(&"ampere".to_string()));
    assert!(cuda.arch.contains(&"hopper".to_string()));
}
