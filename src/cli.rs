use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use which::which;

use crate::backend::{
    detect_make_generator, read_cached_generator, resolve_generator, GeneratorPreference,
};
use crate::config::{parse_config, CatchConfig};
use crate::deps::{
    ensure_git_source_cached, find_vcpkg_root, global_cache_dir, prepare_conan_toolchain,
    vcpkg_toolchain_file,
};
use crate::generator::{generate_cmakelists, parse_cmake_format_version, GENERATED_CMAKE_FORMAT_VERSION};
use crate::lock::{load_lock, save_lock, update_lock_for_project};
use crate::runner::run_command;
use crate::templates;
use crate::watch::watch_project;
use crate::workspace::{has_workspace_section, load_workspace, select_workspace_members};

fn parse_positive_usize(value: &str) -> Result<usize, String> {
    let parsed = value
        .parse::<usize>()
        .map_err(|_| "must be a positive integer".to_string())?;
    if parsed == 0 {
        Err("must be greater than 0".to_string())
    } else {
        Ok(parsed)
    }
}

#[derive(Parser)]
#[command(name = "catch", author, version, about = "A Cargo-like tool for C++", long_about = None)]
pub struct Cli {
    #[arg(short, long, global = true, help = "Enable verbose output")]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    #[command(about = "Create a new catch C++ project")]
    New {
        #[arg(help = "Project name")]
        name: String,

        #[arg(long, help = "Create a library project (type = \"lib\")")]
        lib: bool,

        #[arg(long, help = "Enable CUDA support")]
        cuda: bool,

        #[arg(long, help = "Enable MLIR/LLVM support")]
        mlir: bool,

        #[arg(
            long,
            value_name = "NAME",
            value_parser = ["basic", "kernel", "inference", "dialect", "pass"],
            help = "Project template (basic, kernel, inference, dialect, pass)"
        )]
        template: Option<String>,

        #[arg(
            long,
            value_name = "IDE",
            value_parser = ["vscode", "clion"],
            help = "Also generate IDE integration files (vscode or clion)"
        )]
        ide: Option<String>,

        #[arg(short, long, help = "Force overwrite without prompt")]
        force: bool,
    },

    #[command(about = "Initialize a catch project in the current directory")]
    Init {
        #[arg(long, help = "Package name (defaults to current directory name)")]
        name: Option<String>,

        #[arg(long, help = "Create a library project (type = \"lib\")")]
        lib: bool,

        #[arg(long, help = "Enable CUDA support")]
        cuda: bool,

        #[arg(long, help = "Enable MLIR/LLVM support")]
        mlir: bool,

        #[arg(
            long,
            value_name = "NAME",
            value_parser = ["basic", "kernel", "inference", "dialect", "pass"],
            help = "Project template (basic, kernel, inference, dialect, pass)"
        )]
        template: Option<String>,

        #[arg(
            long,
            value_name = "IDE",
            value_parser = ["vscode", "clion"],
            help = "Also generate IDE integration files (vscode or clion)"
        )]
        ide: Option<String>,

        #[arg(short, long, help = "Overwrite existing catch.toml without prompt")]
        force: bool,
    },

    #[command(about = "Build the project")]
    Build {
        #[arg(long, help = "Build in Release mode")]
        release: bool,

        #[arg(
            long,
            value_name = "auto|ninja|make",
            value_parser = ["auto", "ninja", "make"],
            help = "CMake generator backend (overrides [build].generator)"
        )]
        generator: Option<String>,

        #[arg(
            short = 'j',
            long,
            value_name = "N",
            value_parser = parse_positive_usize,
            help = "Number of parallel build jobs"
        )]
        jobs: Option<usize>,

        #[arg(
            short = 't',
            long,
            value_name = "NAME",
            help = "Build a specific CMake target"
        )]
        target: Option<String>,

        #[arg(long, value_name = "NAME", help = "Cross-compilation profile from catch.toml")]
        profile: Option<String>,

        #[arg(
            short = 'p',
            long,
            value_name = "PKG",
            help = "Workspace package to build"
        )]
        package: Option<String>,

        #[arg(long, help = "Force CMake reconfigure even if configuration is unchanged")]
        reconfigure: bool,

        #[arg(long, help = "Keep generated CMakeLists.txt editable after building")]
        keep_cmake: bool,
    },

    #[command(about = "Build and run the main executable")]
    Run {
        #[arg(long, help = "Build in Release mode")]
        release: bool,

        #[arg(
            long,
            value_name = "auto|ninja|make",
            value_parser = ["auto", "ninja", "make"],
            help = "CMake generator backend (overrides [build].generator)"
        )]
        generator: Option<String>,

        #[arg(
            short = 'j',
            long,
            value_name = "N",
            value_parser = parse_positive_usize,
            help = "Number of parallel build jobs"
        )]
        jobs: Option<usize>,

        #[arg(long, value_name = "NAME", help = "Cross-compilation profile from catch.toml")]
        profile: Option<String>,

        #[arg(
            short = 'p',
            long,
            value_name = "PKG",
            help = "Workspace package to run"
        )]
        package: Option<String>,

        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments passed to executable after '--'"
        )]
        args: Vec<String>,
    },

    #[command(about = "Run tests with ctest")]
    Test {
        #[arg(long, help = "Build in Release mode before testing")]
        release: bool,

        #[arg(
            long,
            value_name = "auto|ninja|make",
            value_parser = ["auto", "ninja", "make"],
            help = "CMake generator backend (overrides [build].generator)"
        )]
        generator: Option<String>,

        #[arg(
            short = 'j',
            long,
            value_name = "N",
            value_parser = parse_positive_usize,
            help = "Number of parallel build jobs"
        )]
        jobs: Option<usize>,

        #[arg(long, value_name = "NAME", help = "Cross-compilation profile from catch.toml")]
        profile: Option<String>,

        #[arg(
            short = 'p',
            long,
            value_name = "PKG",
            help = "Workspace package to test"
        )]
        package: Option<String>,
    },

    #[command(about = "Watch files for changes and rebuild automatically")]
    Watch {
        #[arg(long, help = "Build in Release mode")]
        release: bool,

        #[arg(long, help = "Run tests on each rebuild")]
        test: bool,

        #[arg(long, help = "Run executable on each rebuild")]
        run: bool,

        #[arg(
            long,
            value_name = "auto|ninja|make",
            value_parser = ["auto", "ninja", "make"],
            help = "CMake generator backend"
        )]
        generator: Option<String>,

        #[arg(
            short = 'j',
            long,
            value_name = "N",
            value_parser = parse_positive_usize,
            help = "Number of parallel build jobs"
        )]
        jobs: Option<usize>,

        #[arg(long, value_name = "NAME", help = "Cross-compilation profile from catch.toml")]
        profile: Option<String>,

        #[arg(
            short = 'p',
            long,
            value_name = "PKG",
            help = "Workspace package to watch"
        )]
        package: Option<String>,

        #[arg(
            long,
            default_value = "500",
            help = "Polling interval in milliseconds"
        )]
        interval: u64,

        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments passed to executable when --run is enabled"
        )]
        args: Vec<String>,
    },

    #[command(about = "Remove the build directory (or dependency cache with --cache)")]
    Clean {
        #[arg(long, help = "Also remove the global Catch dependency cache")]
        cache: bool,

        #[arg(
            short = 'p',
            long,
            value_name = "PKG",
            help = "Workspace package to clean"
        )]
        package: Option<String>,
    },

    #[command(about = "Add a git, local path, vcpkg, or conan dependency")]
    Add {
        #[arg(help = "Git repository URL (omit when using --path, --vcpkg, or --conan)")]
        url: Option<String>,

        #[arg(long, value_name = "DIR", help = "Local path dependency")]
        path: Option<String>,

        #[arg(long, value_name = "PKG", help = "vcpkg package name")]
        vcpkg: Option<String>,

        #[arg(long, value_name = "REF", help = "Conan package reference (e.g. fmt/10.2.1)")]
        conan: Option<String>,

        #[arg(short, long, help = "Git tag")]
        tag: Option<String>,

        #[arg(short, long, help = "Git branch")]
        branch: Option<String>,

        #[arg(short, long, help = "Git revision / commit hash")]
        rev: Option<String>,

        #[arg(
            long,
            value_name = "REQ",
            help = "Semver requirement matched against git tags (e.g. ^10.1)"
        )]
        version: Option<String>,

        #[arg(short, long, help = "Dependency name override")]
        name: Option<String>,

        #[arg(long, help = "CMake target override (e.g. fmt::fmt)")]
        target: Option<String>,
    },

    #[command(about = "Remove a dependency")]
    Remove {
        #[arg(help = "Dependency name")]
        name: String,
    },

    #[command(about = "Update dependency lock file")]
    Update {
        #[arg(help = "Specific dependency name to update")]
        name: Option<String>,
    },

    #[command(about = "List and audit project dependencies")]
    Deps {
        #[arg(long, help = "Exit non-zero if the lock file is missing or stale")]
        check: bool,
    },

    #[command(about = "Keep the generated CMakeLists.txt as a user-editable file")]
    Eject,

    #[command(about = "Generate IDE configuration files or setup hints")]
    Ide {
        #[arg(
            value_name = "vscode|clion",
            value_parser = ["vscode", "clion"],
            help = "Target IDE (vscode or clion)"
        )]
        editor: String,
    },

    #[command(about = "Generate project documentation")]
    Docs {
        #[arg(long, help = "Print documentation to stdout instead of file")]
        stdout: bool,
    },

    #[command(about = "Check system toolchain dependencies")]
    Doctor,

    #[command(about = "Detect an existing CMakeLists.txt and build it with CMake")]
    Cmake {
        #[arg(
            help = "Path to directory containing CMakeLists.txt or CMakeLists.txt itself (defaults to current directory)"
        )]
        path: Option<String>,

        #[arg(long, help = "Build in Release mode")]
        release: bool,

        #[arg(short, long, help = "Build a specific target")]
        target: Option<String>,

        #[arg(long, default_value = "build", help = "Build directory")]
        build_dir: String,

        #[arg(
            long,
            value_name = "auto|ninja|make",
            value_parser = ["auto", "ninja", "make"],
            help = "CMake generator backend (defaults to auto)"
        )]
        generator: Option<String>,

        #[arg(
            short = 'j',
            long,
            value_name = "N",
            value_parser = parse_positive_usize,
            help = "Number of parallel build jobs"
        )]
        jobs: Option<usize>,

        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Additional arguments passed to CMake configure"
        )]
        args: Vec<String>,
    },
}

#[derive(Debug, Clone, Default)]
pub struct BuildOptions {
    pub release: bool,
    pub generator: Option<String>,
    pub jobs: Option<usize>,
    pub target: Option<String>,
    pub profile: Option<String>,
    pub package: Option<String>,
    pub reconfigure: bool,
    pub keep_cmake: bool,
}

#[derive(Debug, Clone)]
pub struct CmakeOptions {
    pub path: Option<String>,
    pub release: bool,
    pub target: Option<String>,
    pub build_dir: String,
    pub generator: Option<String>,
    pub jobs: Option<usize>,
    pub args: Vec<String>,
}

pub fn is_tool_available(name: &str) -> bool {
    which(name).is_ok()
}

fn sync_compile_commands(project_dir: &Path, build_dir: &Path) -> Result<()> {
    let source = build_dir.join("compile_commands.json");
    if source.exists() {
        std::fs::copy(source, project_dir.join("compile_commands.json"))?;
    }
    Ok(())
}

fn select_generator(preference: Option<&str>, build_dir: &Path) -> Result<Option<String>> {
    let preference = match preference {
        Some(value) => GeneratorPreference::parse(value)?,
        None => GeneratorPreference::Auto,
    };
    let cached = read_cached_generator(build_dir);

    resolve_generator(
        preference,
        cached.as_deref(),
        is_tool_available("ninja"),
        detect_make_generator(),
    )
    .with_context(|| {
        format!(
            "Cannot select a CMake generator for build directory '{}'",
            build_dir.display()
        )
    })
}

pub fn infer_dep_name_from_url(url: &str) -> String {
    let mut cleaned = url.trim_end_matches('/');
    if cleaned.ends_with(".git") {
        cleaned = &cleaned[..cleaned.len() - 4];
    }
    let name = cleaned.split('/').next_back().unwrap_or("dep");
    if name.is_empty() {
        "dep".to_string()
    } else {
        name.to_string()
    }
}

pub fn infer_dep_name_from_path(path: &str) -> String {
    let cleaned = path.trim_end_matches(['/', '\\']);
    Path::new(cleaned)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("dep")
        .to_string()
}

pub fn infer_dep_name_from_pkg_spec(spec: &str) -> String {
    let base = spec
        .split(['/', ':', '@'])
        .next()
        .unwrap_or("dep")
        .trim();
    if base.is_empty() {
        "dep".to_string()
    } else {
        base.to_string()
    }
}

fn detect_llvm_mlir_dirs() -> (String, String) {
    if let Ok(output) = Command::new("llvm-config").arg("--cmakedir").output() {
        if output.status.success() {
            let llvm_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !llvm_dir.is_empty() && Path::new(&llvm_dir).is_dir() {
                let mlir_candidate = Path::new(&llvm_dir)
                    .parent()
                    .map(|p| p.join("mlir"))
                    .filter(|p| p.is_dir())
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| "/path/to/llvm-build/lib/cmake/mlir".to_string());
                return (llvm_dir, mlir_candidate);
            }
        }
    }
    (
        "/path/to/llvm-build/lib/cmake/llvm".to_string(),
        "/path/to/llvm-build/lib/cmake/mlir".to_string(),
    )
}

fn sanitize_cpp_ident(name: &str) -> String {
    let mut out = String::new();
    for (idx, c) in name.chars().enumerate() {
        if c.is_ascii_alphanumeric() || c == '_' {
            if idx == 0 && c.is_ascii_digit() {
                out.push('_');
            }
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "project".to_string()
    } else {
        out
    }
}

fn to_pascal_case(name: &str) -> String {
    let mut out = String::new();
    for part in name.split(['-', '_', ' ']).filter(|s| !s.is_empty()) {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            for rest in chars {
                out.push(rest);
            }
        }
    }
    if out.is_empty() {
        "Demo".to_string()
    } else {
        out
    }
}

fn write_if_missing_or_force(path: &Path, content: &str, force: bool) -> Result<()> {
    if path.exists() && !force {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn scaffold_project(
    project_dir: &Path,
    name: &str,
    lib: bool,
    cuda: bool,
    mlir: bool,
    template: Option<&str>,
    ide: Option<&str>,
    is_init: bool,
    force: bool,
) -> Result<()> {
    let tpl = template.unwrap_or("basic");
    let use_cuda = cuda || matches!(tpl, "kernel" | "inference");
    let use_mlir = mlir || matches!(tpl, "dialect" | "pass");

    if use_cuda && use_mlir {
        bail!("Cannot combine CUDA and MLIR templates in the same scaffold.");
    }
    if (tpl == "kernel" || tpl == "inference") && mlir {
        bail!("Template '{}' is a CUDA template and cannot be combined with --mlir.", tpl);
    }
    if (tpl == "dialect" || tpl == "pass") && cuda {
        bail!("Template '{}' is an MLIR template and cannot be combined with --cuda.", tpl);
    }

    std::fs::create_dir_all(project_dir)?;
    let src_dir = project_dir.join("src");
    let inc_dir = project_dir.join("include");
    std::fs::create_dir_all(&src_dir)?;

    let mut langs = vec!["CXX"];
    if use_cuda {
        langs.push("CUDA");
    }

    let cuda_sec = if use_cuda {
        "\n[cuda]\narch = [\"native\"]\nstd = \"17\"\nflags = []\n".to_string()
    } else {
        String::new()
    };

    let ns = sanitize_cpp_ident(name);
    let prefix = to_pascal_case(name);
    let guard = ns.to_ascii_uppercase();

    let llvm_sec = if use_mlir {
        let (llvm_dir, mlir_dir) = detect_llvm_mlir_dirs();
        let extra_libs = match tpl {
            "dialect" => "[\"MLIRIR\", \"MLIRParser\", \"MLIRSupport\", \"MLIRSideEffectInterfaces\"]",
            "pass" => "[\"MLIRIR\", \"MLIRPass\", \"MLIRParser\", \"MLIRSupport\"]",
            _ => "[\"MLIRIR\", \"MLIRParser\", \"MLIRSupport\"]",
        };
        let tablegen_sec = if tpl == "dialect" {
            format!(
                "\n[[llvm.tablegen]]\ntd = \"include/Dialect/{p}Dialect.td\"\noutput = \"include/Dialect/{p}Dialect.h.inc\"\nflags = [\"-gen-dialect-decls\"]\ntarget = \"{p}DialectDeclsIncGen\"\n\n[[llvm.tablegen]]\ntd = \"include/Dialect/{p}Dialect.td\"\noutput = \"include/Dialect/{p}Dialect.cpp.inc\"\nflags = [\"-gen-dialect-defs\"]\ntarget = \"{p}DialectDefsIncGen\"\n\n[[llvm.tablegen]]\ntd = \"include/Dialect/{p}Ops.td\"\noutput = \"include/Dialect/{p}Ops.h.inc\"\nflags = [\"-gen-op-decls\"]\ntarget = \"{p}OpsDeclsIncGen\"\n\n[[llvm.tablegen]]\ntd = \"include/Dialect/{p}Ops.td\"\noutput = \"include/Dialect/{p}Ops.cpp.inc\"\nflags = [\"-gen-op-defs\"]\ntarget = \"{p}OpsDefsIncGen\"\n",
                p = prefix
            )
        } else {
            String::new()
        };
        format!(
            "\n[llvm]\ndir = \"{}\"\nmlir_dir = \"{}\"\nmlir = true\ncomponents = [\"Support\", \"Core\"]\nmlir_libs = {}\n{}",
            llvm_dir, mlir_dir, extra_libs, tablegen_sec
        )
    } else {
        String::new()
    };

    let pkg_type = if lib { "lib" } else { "bin" };
    let langs_formatted = format!("{:?}", langs).replace('\'', "\"");
    let catch_toml = templates::CATCH_TOML_TEMPLATE
        .replace("{name}", name)
        .replace("{pkg_type}", pkg_type)
        .replace("{languages}", &langs_formatted)
        .replace("{cuda_section}", &cuda_sec)
        .replace("{llvm_section}", &llvm_sec);

    let overwrite_existing = force || !is_init;
    std::fs::write(project_dir.join("catch.toml"), catch_toml)?;
    write_if_missing_or_force(
        &project_dir.join(".gitignore"),
        templates::GITIGNORE_TEMPLATE,
        overwrite_existing,
    )?;

    if !is_init || (src_dir.read_dir()?.next().is_none() || force) {
        if use_mlir {
            match tpl {
                "dialect" => {
                    let dialect_inc = inc_dir.join("Dialect");
                    std::fs::create_dir_all(&dialect_inc)?;
                    let render = |s: &str| {
                        s.replace("{name}", name)
                            .replace("{ns}", &ns)
                            .replace("{Prefix}", &prefix)
                            .replace("{GUARD}", &guard)
                    };
                    write_if_missing_or_force(
                        &dialect_inc.join(format!("{}Dialect.td", prefix)),
                        &render(templates::MLIR_DIALECT_TD_TEMPLATE),
                        overwrite_existing,
                    )?;
                    write_if_missing_or_force(
                        &dialect_inc.join(format!("{}Ops.td", prefix)),
                        &render(templates::MLIR_OPS_TD_TEMPLATE),
                        overwrite_existing,
                    )?;
                    write_if_missing_or_force(
                        &dialect_inc.join(format!("{}Dialect.h", prefix)),
                        &render(templates::MLIR_DIALECT_H_TEMPLATE),
                        overwrite_existing,
                    )?;
                    write_if_missing_or_force(
                        &src_dir.join(format!("{}Dialect.cpp", prefix)),
                        &render(templates::MLIR_DIALECT_CPP_TEMPLATE),
                        overwrite_existing,
                    )?;
                    write_if_missing_or_force(
                        &src_dir.join("main.cpp"),
                        &render(templates::MLIR_DIALECT_MAIN_CPP_TEMPLATE),
                        overwrite_existing,
                    )?;
                }
                "pass" => {
                    let passes_inc = inc_dir.join("Passes");
                    std::fs::create_dir_all(&passes_inc)?;
                    let render = |s: &str| s.replace("{ns}", &ns);
                    write_if_missing_or_force(
                        &passes_inc.join("DemoPass.h"),
                        &render(templates::MLIR_PASS_H_TEMPLATE),
                        overwrite_existing,
                    )?;
                    write_if_missing_or_force(
                        &src_dir.join("DemoPass.cpp"),
                        &render(templates::MLIR_PASS_CPP_TEMPLATE),
                        overwrite_existing,
                    )?;
                    write_if_missing_or_force(
                        &src_dir.join("main.cpp"),
                        &render(templates::MLIR_PASS_MAIN_CPP_TEMPLATE),
                        overwrite_existing,
                    )?;
                }
                _ => {
                    write_if_missing_or_force(
                        &src_dir.join("main.cpp"),
                        templates::MLIR_MAIN_CPP_TEMPLATE,
                        overwrite_existing,
                    )?;
                }
            }
        } else if use_cuda {
            match tpl {
                "kernel" => {
                    std::fs::create_dir_all(&inc_dir)?;
                    write_if_missing_or_force(
                        &inc_dir.join("kernels.cuh"),
                        templates::CUDA_KERNEL_CUH_TEMPLATE,
                        overwrite_existing,
                    )?;
                    write_if_missing_or_force(
                        &src_dir.join("main.cu"),
                        templates::CUDA_KERNEL_MAIN_CU_TEMPLATE,
                        overwrite_existing,
                    )?;
                }
                "inference" => {
                    std::fs::create_dir_all(&inc_dir)?;
                    write_if_missing_or_force(
                        &inc_dir.join("tensor.cuh"),
                        templates::CUDA_INFERENCE_CUH_TEMPLATE,
                        overwrite_existing,
                    )?;
                    write_if_missing_or_force(
                        &src_dir.join("main.cu"),
                        templates::CUDA_INFERENCE_MAIN_CU_TEMPLATE,
                        overwrite_existing,
                    )?;
                }
                _ => {
                    write_if_missing_or_force(
                        &src_dir.join("main.cu"),
                        templates::MAIN_CU_TEMPLATE,
                        overwrite_existing,
                    )?;
                }
            }
        } else if lib {
            std::fs::create_dir_all(&inc_dir)?;
            let tests_dir = project_dir.join("tests");
            std::fs::create_dir_all(&tests_dir)?;
            write_if_missing_or_force(
                &inc_dir.join(format!("{}.hpp", ns)),
                &templates::LIB_HPP_TEMPLATE.replace("{name}", &ns),
                overwrite_existing,
            )?;
            write_if_missing_or_force(
                &src_dir.join(format!("{}.cpp", ns)),
                &templates::LIB_CPP_TEMPLATE.replace("{name}", &ns),
                overwrite_existing,
            )?;
            write_if_missing_or_force(
                &tests_dir.join(format!("test_{}.cpp", ns)),
                &templates::LIB_TEST_CPP_TEMPLATE.replace("{name}", &ns),
                overwrite_existing,
            )?;
        } else {
            write_if_missing_or_force(
                &src_dir.join("main.cpp"),
                templates::MAIN_CPP_TEMPLATE,
                overwrite_existing,
            )?;
        }
    }

    if let Some(editor) = ide {
        generate_ide_config(project_dir, editor)?;
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn cmd_new(
    name: &str,
    lib: bool,
    cuda: bool,
    mlir: bool,
    template: Option<String>,
    ide: Option<String>,
    force: bool,
) -> Result<()> {
    let project_dir = std::env::current_dir()?.join(name);

    if project_dir.exists() && project_dir.read_dir()?.next().is_some() {
        println!("Directory '{}' exists and is not empty.", name);
        if !force {
            print!("Overwrite files in this directory? [y/N]: ");
            io::stdout().flush()?;
            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            if input.trim().to_lowercase() != "y" {
                println!("Aborted.");
                std::process::exit(1);
            }
        }
    }

    scaffold_project(
        &project_dir,
        name,
        lib,
        cuda,
        mlir,
        template.as_deref(),
        ide.as_deref(),
        false,
        force,
    )?;

    println!("Created catch project '{}'.", name);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn cmd_init(
    name: Option<String>,
    lib: bool,
    cuda: bool,
    mlir: bool,
    template: Option<String>,
    ide: Option<String>,
    force: bool,
) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let toml_path = project_dir.join("catch.toml");
    if toml_path.exists() && !force {
        bail!(
            "catch.toml already exists in {}. Use '--force' to overwrite it.",
            project_dir.display()
        );
    }

    let inferred_name = name.unwrap_or_else(|| {
        project_dir
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("my_project")
            .to_string()
    });

    scaffold_project(
        &project_dir,
        &inferred_name,
        lib,
        cuda,
        mlir,
        template.as_deref(),
        ide.as_deref(),
        true,
        force,
    )?;

    println!(
        "Initialized catch project '{}' in {}",
        inferred_name,
        project_dir.display()
    );
    Ok(())
}

pub fn ensure_cmakelists(project_dir: &Path, verbose: bool) -> Result<CatchConfig> {
    let config_path = project_dir.join("catch.toml");
    if !config_path.exists() {
        bail!(
            "catch.toml not found in {}. Run 'catch init' to initialize an existing directory or 'catch new <name>' to create a new project.",
            project_dir.display()
        );
    }

    let cfg = parse_config(&config_path)?;
    if !cfg.build.generate_cmakelists {
        let cmakelists_path = project_dir.join("CMakeLists.txt");
        if !cmakelists_path.exists() {
            bail!(
                "[build].generate_cmakelists = false but {} does not exist",
                cmakelists_path.display()
            );
        }
        if verbose {
            println!("Using existing CMakeLists.txt (generation disabled).");
        }
        return Ok(cfg);
    }

    let lock_data = update_lock_for_project(project_dir, None)?;

    let cmake_content = generate_cmakelists(&cfg, project_dir, Some(&lock_data));
    let cmakelists_path = project_dir.join("CMakeLists.txt");

    if cmakelists_path.exists() {
        let existing = std::fs::read_to_string(&cmakelists_path)?;
        if !existing.starts_with("# Generated by catch. Do not edit.") {
            bail!(
                "Existing CMakeLists.txt was not generated by catch. Refusing to overwrite user file. \
                 Set '[build] generate_cmakelists = false' in catch.toml or use 'catch cmake'."
            );
        }
        if verbose {
            if let Some(prev_ver) = parse_cmake_format_version(&existing) {
                if prev_ver != GENERATED_CMAKE_FORMAT_VERSION {
                    println!(
                        "Upgrading generated CMakeLists.txt format v{} -> v{}.",
                        prev_ver, GENERATED_CMAKE_FORMAT_VERSION
                    );
                }
            }
        }
    }

    std::fs::write(&cmakelists_path, cmake_content)?;
    if verbose {
        println!("Generated CMakeLists.txt successfully.");
    }

    Ok(cfg)
}

fn compute_configure_stamp(
    cmake_lists_content: &str,
    configure_cmd: &[String],
) -> String {
    let mut hasher = DefaultHasher::new();
    cmake_lists_content.hash(&mut hasher);
    configure_cmd.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn build_single_project(
    project_dir: &Path,
    options: &BuildOptions,
    verbose: bool,
) -> Result<CatchConfig> {
    let start = Instant::now();
    println!("[1/3] Preparing build configuration...");
    let mut cfg = ensure_cmakelists(project_dir, verbose)?;

    if !is_tool_available("cmake") {
        bail!(
            "'cmake' not found in PATH – install CMake 3.24+ and run 'catch doctor'."
        );
    }

    if cfg.build.languages.contains(&"CUDA".to_string()) && !is_tool_available("nvcc") {
        eprintln!(
            "Warning: CUDA is enabled but 'nvcc' was not found – run 'catch doctor' if configuration fails."
        );
    }

    if let Some(ref llvm) = cfg.llvm {
        if let Some(ref dir) = llvm.dir {
            if !Path::new(dir).is_dir() {
                bail!(
                    "LLVM_DIR does not exist: {} – run 'catch doctor' for details.",
                    dir
                );
            }
        }
        if llvm.mlir {
            if let Some(ref mlir_dir) = llvm.mlir_dir {
                if !Path::new(mlir_dir).is_dir() {
                    bail!(
                        "MLIR_DIR does not exist: {} – run 'catch doctor' for details.",
                        mlir_dir
                    );
                }
            }
        }
    }

    let build_rel = if let Some(ref prof_name) = options.profile {
        format!("build/{}", prof_name)
    } else {
        "build".to_string()
    };
    let build_dir = project_dir.join(&build_rel);

    let active_profile = if let Some(ref prof_name) = options.profile {
        let prof = cfg.profile.get(prof_name).ok_or_else(|| {
            let available: Vec<&str> = cfg.profile.keys().map(String::as_str).collect();
            if available.is_empty() {
                anyhow!(
                    "Profile '{}' not found in catch.toml (no [profile.*] sections defined).",
                    prof_name
                )
            } else {
                anyhow!(
                    "Profile '{}' not found in catch.toml. Available profiles: {}",
                    prof_name,
                    available.join(", ")
                )
            }
        })?;
        Some((prof_name.as_str(), prof.clone()))
    } else {
        None
    };

    let generator_preference = options
        .generator
        .as_deref()
        .or(cfg.build.generator.as_deref());
    let generator = select_generator(generator_preference, &build_dir)?;

    let build_type = if options.release { "Release" } else { "Debug" };
    let mut configure_cmd = vec![
        "cmake".to_string(),
        "-S".to_string(),
        ".".to_string(),
        "-B".to_string(),
        build_rel.clone(),
    ];

    if let Some(generator) = generator {
        configure_cmd.push("-G".to_string());
        configure_cmd.push(generator);
    }

    configure_cmd.push(format!("-DCMAKE_BUILD_TYPE={}", build_type));

    if let Some(ref llvm) = cfg.llvm {
        if let Some(ref dir) = llvm.dir {
            configure_cmd.push(format!("-DLLVM_DIR={}", dir));
        }
        if let Some(ref mlir_dir) = llvm.mlir_dir {
            configure_cmd.push(format!("-DMLIR_DIR={}", mlir_dir));
        }
    }

    // Apply shared global git source cache when available
    let lock_data = load_lock(&project_dir.join("catch.lock"));
    for (dep_name, dep) in &cfg.dependencies {
        if let Some(ref url) = dep.git {
            if let Some(commit) = lock_data
                .dependencies
                .get(dep_name)
                .and_then(|entry| entry.commit.as_deref())
            {
                if let Some(cached_dir) = ensure_git_source_cached(dep_name, url, commit, verbose)
                {
                    let upper = dep_name.to_ascii_uppercase();
                    configure_cmd.push(format!(
                        "-DFETCHCONTENT_SOURCE_DIR_{}={}",
                        upper,
                        cached_dir.to_string_lossy()
                    ));
                }
            }
        }
    }

    // Apply vcpkg / conan toolchains if used
    let has_vcpkg = cfg.dependencies.values().any(|d| d.is_vcpkg());
    let conan_pkgs: Vec<String> = cfg
        .dependencies
        .values()
        .filter_map(|d| d.conan.clone())
        .collect();

    let mut profile_has_toolchain = false;
    if let Some((_, ref prof)) = active_profile {
        if let Some(ref tc) = prof.toolchain_file {
            let tc_path = if Path::new(tc).is_absolute() {
                PathBuf::from(tc)
            } else {
                project_dir.join(tc)
            };
            configure_cmd.push(format!("-DCMAKE_TOOLCHAIN_FILE={}", tc_path.display()));
            profile_has_toolchain = true;
        }
        if let Some(ref sys_name) = prof.system_name {
            configure_cmd.push(format!("-DCMAKE_SYSTEM_NAME={}", sys_name));
        }
        if let Some(ref sys_proc) = prof.system_processor {
            configure_cmd.push(format!("-DCMAKE_SYSTEM_PROCESSOR={}", sys_proc));
        }
        if let Some(ref cc) = prof.c_compiler {
            configure_cmd.push(format!("-DCMAKE_C_COMPILER={}", cc));
        }
        if let Some(ref cxx) = prof.cxx_compiler {
            configure_cmd.push(format!("-DCMAKE_CXX_COMPILER={}", cxx));
        }
        if let Some(ref nvcc) = prof.cuda_compiler {
            configure_cmd.push(format!("-DCMAKE_CUDA_COMPILER={}", nvcc));
        }
        if let Some(ref sysroot) = prof.sysroot {
            configure_cmd.push(format!("-DCMAKE_SYSROOT={}", sysroot));
        }
        if !prof.flags.is_empty() || !prof.defines.is_empty() {
            let mut extra_cxx = prof.flags.clone();
            for def in &prof.defines {
                extra_cxx.push(format!("-D{}", def));
            }
            configure_cmd.push(format!("-DCMAKE_CXX_FLAGS={}", extra_cxx.join(" ")));
        }
        for arg in &prof.cmake_args {
            configure_cmd.push(arg.clone());
        }
    }

    if has_vcpkg && !profile_has_toolchain {
        let vcpkg_tc = vcpkg_toolchain_file()?;
        configure_cmd.push(format!("-DCMAKE_TOOLCHAIN_FILE={}", vcpkg_tc.display()));
    }

    if !conan_pkgs.is_empty() {
        std::fs::create_dir_all(&build_dir)?;
        let conan_tc = prepare_conan_toolchain(&build_dir, build_type, &conan_pkgs, verbose)?;
        if !has_vcpkg && !profile_has_toolchain {
            configure_cmd.push(format!("-DCMAKE_TOOLCHAIN_FILE={}", conan_tc.display()));
        } else if let Some(conan_dir) = conan_tc.parent() {
            configure_cmd.push(format!("-DCMAKE_PREFIX_PATH={}", conan_dir.display()));
        }
    }

    for arg in &cfg.build.cmake_args {
        configure_cmd.push(arg.clone());
    }

    let cmakelists_text = std::fs::read_to_string(project_dir.join("CMakeLists.txt"))?;
    let stamp = compute_configure_stamp(&cmakelists_text, &configure_cmd);
    let stamp_path = build_dir.join(".catch-stamp");
    let cache_exists = build_dir.join("CMakeCache.txt").is_file();
    let stamp_matches = !options.reconfigure
        && cache_exists
        && std::fs::read_to_string(&stamp_path).ok().as_deref() == Some(stamp.as_str());

    if stamp_matches {
        println!("[2/3] Configuration up to date (skipping CMake reconfigure).");
    } else {
        println!("[2/3] Configuring CMake ({})...", build_type);
        if let Err(e) = run_command(&configure_cmd, Some(project_dir), verbose, true, false) {
            if cfg.llvm.is_some() {
                eprintln!("Set [llvm].dir and mlir_dir to the cmake folders inside your LLVM build, not a system LLVM package without MLIR.");
            }
            return Err(e);
        }
        std::fs::create_dir_all(&build_dir)?;
        let _ = std::fs::write(&stamp_path, &stamp);
    }

    println!("[3/3] Building '{}'...", cfg.package.name);
    let mut build_cmd = vec![
        "cmake".to_string(),
        "--build".to_string(),
        build_rel.clone(),
        "--config".to_string(),
        build_type.to_string(),
    ];

    if let Some(jobs) = options.jobs.or(cfg.build.jobs) {
        build_cmd.push("--parallel".to_string());
        build_cmd.push(jobs.to_string());
    }

    if let Some(ref target) = options.target {
        build_cmd.push("--target".to_string());
        build_cmd.push(target.clone());
    }

    run_command(&build_cmd, Some(project_dir), verbose, true, false)?;

    if let Err(e) = sync_compile_commands(project_dir, &build_dir) {
        if verbose {
            eprintln!("Warning: could not copy compile_commands.json: {}", e);
        }
    }

    if options.keep_cmake && cfg.build.generate_cmakelists {
        eject_project(project_dir)?;
        cfg.build.generate_cmakelists = false;
    }

    println!(
        "Finished '{}' ({}) in {:.2}s",
        cfg.package.name,
        build_type,
        start.elapsed().as_secs_f64()
    );

    Ok(cfg)
}

pub fn cmd_build(options: &BuildOptions, verbose: bool) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");

    if has_workspace_section(&config_path) {
        let ws = load_workspace(&project_dir)?;
        let selected = select_workspace_members(&ws, options.package.as_deref())?;
        for member in selected {
            println!("=== Workspace package '{}' ({}) ===", member.name, member.rel_path);
            build_single_project(&member.dir, options, verbose)?;
        }
        return Ok(());
    }

    build_single_project(&project_dir, options, verbose)?;
    Ok(())
}

fn find_built_executable(project_dir: &Path, cfg: &CatchConfig, options: &BuildOptions) -> Result<PathBuf> {
    if cfg.package.r#type != "bin" {
        bail!("'catch run' can only be executed on binary packages (type = 'bin').");
    }

    let exe_name = if cfg!(windows) {
        format!("{}.exe", cfg.package.name)
    } else {
        cfg.package.name.clone()
    };

    let build_dir = if let Some(ref prof_name) = options.profile {
        project_dir.join("build").join(prof_name)
    } else {
        project_dir.join("build")
    };

    let mut exe_path = build_dir.join(&exe_name);
    if cfg!(windows) && !exe_path.exists() {
        let sub = if options.release { "Release" } else { "Debug" };
        exe_path = build_dir.join(sub).join(&exe_name);
    }

    if !exe_path.exists() {
        bail!("Executable not found at {}", exe_path.display());
    }

    Ok(exe_path)
}

#[allow(clippy::too_many_arguments)]
pub fn cmd_run(
    release: bool,
    verbose: bool,
    generator: Option<String>,
    jobs: Option<usize>,
    profile: Option<String>,
    package: Option<String>,
    run_args: Vec<String>,
) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");

    let (target_dir, cfg) = if has_workspace_section(&config_path) {
        let ws = load_workspace(&project_dir)?;
        let selected = select_workspace_members(&ws, package.as_deref())?;
        let bin_members: Vec<_> = selected
            .iter()
            .copied()
            .filter(|m| m.config.package.r#type == "bin")
            .collect();

        let target_member = match bin_members.len() {
            0 => bail!("No binary package (type = \"bin\") found in selected workspace members."),
            1 => bin_members[0],
            _ => bail!(
                "Multiple binary packages in workspace ({}). Specify one with '-p <name>'.",
                bin_members
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };

        let opts = BuildOptions {
            release,
            generator: generator.clone(),
            jobs,
            target: None,
            profile: profile.clone(),
            package: None,
            reconfigure: false,
            keep_cmake: false,
        };
        for member in &ws.members {
            if member.dir == target_member.dir
                || target_member
                    .config
                    .dependencies
                    .values()
                    .any(|d| d.path.is_some())
            {
                build_single_project(&member.dir, &opts, verbose)?;
                if member.dir == target_member.dir {
                    break;
                }
            }
        }
        (target_member.dir.clone(), target_member.config.clone())
    } else {
        let opts = BuildOptions {
            release,
            generator: generator.clone(),
            jobs,
            target: None,
            profile: profile.clone(),
            package: None,
            reconfigure: false,
            keep_cmake: false,
        };
        let cfg = build_single_project(&project_dir, &opts, verbose)?;
        (project_dir.clone(), cfg)
    };

    let build_opts = BuildOptions {
        release,
        generator,
        jobs,
        target: None,
        profile,
        package,
        reconfigure: false,
        keep_cmake: false,
    };
    let exe_path = find_built_executable(&target_dir, &cfg, &build_opts)?;

    let mut exec_args = vec![exe_path.to_string_lossy().to_string()];
    let filtered_args: Vec<_> = if !run_args.is_empty() && run_args[0] == "--" {
        run_args[1..].to_vec()
    } else {
        run_args
    };
    exec_args.extend(filtered_args);

    run_command(&exec_args, Some(&target_dir), verbose, true, false)?;
    Ok(())
}

fn test_single_project(
    project_dir: &Path,
    options: &BuildOptions,
    verbose: bool,
) -> Result<()> {
    build_single_project(project_dir, options, verbose)?;

    if !is_tool_available("ctest") {
        bail!("'ctest' not found in PATH – install CMake and run 'catch doctor'.");
    }

    let build_rel = if let Some(ref prof_name) = options.profile {
        format!("build/{}", prof_name)
    } else {
        "build".to_string()
    };

    let ctest_cmd = vec!["ctest", "--test-dir", &build_rel, "--output-on-failure"];
    run_command(&ctest_cmd, Some(project_dir), verbose, true, false)?;
    Ok(())
}

pub fn cmd_test(
    release: bool,
    verbose: bool,
    generator: Option<String>,
    jobs: Option<usize>,
    profile: Option<String>,
    package: Option<String>,
) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");
    let opts = BuildOptions {
        release,
        generator,
        jobs,
        target: None,
        profile,
        package: package.clone(),
        reconfigure: false,
        keep_cmake: false,
    };

    if has_workspace_section(&config_path) {
        let ws = load_workspace(&project_dir)?;
        let selected = select_workspace_members(&ws, package.as_deref())?;
        for member in selected {
            println!("=== Testing workspace package '{}' ===", member.name);
            test_single_project(&member.dir, &opts, verbose)?;
        }
        return Ok(());
    }

    test_single_project(&project_dir, &opts, verbose)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn cmd_watch(
    release: bool,
    test: bool,
    run: bool,
    generator: Option<String>,
    jobs: Option<usize>,
    profile: Option<String>,
    package: Option<String>,
    interval: u64,
    args: Vec<String>,
    verbose: bool,
) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");
    if !config_path.exists() {
        bail!(
            "catch.toml not found in {}. Run 'catch watch' from a Catch project or workspace.",
            project_dir.display()
        );
    }

    watch_project(&project_dir, interval, |_changed| {
        if test {
            cmd_test(
                release,
                verbose,
                generator.clone(),
                jobs,
                profile.clone(),
                package.clone(),
            )
        } else if run {
            cmd_run(
                release,
                verbose,
                generator.clone(),
                jobs,
                profile.clone(),
                package.clone(),
                args.clone(),
            )
        } else {
            cmd_build(
                &BuildOptions {
                    release,
                    generator: generator.clone(),
                    jobs,
                    target: None,
                    profile: profile.clone(),
                    package: package.clone(),
                    reconfigure: false,
                    keep_cmake: false,
                },
                verbose,
            )
        }
    })
}

pub fn cmd_clean(cache: bool, package: Option<String>) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");

    if has_workspace_section(&config_path) {
        let ws = load_workspace(&project_dir)?;
        let selected = select_workspace_members(&ws, package.as_deref())?;
        for member in selected {
            let build_dir = member.dir.join("build");
            if build_dir.exists() {
                println!("Removing {}", build_dir.display());
                std::fs::remove_dir_all(build_dir)?;
            }
        }
    } else {
        let build_dir = project_dir.join("build");
        if build_dir.exists() {
            println!("Removing {}", build_dir.display());
            std::fs::remove_dir_all(build_dir)?;
        } else {
            println!("build/ directory does not exist.");
        }
    }

    if cache {
        if let Some(cache_root) = global_cache_dir() {
            if cache_root.exists() {
                println!("Removing global dependency cache {}", cache_root.display());
                std::fs::remove_dir_all(cache_root)?;
            }
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn cmd_add(
    url: Option<String>,
    path: Option<String>,
    vcpkg: Option<String>,
    conan: Option<String>,
    tag: Option<String>,
    branch: Option<String>,
    rev: Option<String>,
    version: Option<String>,
    name: Option<String>,
    target: Option<String>,
) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let toml_path = project_dir.join("catch.toml");
    if !toml_path.exists() {
        bail!("catch.toml not found in {}.", project_dir.display());
    }

    let selector_count = [tag.is_some(), branch.is_some(), rev.is_some(), version.is_some()]
        .iter()
        .filter(|selected| **selected)
        .count();
    if selector_count > 1 {
        bail!("Use only one of --tag, --branch, --rev, or --version.");
    }

    let source_count = [url.is_some(), path.is_some(), vcpkg.is_some(), conan.is_some()]
        .iter()
        .filter(|s| **s)
        .count();
    if source_count != 1 {
        bail!("Specify exactly one of a git URL, --path, --vcpkg, or --conan.");
    }

    let (dep_name, source_part) = if let Some(url) = url {
        let dep_name = name.unwrap_or_else(|| infer_dep_name_from_url(&url));
        let mut source_part = format!("git = \"{}\"", url);
        if let Some(t) = tag {
            source_part.push_str(&format!(", tag = \"{}\"", t));
        } else if let Some(b) = branch {
            source_part.push_str(&format!(", branch = \"{}\"", b));
        } else if let Some(r) = rev {
            source_part.push_str(&format!(", rev = \"{}\"", r));
        } else if let Some(v) = version {
            semver::VersionReq::parse(&v)
                .map_err(|e| anyhow!("Invalid version requirement '{}': {}", v, e))?;
            source_part.push_str(&format!(", version = \"{}\"", v));
        }
        (dep_name, source_part)
    } else if let Some(path) = path {
        if selector_count > 0 {
            bail!("Path dependencies cannot use --tag, --branch, --rev, or --version.");
        }
        let dep_path = if Path::new(&path).is_absolute() {
            PathBuf::from(&path)
        } else {
            project_dir.join(&path)
        };
        if !dep_path.exists() {
            bail!("Path dependency does not exist: {}", dep_path.display());
        }
        if !dep_path.join("CMakeLists.txt").exists() && !dep_path.join("catch.toml").exists() {
            bail!(
                "Path dependency has no CMakeLists.txt or catch.toml: {}",
                dep_path.display()
            );
        }
        let dep_name = name.unwrap_or_else(|| infer_dep_name_from_path(&path));
        (dep_name, format!("path = \"{}\"", path))
    } else if let Some(vcpkg_pkg) = vcpkg {
        if selector_count > 0 {
            bail!("vcpkg dependencies cannot use --tag, --branch, --rev, or --version.");
        }
        let dep_name = name.unwrap_or_else(|| infer_dep_name_from_pkg_spec(&vcpkg_pkg));
        (dep_name, format!("vcpkg = \"{}\"", vcpkg_pkg))
    } else {
        let conan_pkg = conan.unwrap();
        if selector_count > 0 {
            bail!("Conan dependencies cannot use --tag, --branch, --rev, or --version.");
        }
        let dep_name = name.unwrap_or_else(|| infer_dep_name_from_pkg_spec(&conan_pkg));
        (dep_name, format!("conan = \"{}\"", conan_pkg))
    };

    let content = std::fs::read_to_string(&toml_path)?;
    let mut filtered_lines = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(&format!("{} =", dep_name))
            || trimmed.starts_with(&format!("\"{}\" =", dep_name))
        {
            continue;
        }
        filtered_lines.push(line);
    }

    let mut content = filtered_lines.join("\n");
    if !content.ends_with('\n') {
        content.push('\n');
    }

    let target_part = if let Some(t) = target {
        format!(", target = \"{}\"", t)
    } else {
        String::new()
    };

    let dep_line = format!("{} = {{ {}{} }}\n", dep_name, source_part, target_part);

    if content.contains("[dependencies]") {
        let lines: Vec<_> = content.lines().collect();
        let mut new_lines = Vec::new();
        let mut in_deps = false;
        let mut appended = false;

        for line in lines {
            let trimmed = line.trim();
            if trimmed == "[dependencies]" {
                in_deps = true;
                new_lines.push(line.to_string());
            } else if in_deps && trimmed.starts_with('[') {
                new_lines.push(dep_line.trim_end().to_string());
                appended = true;
                in_deps = false;
                new_lines.push(line.to_string());
            } else {
                new_lines.push(line.to_string());
            }
        }

        if in_deps && !appended {
            new_lines.push(dep_line.trim_end().to_string());
        }

        content = new_lines.join("\n") + "\n";
    } else {
        content.push_str(&format!("\n[dependencies]\n{}", dep_line));
    }

    std::fs::write(&toml_path, content)?;
    println!("Added dependency '{}' to catch.toml", dep_name);

    update_lock_for_project(&project_dir, Some(&dep_name))?;
    Ok(())
}

pub fn cmd_remove(dep_name: &str) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let toml_path = project_dir.join("catch.toml");
    if !toml_path.exists() {
        bail!("catch.toml not found in {}.", project_dir.display());
    }

    let content = std::fs::read_to_string(&toml_path)?;
    let mut new_lines = Vec::new();
    let mut removed = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(&format!("{} =", dep_name))
            || trimmed.starts_with(&format!("\"{}\" =", dep_name))
        {
            removed = true;
            continue;
        }
        new_lines.push(line);
    }

    if !removed {
        bail!("Dependency '{}' not found in catch.toml.", dep_name);
    }

    std::fs::write(&toml_path, new_lines.join("\n") + "\n")?;
    println!("Removed dependency '{}' from catch.toml", dep_name);

    let lock_path = project_dir.join("catch.lock");
    if lock_path.exists() {
        let mut lock_data = load_lock(&lock_path);
        if lock_data.dependencies.remove(dep_name).is_some() {
            save_lock(&lock_path, &lock_data)?;
        }
    }

    Ok(())
}

pub fn cmd_update(dep_name: Option<&str>) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");

    if has_workspace_section(&config_path) {
        let ws = load_workspace(&project_dir)?;
        for member in &ws.members {
            if !member.config.dependencies.is_empty() {
                if let Some(name) = dep_name {
                    if member.config.dependencies.contains_key(name) {
                        update_lock_for_project(&member.dir, Some(name))?;
                    }
                } else {
                    update_lock_for_project(&member.dir, None)?;
                }
            }
        }
        println!("Updated workspace catch.lock files");
        return Ok(());
    }

    // When `catch update` is run with no filter, force re-resolving all git deps.
    if let Some(name) = dep_name {
        update_lock_for_project(&project_dir, Some(name))?;
    } else {
        let cfg = parse_config(&config_path)?;
        let dep_names: Vec<String> = cfg.dependencies.keys().cloned().collect();
        if dep_names.is_empty() {
            update_lock_for_project(&project_dir, None)?;
        } else {
            for name in dep_names {
                update_lock_for_project(&project_dir, Some(&name))?;
            }
        }
    }
    println!("Updated catch.lock");
    Ok(())
}

fn audit_project_deps(project_dir: &Path, label_prefix: Option<&str>) -> Result<Vec<String>> {
    let cfg = parse_config(&project_dir.join("catch.toml"))?;
    let lock_path = project_dir.join("catch.lock");
    let lock_data = load_lock(&lock_path);

    if cfg.dependencies.is_empty() {
        if let Some(prefix) = label_prefix {
            println!("{}: No dependencies.", prefix);
        } else {
            println!("No dependencies.");
        }
        return Ok(Vec::new());
    }

    let mut problems: Vec<String> = Vec::new();
    if let Some(prefix) = label_prefix {
        println!("\n[{}]", prefix);
    }

    println!(
        "{:<20} {:<7} {:<40} {:<16} LOCKED",
        "NAME", "KIND", "SOURCE", "REQUESTED"
    );

    for (name, dep) in &cfg.dependencies {
        let locked = lock_data.dependencies.get(name);
        let kind = dep.kind_label();
        let requested = dep.requested_ref().unwrap_or(if dep.is_git() { "HEAD" } else { "-" });
        let locked_label = if dep.is_git() {
            locked
                .and_then(|entry| entry.commit.as_deref())
                .map(|commit| commit.chars().take(12).collect::<String>())
                .unwrap_or_else(|| "unlocked".to_string())
        } else {
            "-".to_string()
        };

        println!(
            "{:<20} {:<7} {:<40} {:<16} {}",
            name,
            kind,
            dep.source_label(),
            requested,
            locked_label
        );

        if let Some(path) = &dep.path {
            let dep_path = crate::lock::resolve_dep_path(project_dir, path);
            if !dep_path.exists() {
                problems.push(format!(
                    "'{}': path does not exist ({})",
                    name,
                    dep_path.display()
                ));
            } else if !dep_path.join("CMakeLists.txt").exists()
                && !dep_path.join("catch.toml").exists()
            {
                problems.push(format!(
                    "'{}': path has no CMakeLists.txt or catch.toml ({})",
                    name,
                    dep_path.display()
                ));
            }
            if locked.and_then(|entry| entry.path.as_deref()) != Some(path.as_str()) {
                problems.push(format!("'{}': lock entry is missing or stale", name));
            }
            continue;
        }

        if let Some(vcpkg_pkg) = &dep.vcpkg {
            if find_vcpkg_root().is_none() {
                problems.push(format!(
                    "'{}': vcpkg package '{}' declared but VCPKG_ROOT/vcpkg not found",
                    name, vcpkg_pkg
                ));
            }
            if locked.and_then(|entry| entry.vcpkg.as_deref()) != Some(vcpkg_pkg.as_str()) {
                problems.push(format!("'{}': lock entry is missing or stale", name));
            }
            continue;
        }

        if let Some(conan_pkg) = &dep.conan {
            if !is_tool_available("conan") {
                problems.push(format!(
                    "'{}': conan package '{}' declared but 'conan' is not in PATH",
                    name, conan_pkg
                ));
            }
            if locked.and_then(|entry| entry.conan.as_deref()) != Some(conan_pkg.as_str()) {
                problems.push(format!("'{}': lock entry is missing or stale", name));
            }
            continue;
        }

        let Some(entry) = locked else {
            problems.push(format!("'{}': not present in catch.lock", name));
            continue;
        };

        if entry.url.as_deref() != dep.git.as_deref() {
            problems.push(format!("'{}': lock URL does not match catch.toml", name));
        }

        if dep.version.is_some() {
            if entry.version.as_deref() != dep.version.as_deref() {
                problems.push(format!(
                    "'{}': lock was resolved for a different version requirement",
                    name
                ));
            }

            if let (Some(req_str), Some(tag)) = (dep.version.as_deref(), entry.ref_str.as_deref())
            {
                let tag_version = tag.strip_prefix('v').unwrap_or(tag);
                match (
                    semver::VersionReq::parse(req_str),
                    semver::Version::parse(tag_version),
                ) {
                    (Ok(req), Ok(version)) if !req.matches(&version) => problems.push(format!(
                        "'{}': locked tag '{}' does not satisfy '{}'",
                        name, tag, req_str
                    )),
                    (Err(_), _) | (_, Err(_)) => problems.push(format!(
                        "'{}': could not verify version requirement '{}' against tag '{}'",
                        name, req_str, tag
                    )),
                    _ => {}
                }
            }
        }

        if entry.commit.as_deref().map(str::is_empty).unwrap_or(true) {
            problems.push(format!("'{}': lock entry has no commit", name));
        }
    }

    Ok(problems)
}

pub fn cmd_deps(check: bool) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");
    if !config_path.exists() {
        bail!("catch.toml not found in {}", project_dir.display());
    }

    let mut all_problems = Vec::new();
    if has_workspace_section(&config_path) {
        let ws = load_workspace(&project_dir)?;
        for member in &ws.members {
            let probs = audit_project_deps(&member.dir, Some(&member.name))?;
            all_problems.extend(probs);
        }
    } else {
        all_problems.extend(audit_project_deps(&project_dir, None)?);
    }

    if all_problems.is_empty() {
        println!("\nAll dependencies are locked and up to date.");
        return Ok(());
    }

    eprintln!("\nDependency issues:");
    for problem in &all_problems {
        eprintln!("  - {}", problem);
    }

    if check {
        bail!(
            "{} dependency issue(s) found; run 'catch update' to refresh catch.lock",
            all_problems.len()
        );
    }

    Ok(())
}

fn eject_project(project_dir: &Path) -> Result<()> {
    let config_path = project_dir.join("catch.toml");
    if !config_path.exists() {
        bail!("catch.toml not found in {}", project_dir.display());
    }

    let cfg = parse_config(&config_path)?;
    let cmakelists_path = project_dir.join("CMakeLists.txt");
    if !cmakelists_path.exists() {
        let lock_data = load_lock(&project_dir.join("catch.lock"));
        let generated = generate_cmakelists(&cfg, project_dir, Some(&lock_data));
        std::fs::write(&cmakelists_path, generated)?;
    }

    let existing = std::fs::read_to_string(&cmakelists_path)?;
    let updated_lines: Vec<String> = existing
        .lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            if idx == 0 && line.trim() == "# Generated by catch. Do not edit." {
                Some("# Custom CMakeLists.txt (ejected from catch).".to_string())
            } else if line.trim().starts_with("# catch-cmake-format:") {
                None
            } else {
                Some(line.to_string())
            }
        })
        .collect();
    std::fs::write(&cmakelists_path, updated_lines.join("\n") + "\n")?;

    let toml_text = std::fs::read_to_string(&config_path)?;
    let new_toml = set_generate_cmakelists_false(&toml_text);
    std::fs::write(&config_path, new_toml)?;

    println!(
        "Ejected CMakeLists.txt for '{}' and set [build].generate_cmakelists = false.",
        cfg.package.name
    );
    Ok(())
}

fn set_generate_cmakelists_false(toml_text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut in_build = false;
    let mut replaced = false;
    let mut saw_build = false;

    for line in toml_text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_build && !replaced {
                lines.push("generate_cmakelists = false".to_string());
                replaced = true;
            }
            in_build = trimmed == "[build]";
            if in_build {
                saw_build = true;
            }
            lines.push(line.to_string());
        } else if in_build
            && trimmed
                .split('=')
                .next()
                .map(|k| k.trim() == "generate_cmakelists")
                .unwrap_or(false)
        {
            lines.push("generate_cmakelists = false".to_string());
            replaced = true;
        } else {
            lines.push(line.to_string());
        }
    }

    if in_build && !replaced {
        lines.push("generate_cmakelists = false".to_string());
    } else if !saw_build {
        lines.push(String::new());
        lines.push("[build]".to_string());
        lines.push("generate_cmakelists = false".to_string());
    }

    lines.join("\n") + "\n"
}

pub fn cmd_eject() -> Result<()> {
    let project_dir = std::env::current_dir()?;
    eject_project(&project_dir)
}

fn generate_ide_config(project_dir: &Path, editor: &str) -> Result<()> {
    let config_path = project_dir.join("catch.toml");
    let (pkg_name, std_ver) = if config_path.exists() && !has_workspace_section(&config_path) {
        let cfg = parse_config(&config_path)?;
        (cfg.package.name, cfg.build.std)
    } else {
        let name = project_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("app")
            .to_string();
        (name, "20".to_string())
    };

    match editor {
        "vscode" => {
            let vscode_dir = project_dir.join(".vscode");
            std::fs::create_dir_all(&vscode_dir)?;
            std::fs::write(
                vscode_dir.join("c_cpp_properties.json"),
                templates::VSCODE_CPP_PROPERTIES_TEMPLATE.replace("{std}", &std_ver),
            )?;
            std::fs::write(
                vscode_dir.join("tasks.json"),
                templates::VSCODE_TASKS_TEMPLATE,
            )?;
            std::fs::write(
                vscode_dir.join("launch.json"),
                templates::VSCODE_LAUNCH_TEMPLATE.replace("{name}", &pkg_name),
            )?;
            println!("Generated VS Code configuration in .vscode/ (uses compile_commands.json).");
        }
        "clion" => {
            println!("CLion integration guide:");
            println!("  1. Run 'catch build' once to generate CMakeLists.txt and compile_commands.json.");
            println!("  2. In CLion, open this folder via File -> Open -> select CMakeLists.txt (Open as Project)");
            println!("     or open compile_commands.json as a Compilation Database project.");
            println!("  3. Set CLion's CMake build directory to 'build' under Settings -> Build, Execution, Deployment -> CMake.");
        }
        _ => bail!("Unsupported IDE '{}'. Expected 'vscode' or 'clion'.", editor),
    }

    Ok(())
}

pub fn cmd_ide(editor: &str) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    generate_ide_config(&project_dir, editor)
}

pub fn find_cmakelists_in(base_dir: &Path, start_path: Option<&str>) -> Result<PathBuf> {
    if let Some(p) = start_path {
        let path = if Path::new(p).is_absolute() {
            PathBuf::from(p)
        } else {
            base_dir.join(p)
        };

        if path.is_file() {
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("cmakelists.txt"))
                .unwrap_or(false)
            {
                return Ok(path);
            }
        } else if path.is_dir() {
            let candidate = path.join("CMakeLists.txt");
            if candidate.exists() {
                return Ok(candidate);
            }
            if let Ok(entries) = path.read_dir() {
                for entry in entries.flatten() {
                    if entry
                        .file_name()
                        .to_string_lossy()
                        .eq_ignore_ascii_case("cmakelists.txt")
                    {
                        return Ok(entry.path());
                    }
                }
            }
        }
        bail!("No CMakeLists.txt found at '{}'.", p);
    }

    // Traverse upwards from base_dir
    let mut curr: Option<&Path> = Some(base_dir);
    while let Some(dir) = curr {
        let candidate = dir.join("CMakeLists.txt");
        if candidate.exists() {
            return Ok(candidate);
        }
        if let Ok(entries) = dir.read_dir() {
            for entry in entries.flatten() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("cmakelists.txt")
                {
                    return Ok(entry.path());
                }
            }
        }
        curr = dir.parent();
    }

    bail!(
        "No CMakeLists.txt found in '{}' or any parent directories.",
        base_dir.display()
    );
}

pub fn find_cmakelists(start_path: Option<&str>) -> Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    find_cmakelists_in(&cwd, start_path)
}

pub fn cmd_cmake(options: CmakeOptions, verbose: bool) -> Result<()> {
    if !is_tool_available("cmake") {
        bail!("'cmake' not found in PATH – install CMake 3.24+ and run 'catch doctor'.");
    }

    let cmakelists_path = find_cmakelists(options.path.as_deref())?;

    let source_dir = cmakelists_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();

    println!("Detected CMakeLists.txt at {}", cmakelists_path.display());

    let build_dir_path = if Path::new(&options.build_dir).is_absolute() {
        PathBuf::from(&options.build_dir)
    } else {
        source_dir.join(&options.build_dir)
    };

    let generator = select_generator(options.generator.as_deref(), &build_dir_path)?;

    let build_type = if options.release { "Release" } else { "Debug" };

    let mut configure_cmd = vec![
        "cmake".to_string(),
        "-S".to_string(),
        source_dir.to_string_lossy().to_string(),
        "-B".to_string(),
        build_dir_path.to_string_lossy().to_string(),
    ];

    if let Some(generator) = generator {
        configure_cmd.push("-G".to_string());
        configure_cmd.push(generator);
    }

    configure_cmd.push(format!("-DCMAKE_BUILD_TYPE={}", build_type));
    configure_cmd.push("-DCMAKE_EXPORT_COMPILE_COMMANDS=ON".to_string());

    let extra_args = if !options.args.is_empty() && options.args[0] == "--" {
        &options.args[1..]
    } else {
        &options.args[..]
    };
    for arg in extra_args {
        configure_cmd.push(arg.clone());
    }

    println!("Configuring CMake project (build type: {})...", build_type);
    run_command(&configure_cmd, Some(&source_dir), verbose, true, false)?;

    let mut build_cmd = vec![
        "cmake".to_string(),
        "--build".to_string(),
        build_dir_path.to_string_lossy().to_string(),
        "--config".to_string(),
        build_type.to_string(),
    ];

    if let Some(jobs) = options.jobs {
        build_cmd.push("--parallel".to_string());
        build_cmd.push(jobs.to_string());
    }

    if let Some(ref tgt) = options.target {
        build_cmd.push("--target".to_string());
        build_cmd.push(tgt.clone());
        println!("Building target '{}'...", tgt);
    } else {
        println!("Building project...");
    }

    run_command(&build_cmd, Some(&source_dir), verbose, true, false)?;

    if let Err(e) = sync_compile_commands(&source_dir, &build_dir_path) {
        if verbose {
            eprintln!("Warning: could not copy compile_commands.json: {}", e);
        }
    }

    println!("Build completed successfully.");
    Ok(())
}
