# Contributing to Catch

Thank you for your interest in contributing to **Catch** (`catch-cpp`)!

## Prerequisites

- **Rust**: 1.88+ (`rustup` with `clippy` and `rustfmt`)
- **CMake**: 3.24+
- **Ninja**: 1.10+ (recommended) or Make
- **Git**: 2.20+
- **Python 3.10+ & `pytest`**: for CLI integration tests
- Optional: NVIDIA CUDA Toolkit (`nvcc`) and LLVM/MLIR for GPU/compiler tests

## Development Setup

```sh
git clone https://github.com/Ammar-Alnagar/Catch.git
cd Catch
cargo build
```

## Running Checks & Tests

Run formatting, linting, Rust unit/integration tests, and CLI integration tests:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
pytest -v tests/test_cli_integration.py
```

Run `catch doctor` using the freshly built binary to verify your local toolchain:

```sh
cargo run -- doctor
```

## Project Hygiene Guidelines

- **Minimal dependencies**: Keep `Cargo.toml` lean (`clap`, `serde`, `toml`, `anyhow`, `walkdir`, `which`, `semver`). Prefer Rust `std` over adding new crates when practical.
- **Actionable errors**: When a tool (`cmake`, `nvcc`, `vcpkg`, `conan`, `git`) or path (`LLVM_DIR`, `MLIR_DIR`) is missing, report what is missing and point the user to `catch doctor`.
- **Keep docs in sync**: If you add or change a CLI flag or `catch.toml` key, update `README.md`, `src/docs.rs`, and `docs/ARCHITECTURE.md` as needed.
- **Add tests**: Include unit/generator tests in `tests/` and end-to-end checks in `tests/test_cli_integration.py`.

## Pull Request Checklist

1. `cargo fmt --all -- --check` passes.
2. `cargo clippy --all-targets --all-features -- -D warnings` passes with zero warnings.
3. `cargo test` and `pytest -v tests/test_cli_integration.py` pass.
4. Any new user-facing feature is documented in `README.md`.
