use anyhow::Result;
use std::path::Path;
use which::which;

use crate::backend::{detect_make_generator, GeneratorPreference};
use crate::config::parse_config;
use crate::cuda::detect_local_cuda_architectures;
use crate::deps::find_vcpkg_root;
use crate::workspace::{has_workspace_section, load_workspace};

struct ToolInfo {
    name: &'static str,
    desc: &'static str,
    hint: &'static str,
    required: bool,
}

const TOOLS: &[ToolInfo] = &[
    ToolInfo {
        name: "cmake",
        desc: "Required for project build file generation and build orchestration (CMake 3.24+).",
        hint: "Install CMake 3.24+ (https://cmake.org/download/) and ensure it is in PATH.",
        required: true,
    },
    ToolInfo {
        name: "ninja",
        desc: "Optional fast build tool (Ninja 1.10+ recommended). Preferred CMake generator when available.",
        hint: "Install Ninja via your OS package manager (e.g. 'apt install ninja-build', 'brew install ninja', or 'choco install ninja').",
        required: false,
    },
    ToolInfo {
        name: "make",
        desc: "Optional build tool. Used for CMake's Unix Makefiles backend when Ninja is unavailable.",
        hint: "Install GNU Make if you plan to use '--generator make'.",
        required: false,
    },
    ToolInfo {
        name: "ccache",
        desc: "Optional compiler cache for fast incremental compilation.",
        hint: "Install ccache for faster C/C++/CUDA rebuilds.",
        required: false,
    },
    ToolInfo {
        name: "git",
        desc: "Required for managing and fetching git dependencies.",
        hint: "Install Git 2.20+ and ensure it is in PATH.",
        required: true,
    },
    ToolInfo {
        name: "nvcc",
        desc: "CUDA compiler driver. Required if building CUDA code.",
        hint: "Install the NVIDIA CUDA Toolkit and add nvcc to PATH.",
        required: false,
    },
    ToolInfo {
        name: "conan",
        desc: "Optional C++ binary package manager for conan dependencies.",
        hint: "Install Conan 2.x ('pip install conan') if using conan dependencies.",
        required: false,
    },
    ToolInfo {
        name: "llvm-config",
        desc: "Optional LLVM toolchain helper used to auto-detect LLVM/MLIR CMake paths.",
        hint: "Install LLVM/MLIR dev packages or set [llvm].dir and [llvm].mlir_dir manually.",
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

        println!("{:<3} {:<11}: {}", icon, tool.name, status_str);
        println!("    Reason: {}", tool.desc);
        if !found {
            println!("    Hint  : {}", tool.hint);
        }

        if !found && tool.required {
            all_ok = false;
        }
        println!();
    }

    if let Some(vcpkg_root) = find_vcpkg_root() {
        println!("[✓] {:<11}: FOUND ({})", "vcpkg", vcpkg_root.display());
    } else {
        println!("[!] {:<11}: MISSING (Optional)", "vcpkg");
        println!("    Hint  : Set VCPKG_ROOT or add vcpkg to PATH to use vcpkg dependencies.");
    }
    println!();

    let detected_gpus = detect_local_cuda_architectures();
    if !detected_gpus.is_empty() {
        println!(
            "[✓] {:<11}: Compute capability {}",
            "cuda-gpu",
            detected_gpus.join(", ")
        );
        println!();
    }

    let project_dir = std::env::current_dir()?;
    let config_path = project_dir.join("catch.toml");

    if config_path.exists() {
        if has_workspace_section(&config_path) {
            match load_workspace(&project_dir) {
                Ok(ws) => {
                    println!(
                        "Workspace detected: {} member(s) ({})",
                        ws.members.len(),
                        ws.members
                            .iter()
                            .map(|m| m.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
                Err(e) => {
                    println!("[×] Workspace : INVALID ({})", e);
                    all_ok = false;
                }
            }
            println!();
        } else if let Ok(cfg) = parse_config(&config_path) {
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

            if cfg.build.languages.iter().any(|l| l == "CUDA") && which("nvcc").is_err() {
                println!(
                    "[×] CUDA      : [build].languages includes CUDA, but 'nvcc' is not in PATH."
                );
                all_ok = false;
                println!();
            }

            if cfg.dependencies.values().any(|d| d.is_vcpkg()) && find_vcpkg_root().is_none() {
                println!(
                    "[×] vcpkg     : vcpkg dependencies declared, but VCPKG_ROOT / vcpkg was not found."
                );
                all_ok = false;
                println!();
            }

            if cfg.dependencies.values().any(|d| d.is_conan()) && which("conan").is_err() {
                println!(
                    "[×] conan     : conan dependencies declared, but 'conan' is not in PATH."
                );
                all_ok = false;
                println!();
            }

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
