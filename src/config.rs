use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use crate::backend::GeneratorPreference;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageConfig {
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_type")]
    pub r#type: String, // "bin" or "lib"
}

fn default_version() -> String {
    "0.1.0".to_string()
}

fn default_type() -> String {
    "bin".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildConfig {
    #[serde(default = "default_std")]
    pub std: String,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub defines: Vec<String>,
    #[serde(default = "default_release_flags")]
    pub release_flags: Vec<String>,
    #[serde(default = "default_languages")]
    pub languages: Vec<String>,
    #[serde(default)]
    pub generator: Option<String>,
    #[serde(default)]
    pub jobs: Option<usize>,
    #[serde(default)]
    pub cmake_args: Vec<String>,
    #[serde(default = "default_true")]
    pub generate_cmakelists: bool,
}

fn default_true() -> bool {
    true
}

fn default_std() -> String {
    "20".to_string()
}

fn default_release_flags() -> Vec<String> {
    vec!["-O3".to_string(), "-DNDEBUG".to_string()]
}

fn default_languages() -> Vec<String> {
    vec!["CXX".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyConfig {
    #[serde(default)]
    pub git: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub vcpkg: Option<String>,
    #[serde(default)]
    pub conan: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub rev: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
}

impl DependencyConfig {
    pub fn is_path(&self) -> bool {
        self.path.is_some()
    }

    pub fn is_vcpkg(&self) -> bool {
        self.vcpkg.is_some()
    }

    pub fn is_conan(&self) -> bool {
        self.conan.is_some()
    }

    pub fn is_git(&self) -> bool {
        self.git.is_some()
    }

    pub fn kind_label(&self) -> &'static str {
        if self.path.is_some() {
            "path"
        } else if self.vcpkg.is_some() {
            "vcpkg"
        } else if self.conan.is_some() {
            "conan"
        } else {
            "git"
        }
    }

    pub fn source_label(&self) -> &str {
        self.path
            .as_deref()
            .or(self.vcpkg.as_deref())
            .or(self.conan.as_deref())
            .or(self.git.as_deref())
            .unwrap_or("<missing source>")
    }

    pub fn requested_ref(&self) -> Option<&str> {
        self.tag
            .as_deref()
            .or(self.branch.as_deref())
            .or(self.rev.as_deref())
            .or(self.version.as_deref())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TestConfig {
    #[serde(default = "default_test_framework")]
    pub framework: String,
}

fn default_test_framework() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileConfig {
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub toolchain_file: Option<String>,
    #[serde(default)]
    pub system_name: Option<String>,
    #[serde(default)]
    pub system_processor: Option<String>,
    #[serde(default)]
    pub c_compiler: Option<String>,
    #[serde(default)]
    pub cxx_compiler: Option<String>,
    #[serde(default)]
    pub cuda_compiler: Option<String>,
    #[serde(default)]
    pub sysroot: Option<String>,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub defines: Vec<String>,
    #[serde(default)]
    pub cmake_args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableGenConfig {
    pub td: String,
    pub output: String,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CudaConfig {
    #[serde(default = "default_cuda_arch")]
    pub arch: Vec<String>,
    #[serde(default = "default_cuda_std")]
    pub std: String,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub separable: bool,
}

fn default_cuda_arch() -> Vec<String> {
    vec!["native".to_string()]
}

fn default_cuda_std() -> String {
    "17".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlvmConfig {
    pub dir: Option<String>,
    pub mlir_dir: Option<String>,
    #[serde(default)]
    pub mlir: bool,
    #[serde(default = "default_llvm_components")]
    pub components: Vec<String>,
    #[serde(default)]
    pub mlir_libs: Vec<String>,
    #[serde(default)]
    pub tablegen: Vec<TableGenConfig>,
}

fn default_llvm_components() -> Vec<String> {
    vec!["Support".to_string(), "Core".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatchConfig {
    pub package: PackageConfig,
    #[serde(default = "default_build_config")]
    pub build: BuildConfig,
    #[serde(default)]
    pub dependencies: BTreeMap<String, DependencyConfig>,
    pub cuda: Option<CudaConfig>,
    pub llvm: Option<LlvmConfig>,
    #[serde(default)]
    pub test: Option<TestConfig>,
    #[serde(default, alias = "profiles")]
    pub profile: BTreeMap<String, ProfileConfig>,
}

fn default_build_config() -> BuildConfig {
    BuildConfig {
        std: default_std(),
        flags: Vec::new(),
        defines: Vec::new(),
        release_flags: default_release_flags(),
        languages: default_languages(),
        generator: None,
        jobs: None,
        cmake_args: Vec::new(),
        generate_cmakelists: true,
    }
}

pub fn find_key_line_in_toml(
    toml_str: &str,
    target_key: &str,
    section: Option<&str>,
) -> Option<usize> {
    let lines = toml_str.lines();
    let mut current_section: Option<String> = None;

    for (idx, line) in lines.enumerate() {
        let line_num = idx + 1;
        let stripped = line.trim();
        if stripped.starts_with('[') && stripped.ends_with(']') {
            current_section = Some(stripped[1..stripped.len() - 1].trim().to_string());
            continue;
        }
        if line.contains('=') {
            let key = line.split('=').next().unwrap().trim();
            if key == target_key {
                if let Some(sec) = section {
                    if let Some(ref cur) = current_section {
                        if cur == sec || cur.starts_with(&format!("{}.", sec)) {
                            return Some(line_num);
                        }
                    }
                } else {
                    return Some(line_num);
                }
            }
        }
    }
    None
}

pub fn parse_config(config_path: &Path) -> Result<CatchConfig> {
    if !config_path.exists() {
        return Err(anyhow!(
            "Configuration file not found: {}",
            config_path.display()
        ));
    }

    let content = std::fs::read_to_string(config_path)
        .with_context(|| format!("Failed to read {}", config_path.display()))?;

    let data: toml::Value = toml::from_str(&content)
        .map_err(|e| anyhow!("TOML Syntax Error in {}: {}", config_path.display(), e))?;

    let file_name = config_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();

    // Validate [package]
    let pkg_val = data
        .get("package")
        .ok_or_else(|| anyhow!("Missing or invalid [package] section in {}", file_name))?;

    if !pkg_val.is_table() {
        return Err(anyhow!(
            "Missing or invalid [package] section in {}",
            file_name
        ));
    }

    let name = pkg_val.get("name").and_then(|v| v.as_str());
    if name.is_none() || name.unwrap().trim().is_empty() {
        let line_num = find_key_line_in_toml(&content, "name", Some("package"));
        let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
        return Err(anyhow!(
            "Validation error in {} in [package]{} key 'name': Field 'name' is required and must be a non-empty string",
            file_name, loc
        ));
    }

    if let Some(pkg_type) = pkg_val.get("type").and_then(|v| v.as_str()) {
        if pkg_type != "bin" && pkg_type != "lib" {
            let line_num = find_key_line_in_toml(&content, "type", Some("package"));
            let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
            return Err(anyhow!(
                "Validation error in {} in [package]{} key 'type': Invalid package type '{}'. Expected 'bin' or 'lib'",
                file_name, loc, pkg_type
            ));
        }
    }

    // Validate [build] languages
    if let Some(build_val) = data.get("build") {
        if let Some(langs_val) = build_val.get("languages") {
            if let Some(arr) = langs_val.as_array() {
                let allowed = ["C", "CXX", "CUDA"];
                for item in arr {
                    if let Some(lang) = item.as_str() {
                        if !allowed.contains(&lang) {
                            let line_num =
                                find_key_line_in_toml(&content, "languages", Some("build"));
                            let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
                            return Err(anyhow!(
                                "Validation error in {} in [build]{} key 'languages': Unsupported language '{}'. Allowed languages: C, CXX, CUDA",
                                file_name, loc, lang
                            ));
                        }
                    } else {
                        let line_num = find_key_line_in_toml(&content, "languages", Some("build"));
                        let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
                        return Err(anyhow!(
                            "Validation error in {} in [build]{} key 'languages': 'languages' must be a list of strings",
                            file_name, loc
                        ));
                    }
                }
            } else {
                let line_num = find_key_line_in_toml(&content, "languages", Some("build"));
                let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
                return Err(anyhow!(
                    "Validation error in {} in [build]{} key 'languages': 'languages' must be a list of strings",
                    file_name, loc
                ));
            }
        }
    }

    // Validate [build] generator and jobs
    if let Some(build_val) = data.get("build") {
        if let Some(generator_val) = build_val.get("generator") {
            let line_num = find_key_line_in_toml(&content, "generator", Some("build"));
            let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
            let generator = generator_val.as_str().ok_or_else(|| {
                anyhow!(
                    "Validation error in {} in [build]{} key 'generator': 'generator' must be a string",
                    file_name, loc
                )
            })?;
            if let Err(e) = GeneratorPreference::parse(generator) {
                return Err(anyhow!(
                    "Validation error in {} in [build]{} key 'generator': {}",
                    file_name,
                    loc,
                    e
                ));
            }
        }

        if let Some(jobs_val) = build_val.get("jobs") {
            let line_num = find_key_line_in_toml(&content, "jobs", Some("build"));
            let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
            match jobs_val.as_integer() {
                Some(jobs) if jobs > 0 => {}
                Some(_) => {
                    return Err(anyhow!(
                        "Validation error in {} in [build]{} key 'jobs': 'jobs' must be greater than 0",
                        file_name,
                        loc
                    ));
                }
                None => {
                    return Err(anyhow!(
                        "Validation error in {} in [build]{} key 'jobs': 'jobs' must be an integer",
                        file_name,
                        loc
                    ));
                }
            }
        }
    }

    // Validate [build] cmake_args and generate_cmakelists
    if let Some(build_val) = data.get("build") {
        if let Some(cmake_args_val) = build_val.get("cmake_args") {
            let line_num = find_key_line_in_toml(&content, "cmake_args", Some("build"));
            let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
            match cmake_args_val.as_array() {
                Some(args) if args.iter().all(|arg| arg.is_str()) => {}
                _ => {
                    return Err(anyhow!(
                        "Validation error in {} in [build]{} key 'cmake_args': 'cmake_args' must be a list of strings",
                        file_name,
                        loc
                    ));
                }
            }
        }

        if let Some(generate_val) = build_val.get("generate_cmakelists") {
            let line_num = find_key_line_in_toml(&content, "generate_cmakelists", Some("build"));
            let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
            if !generate_val.is_bool() {
                return Err(anyhow!(
                    "Validation error in {} in [build]{} key 'generate_cmakelists': 'generate_cmakelists' must be a boolean",
                    file_name,
                    loc
                ));
            }
        }
    }

    // Validate [dependencies]
    if let Some(deps_val) = data.get("dependencies") {
        let deps = deps_val.as_table().ok_or_else(|| {
            anyhow!(
                "Validation error in {}: [dependencies] must be a table",
                file_name
            )
        })?;

        for (dep_name, dep_val) in deps {
            let dep = dep_val.as_table().ok_or_else(|| {
                anyhow!(
                    "Validation error in {}: dependency '{}' must be a table",
                    file_name,
                    dep_name
                )
            })?;
            let source_count = ["git", "path", "vcpkg", "conan"]
                .iter()
                .filter(|key| dep.contains_key(**key))
                .count();

            if source_count != 1 {
                return Err(anyhow!(
                    "Validation error in {}: dependency '{}' must define exactly one of 'git', 'path', 'vcpkg', or 'conan'",
                    file_name,
                    dep_name
                ));
            }

            if !dep.contains_key("git") {
                for key in ["tag", "branch", "rev", "version"] {
                    if dep.contains_key(key) {
                        return Err(anyhow!(
                            "Validation error in {}: {} dependency '{}' cannot use '{}'",
                            file_name,
                            if dep.contains_key("path") {
                                "path"
                            } else if dep.contains_key("vcpkg") {
                                "vcpkg"
                            } else {
                                "conan"
                            },
                            dep_name,
                            key
                        ));
                    }
                }
            }

            for source_key in ["vcpkg", "conan", "path", "git"] {
                if let Some(val) = dep.get(source_key) {
                    let s = val.as_str().ok_or_else(|| {
                        anyhow!(
                            "Validation error in {}: dependency '{}' key '{}' must be a string",
                            file_name,
                            dep_name,
                            source_key
                        )
                    })?;
                    if s.trim().is_empty() {
                        return Err(anyhow!(
                            "Validation error in {}: dependency '{}' key '{}' cannot be empty",
                            file_name,
                            dep_name,
                            source_key
                        ));
                    }
                }
            }

            let ref_count = ["tag", "branch", "rev", "version"]
                .iter()
                .filter(|key| dep.contains_key(**key))
                .count();
            if ref_count > 1 {
                return Err(anyhow!(
                    "Validation error in {}: dependency '{}' can use only one of 'tag', 'branch', 'rev', or 'version'",
                    file_name,
                    dep_name
                ));
            }

            if let Some(version_val) = dep.get("version") {
                let version = version_val.as_str().ok_or_else(|| {
                    anyhow!(
                        "Validation error in {}: dependency '{}' key 'version' must be a string",
                        file_name,
                        dep_name
                    )
                })?;
                if let Err(e) = semver::VersionReq::parse(version) {
                    return Err(anyhow!(
                        "Validation error in {}: dependency '{}' has invalid version requirement '{}': {}",
                        file_name,
                        dep_name,
                        version,
                        e
                    ));
                }
            }
        }
    }

    // Validate [test]
    if let Some(test_val) = data.get("test") {
        let test_tbl = test_val.as_table().ok_or_else(|| {
            anyhow!("Validation error in {}: [test] must be a table", file_name)
        })?;
        if let Some(fw_val) = test_tbl.get("framework") {
            let line_num = find_key_line_in_toml(&content, "framework", Some("test"));
            let loc = line_num.map(|l| format!(" line {}", l)).unwrap_or_default();
            let fw = fw_val.as_str().ok_or_else(|| {
                anyhow!(
                    "Validation error in {} in [test]{} key 'framework': must be a string",
                    file_name,
                    loc
                )
            })?;
            let allowed = ["auto", "ctest", "googletest", "catch2", "doctest"];
            if !allowed.contains(&fw) {
                return Err(anyhow!(
                    "Validation error in {} in [test]{} key 'framework': Unsupported test framework '{}'. Allowed: auto, ctest, googletest, catch2, doctest",
                    file_name,
                    loc,
                    fw
                ));
            }
        }
    }

    // Deserialization
    let mut config: CatchConfig = toml::from_str(&content)
        .map_err(|e| anyhow!("Failed to parse config {}: {}", file_name, e))?;

    // Check single-package dependency conflicts
    let dep_specs: Vec<(String, String, DependencyConfig)> = config
        .dependencies
        .iter()
        .map(|(name, dep)| (config.package.name.clone(), name.clone(), dep.clone()))
        .collect();
    crate::deps::detect_dependency_conflicts(&dep_specs)?;

    // Default cuda section if CUDA language is specified in build languages but no [cuda] table
    if config.build.languages.contains(&"CUDA".to_string()) && config.cuda.is_none() {
        config.cuda = Some(CudaConfig {
            arch: default_cuda_arch(),
            std: default_cuda_std(),
            flags: Vec::new(),
            separable: false,
        });
    }

    Ok(config)
}
