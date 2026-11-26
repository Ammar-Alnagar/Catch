use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use which::which;

use crate::backend::{
    detect_make_generator, read_cached_generator, resolve_generator, GeneratorPreference,
};
use crate::config::{parse_config, CatchConfig};
use crate::generator::generate_cmakelists;
use crate::lock::{load_lock, save_lock, update_lock_for_project};
use crate::runner::run_command;
use crate::templates;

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

        #[arg(long, help = "Enable CUDA support")]
        cuda: bool,

        #[arg(long, help = "Enable MLIR/LLVM support")]
        mlir: bool,

        #[arg(short, long, help = "Force overwrite without prompt")]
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
    },

    #[command(about = "Remove the build directory")]
    Clean,

    #[command(about = "Add a git or local path dependency")]
    Add {
        #[arg(help = "Git repository URL (omit when using --path)")]
        url: Option<String>,

        #[arg(long, value_name = "DIR", help = "Local path dependency")]
        path: Option<String>,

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

pub fn cmd_new(name: &str, cuda: bool, mlir: bool, force: bool) -> Result<()> {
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

    std::fs::create_dir_all(&project_dir)?;
    let src_dir = project_dir.join("src");
    std::fs::create_dir_all(&src_dir)?;

    let mut langs = vec!["CXX"];
    if cuda {
        langs.push("CUDA");
    }

    let cuda_sec = if cuda {
        "\n[cuda]\narch = [\"native\"]\nstd = \"17\"\nflags = []\n"
    } else {
        ""
    };

    let llvm_sec = if mlir {
        "\n[llvm]\ndir = \"/path/to/llvm-build/lib/cmake/llvm\"\nmlir_dir = \"/path/to/llvm-build/lib/cmake/mlir\"\nmlir = true\ncomponents = [\"Support\", \"Core\"]\nmlir_libs = [\"MLIRIR\", \"MLIRParser\", \"MLIRSupport\"]\n"
    } else {
        ""
    };

    let langs_formatted = format!("{:?}", langs).replace('\'', "\"");
    let catch_toml = templates::CATCH_TOML_TEMPLATE
        .replace("{name}", name)
        .replace("{languages}", &langs_formatted)
        .replace("{cuda_section}", cuda_sec)
        .replace("{llvm_section}", llvm_sec);

    std::fs::write(project_dir.join("catch.toml"), catch_toml)?;
    std::fs::write(
        project_dir.join(".gitignore"),
        templates::GITIGNORE_TEMPLATE,
    )?;

    if mlir {
        std::fs::write(src_dir.join("main.cpp"), templates::MLIR_MAIN_CPP_TEMPLATE)?;
    } else if cuda {
        std::fs::write(src_dir.join("main.cu"), templates::MAIN_CU_TEMPLATE)?;
    } else {
        std::fs::write(src_dir.join("main.cpp"), templates::MAIN_CPP_TEMPLATE)?;
    }

    println!("Created catch project '{}'.", name);
    Ok(())
}

pub fn ensure_cmakelists(project_dir: &Path, verbose: bool) -> Result<CatchConfig> {
    let config_path = project_dir.join("catch.toml");
    if !config_path.exists() {
        eprintln!("Error: catch.toml not found in {}", project_dir.display());
        std::process::exit(1);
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
            eprintln!("Error: Existing CMakeLists.txt was not generated by catch. Refusing to overwrite user file.");
            std::process::exit(1);
        }
    }

    std::fs::write(&cmakelists_path, cmake_content)?;
    if verbose {
        println!("Generated CMakeLists.txt successfully.");
    }

    Ok(cfg)
}

pub fn cmd_build(options: &BuildOptions, verbose: bool) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let cfg = ensure_cmakelists(&project_dir, verbose)?;

    if !is_tool_available("cmake") {
        eprintln!("Error: 'cmake' executable not found in PATH.");
        std::process::exit(1);
    }

    if cfg.build.languages.contains(&"CUDA".to_string()) && !is_tool_available("nvcc") {
        eprintln!(
            "Warning: CUDA is enabled but 'nvcc' was not found in PATH. Run 'catch doctor' if configuration fails."
        );
    }

    if let Some(ref llvm) = cfg.llvm {
        if let Some(ref dir) = llvm.dir {
            if !Path::new(dir).is_dir() {
                eprintln!(
                    "Error: LLVM_DIR does not exist: {}. Run 'catch doctor' for details.",
                    dir
                );
                std::process::exit(1);
            }
        }
        if llvm.mlir {
            if let Some(ref mlir_dir) = llvm.mlir_dir {
                if !Path::new(mlir_dir).is_dir() {
                    eprintln!(
                        "Error: MLIR_DIR does not exist: {}. Run 'catch doctor' for details.",
                        mlir_dir
                    );
                    std::process::exit(1);
                }
            }
        }
    }

    let build_dir = project_dir.join("build");
    let generator_preference = options
        .generator
        .as_deref()
        .or(cfg.build.generator.as_deref());
    let generator = match select_generator(generator_preference, &build_dir) {
        Ok(generator) => generator,
        Err(e) => {
            eprintln!("Error: {:#}", e);
            std::process::exit(1);
        }
    };

    let build_type = if options.release { "Release" } else { "Debug" };
    let mut configure_cmd = vec![
        "cmake".to_string(),
        "-S".to_string(),
        ".".to_string(),
        "-B".to_string(),
        "build".to_string(),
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

    for arg in &cfg.build.cmake_args {
        configure_cmd.push(arg.clone());
    }

    if run_command(&configure_cmd, Some(&project_dir), verbose, true, false).is_err() {
        if cfg.llvm.is_some() {
            eprintln!("Set [llvm].dir and mlir_dir to the cmake folders inside your LLVM build, not a system LLVM package without MLIR.");
        }
        std::process::exit(1);
    }

    let mut build_cmd = vec![
        "cmake".to_string(),
        "--build".to_string(),
        "build".to_string(),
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

    if run_command(&build_cmd, Some(&project_dir), verbose, true, false).is_err() {
        std::process::exit(1);
    }

    if let Err(e) = sync_compile_commands(&project_dir, &build_dir) {
        if verbose {
            eprintln!("Warning: could not copy compile_commands.json: {}", e);
        }
    }

    Ok(())
}

pub fn cmd_run(
    release: bool,
    verbose: bool,
    generator: Option<String>,
    jobs: Option<usize>,
    run_args: Vec<String>,
) -> Result<()> {
    cmd_build(
        &BuildOptions {
            release,
            generator,
            jobs,
            target: None,
        },
        verbose,
    )?;

    let project_dir = std::env::current_dir()?;
    let cfg = parse_config(&project_dir.join("catch.toml"))?;

    if cfg.package.r#type != "bin" {
        eprintln!("Error: 'catch run' can only be executed on binary packages (type = 'bin').");
        std::process::exit(1);
    }

    let exe_name = if cfg!(windows) {
        format!("{}.exe", cfg.package.name)
    } else {
        cfg.package.name.clone()
    };

    let mut exe_path = project_dir.join("build").join(&exe_name);
    if cfg!(windows) && !exe_path.exists() {
        let sub = if release { "Release" } else { "Debug" };
        exe_path = project_dir.join("build").join(sub).join(&exe_name);
    }

    if !exe_path.exists() {
        eprintln!("Error: Executable not found at {}", exe_path.display());
        std::process::exit(1);
    }

    let mut exec_args = vec![exe_path.to_string_lossy().to_string()];
    let filtered_args: Vec<_> = if !run_args.is_empty() && run_args[0] == "--" {
        run_args[1..].to_vec()
    } else {
        run_args
    };
    exec_args.extend(filtered_args);

    if run_command(&exec_args, Some(&project_dir), verbose, true, false).is_err() {
        std::process::exit(1);
    }

    Ok(())
}

pub fn cmd_test(
    release: bool,
    verbose: bool,
    generator: Option<String>,
    jobs: Option<usize>,
) -> Result<()> {
    cmd_build(
        &BuildOptions {
            release,
            generator,
            jobs,
            target: None,
        },
        verbose,
    )?;

    let project_dir = std::env::current_dir()?;
    if !is_tool_available("ctest") {
        eprintln!("Error: 'ctest' executable not found in PATH.");
        std::process::exit(1);
    }

    let ctest_cmd = vec!["ctest", "--test-dir", "build", "--output-on-failure"];
    if run_command(&ctest_cmd, Some(&project_dir), verbose, true, false).is_err() {
        std::process::exit(1);
    }

    Ok(())
}

pub fn cmd_clean() -> Result<()> {
    let build_dir = std::env::current_dir()?.join("build");
    if build_dir.exists() {
        println!("Removing {}", build_dir.display());
        std::fs::remove_dir_all(build_dir)?;
    } else {
        println!("build/ directory does not exist.");
    }
    Ok(())
}

pub fn cmd_add(
    url: Option<String>,
    path: Option<String>,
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
        eprintln!("Error: catch.toml not found.");
        std::process::exit(1);
    }

    let selector_count = [tag.is_some(), branch.is_some(), rev.is_some(), version.is_some()]
        .iter()
        .filter(|selected| **selected)
        .count();
    if selector_count > 1 {
        bail!("Use only one of --tag, --branch, --rev, or --version.");
    }

    let (dep_name, source_part) = match (url, path) {
        (Some(_), Some(_)) => {
            bail!("Specify either a git URL or --path, not both.");
        }
        (None, None) => {
            bail!("Specify a git URL or --path.");
        }
        (Some(url), None) => {
            let dep_name = name.unwrap_or_else(|| infer_dep_name_from_url(&url));
            let mut source_part = format!("git = \"{}\"", url);
            if let Some(t) = tag {
                source_part.push_str(&format!(", tag = \"{}\"", t));
            } else if let Some(b) = branch {
                source_part.push_str(&format!(", branch = \"{}\"", b));
            } else if let Some(r) = rev {
                source_part.push_str(&format!(", rev = \"{}\"", r));
            } else if let Some(v) = version {
                semver::VersionReq::parse(&v).map_err(|e| {
                    anyhow::anyhow!("Invalid version requirement '{}': {}", v, e)
                })?;
                source_part.push_str(&format!(", version = \"{}\"", v));
            }
            (dep_name, source_part)
        }
        (None, Some(path)) => {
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
            if !dep_path.join("CMakeLists.txt").exists() {
                bail!(
                    "Path dependency has no CMakeLists.txt: {}",
                    dep_path.display()
                );
            }
            let dep_name = name.unwrap_or_else(|| infer_dep_name_from_path(&path));
            (dep_name, format!("path = \"{}\"", path))
        }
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

    let dep_line = format!(
        "{} = {{ {}{} }}\n",
        dep_name, source_part, target_part
    );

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
        eprintln!("Error: catch.toml not found.");
        std::process::exit(1);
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
        eprintln!("Dependency '{}' not found in catch.toml.", dep_name);
        std::process::exit(1);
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
    update_lock_for_project(&project_dir, dep_name)?;
    println!("Updated catch.lock");
    Ok(())
}

pub fn cmd_deps(check: bool) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");
    if !config_path.exists() {
        bail!("catch.toml not found in {}", project_dir.display());
    }

    let cfg = parse_config(&config_path)?;
    let lock_path = project_dir.join("catch.lock");
    let lock_data = load_lock(&lock_path);

    if cfg.dependencies.is_empty() {
        println!("No dependencies.");
        return Ok(());
    }

    let mut problems: Vec<String> = Vec::new();

    println!(
        "{:<20} {:<6} {:<40} {:<16} {}",
        "NAME", "KIND", "SOURCE", "REQUESTED", "LOCKED"
    );

    for (name, dep) in &cfg.dependencies {
        let locked = lock_data.dependencies.get(name);
        let kind = if dep.is_path() { "path" } else { "git" };
        let requested = dep.requested_ref().unwrap_or("HEAD");
        let locked_label = if dep.is_path() {
            "-".to_string()
        } else {
            locked
                .and_then(|entry| entry.commit.as_deref())
                .map(|commit| commit.chars().take(12).collect::<String>())
                .unwrap_or_else(|| "unlocked".to_string())
        };

        println!(
            "{:<20} {:<6} {:<40} {:<16} {}",
            name,
            kind,
            dep.source_label(),
            requested,
            locked_label
        );

        if let Some(path) = &dep.path {
            let dep_path = crate::lock::resolve_dep_path(&project_dir, path);
            if !dep_path.exists() {
                problems.push(format!(
                    "'{}': path does not exist ({})",
                    name,
                    dep_path.display()
                ));
            } else if !dep_path.join("CMakeLists.txt").exists() {
                problems.push(format!(
                    "'{}': path has no CMakeLists.txt ({})",
                    name,
                    dep_path.display()
                ));
            }
            if locked.and_then(|entry| entry.path.as_deref()) != Some(path.as_str()) {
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

            if let (Some(req_str), Some(tag)) = (dep.version.as_deref(), entry.ref_str.as_deref()) {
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

    if problems.is_empty() {
        println!("\nAll dependencies are locked and up to date.");
        return Ok(());
    }

    eprintln!("\nDependency issues:");
    for problem in &problems {
        eprintln!("  - {}", problem);
    }

    if check {
        bail!(
            "{} dependency issue(s) found; run 'catch update' to refresh catch.lock",
            problems.len()
        );
    }

    Ok(())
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
        eprintln!("Error: 'cmake' executable not found in PATH.");
        std::process::exit(1);
    }

    let cmakelists_path = match find_cmakelists(options.path.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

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

    let generator = match select_generator(options.generator.as_deref(), &build_dir_path) {
        Ok(generator) => generator,
        Err(e) => {
            eprintln!("Error: {:#}", e);
            std::process::exit(1);
        }
    };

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
    if run_command(&configure_cmd, Some(&source_dir), verbose, true, false).is_err() {
        std::process::exit(1);
    }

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

    if run_command(&build_cmd, Some(&source_dir), verbose, true, false).is_err() {
        std::process::exit(1);
    }

    if let Err(e) = sync_compile_commands(&source_dir, &build_dir_path) {
        if verbose {
            eprintln!("Warning: could not copy compile_commands.json: {}", e);
        }
    }

    println!("Build completed successfully.");
    Ok(())
}
