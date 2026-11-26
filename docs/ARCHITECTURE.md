# Catch Architecture Overview

`catch` is a Cargo-inspired CLI frontend for C++20/CUDA/LLVM/MLIR projects that compiles via standard CMake (`3.24+`) and Ninja/Make.

## Module Layout

| Module | Responsibility |
| :--- | :--- |
| [`src/main.rs`](../../src/main.rs) | CLI entrypoint and subcommand dispatch. |
| [`src/cli.rs`](../../src/cli.rs) | `clap` command definitions, scaffolding (`new`, `init`, `ide`, `eject`), incremental build stamp (`build/.catch-stamp`), `compile_commands.json` sync, and command execution. |
| [`src/config.rs`](../../src/config.rs) | Parsing and line-aware validation of `catch.toml` (`[package]`, `[build]`, `[dependencies]`, `[cuda]`, `[llvm]`, `[test]`, `[profile.*]`). |
| [`src/generator.rs`](../../src/generator.rs) | Versioned `CMakeLists.txt` generation (`# catch-cmake-format: 2`), source/test discovery, FetchContent & vcpkg/Conan target wiring, TableGen emission, and test framework discovery (`GoogleTest`, `Catch2`, `doctest`, `CTest`). |
| [`src/backend.rs`](../../src/backend.rs) | CMake generator selection (`auto`, `ninja`, `make`) and `CMakeCache.txt` generator compatibility checks. |
| [`src/lock.rs`](../../src/lock.rs) | Deterministic `catch.lock` serialization and git tag/commit resolution. |
| [`src/deps.rs`](../../src/deps.rs) | Shared git source cache (`~/.cache/catch/sources` / `CATCH_CACHE_DIR`), multi-constraint semver resolution, cross-package conflict detection, and `vcpkg` / `conan` toolchain integration. |
| [`src/cuda.rs`](../../src/cuda.rs) | Named CUDA architecture preset expansion (`turing`, `ampere`, `ada`, `hopper`, `blackwell`, `auto`) and `nvidia-smi` GPU detection. |
| [`src/workspace.rs`](../../src/workspace.rs) | `[workspace]` manifest loading, member glob expansion, topological dependency ordering, and workspace-wide conflict checks. |
| [`src/watch.rs`](../../src/watch.rs) | Lightweight stdlib mtime polling for `catch watch`. |
| [`src/docs.rs`](../../src/docs.rs) | Source/header symbol extraction, dependency inspection, and `docs/PROJECT.md` generation. |
| [`src/doctor.rs`](../../src/doctor.rs) | System toolchain diagnostics (`cmake`, `ninja`, `make`, `ccache`, `git`, `nvcc`, `conan`, `vcpkg`, `llvm-config`, and `[llvm]` paths). |
| [`src/templates.rs`](../../src/templates.rs) | Built-in project templates (`basic`, `lib`, CUDA `kernel`/`inference`, MLIR `dialect`/`pass`, `.vscode/`). |
| [`src/runner.rs`](../../src/runner.rs) | Subprocess execution wrapper with inherited or captured output. |

## Build Data Flow

```text
catch.toml + catch.lock
        │
        ▼  (parse_config + conflict check + update_lock_for_project)
src/generator.rs ──► CMakeLists.txt (versioned format v2)
        │
        ▼  (stamp check: build/.catch-stamp vs CMakeCache.txt)
cmake -S . -B build [-G Ninja] [-DCMAKE_TOOLCHAIN_FILE=...] [-DFETCHCONTENT_SOURCE_DIR_*=...]
        │
        ▼
cmake --build build ──► build/<target> + compile_commands.json (copied to project root)
```
