use anyhow::Result;
use std::path::Path;
use which::which;

use crate::backend::{detect_make_generator, GeneratorPreference};
use crate::config::parse_config;

struct ToolInfo {
    name: &'static str,
    desc: &'static str,
    required: bool,
}

const TOOLS: &[ToolInfo] = &[
    ToolInfo {
        name: "cmake",
        desc: "Required for project build file generation and build orchestration.",
        required: true,
    },
    ToolInfo {
        name: "ninja",
        desc: "Optional fast build tool. Preferred CMake generator when available.",
        required: false,
    },
    ToolInfo {
        name: "make",
        desc: "Optional build tool. Used for CMake's Unix Makefiles backend when Ninja is unavailable.",
        required: false,
    },
    ToolInfo {
        name: "ccache",
        desc: "Optional compiler cache for fast incremental compilation.",
        required: false,
    },
    ToolInfo {
        name: "git",
        desc: "Required for managing and fetching git dependencies.",
        required: true,
    },
    ToolInfo {
        name: "nvcc",
        desc: "CUDA compiler driver. Required if building CUDA code.",
        required: false,
    },
];

pub fn cmd_doctor() -> Result<()> {
    println!("Running catch doctor diagnostic check...\n");
    let mut all_ok = true;

    for tool in TOOLS {
        let found = which(tool.name).is_ok();
        let status_str = if found {
            "FOUND"
        } else if tool.required {
            "MISSING (Required)"
        } else {
            "MISSING (Optional)"
        };

        let icon = if found {
            "[✓]"
        } else if tool.required {
            "[×]"
        } else {
            "[!]"
        };

        println!("{:<3} {:<8}: {}", icon, tool.name, status_str);
        println!("    Reason: {}", tool.desc);

        if !found && tool.required {
            all_ok = false;
        }
        println!();
    }

    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");

    if config_path.exists() {
        if let Ok(cfg) = parse_config(&config_path) {
            let preference = cfg.build.generator.as_deref().unwrap_or("auto");
            println!("Build backend preference: {}", preference);
            if let Some(jobs) = cfg.build.jobs {
                println!("Parallel jobs: {}", jobs);
            }

            if let Ok(preference) = GeneratorPreference::parse(preference) {
                match preference {
                    GeneratorPreference::Ninja if which("ninja").is_err() => {
                        println!("[×] Generator : Ninja requested, but 'ninja' is not in PATH.");
                        all_ok = false;
                    }
                    GeneratorPreference::Make if detect_make_generator().is_none() => {
                        println!("[×] Generator : Make requested, but no Make program is in PATH.");
                        all_ok = false;
                    }
                    GeneratorPreference::Auto
                        if which("ninja").is_err() && detect_make_generator().is_none() =>
                    {
                        println!(
                            "[!] Generator : Neither Ninja nor Make was found; CMake will use its platform default."
                        );
                        if !cfg!(windows) {
                            all_ok = false;
                        }
                    }
                    _ => {}
                }
            }
            println!();

            if let Some(ref llvm) = cfg.llvm {
                println!("Checking [llvm] configuration from catch.toml...");
                if let Some(ref dir_str) = llvm.dir {
                    let p = Path::new(dir_str);
                    if p.exists() && p.is_dir() {
                        println!("[✓] LLVM_DIR  : FOUND ({})", p.display());
                    } else {
                        println!("[×] LLVM_DIR  : NOT FOUND at {}", p.display());
                        println!(
                            "    Reason: Needed for CMake find_package(LLVM REQUIRED CONFIG)."
                        );
                        all_ok = false;
                    }
                }
                if llvm.mlir {
                    if let Some(ref mlir_dir_str) = llvm.mlir_dir {
                        let p = Path::new(mlir_dir_str);
                        if p.exists() && p.is_dir() {
                            println!("[✓] MLIR_DIR  : FOUND ({})", p.display());
                        } else {
                            println!("[×] MLIR_DIR  : NOT FOUND at {}", p.display());
                            println!(
                                "    Reason: Needed for CMake find_package(MLIR REQUIRED CONFIG)."
                            );
                            all_ok = false;
                        }
                    }
                }
                println!();
            }
        }
    }

    if all_ok {
        println!("All required toolchain components are ready.");
    } else {
        println!("Some required toolchain components are missing. Please install them to ensure catch works properly.");
    }

    Ok(())
}
