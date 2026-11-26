# Catch: Cargo-like C++ Build Tool

`catch` is a simple, modern, Cargo-like command-line tool for C++ projects written in Rust that wraps CMake with Ninja or Make backends. It enables C++ developers to declare project settings, build options, external dependencies, CUDA options, and LLVM/MLIR integration exclusively through a single `catch.toml` file.

With `catch`, you no longer need to write complex `CMakeLists.txt` boilerplate by hand. `catch` automatically generates clean, standard `CMakeLists.txt` files and manages build, run, test, dependency locking, documentation generation, and environment diagnostics workflows.

---

## Table of Contents

- [Features](#features)
- [Installation](#installation)
- [Quick Start](#quick-start)
- [Command Reference](#command-reference)
- [Configuration Reference (`catch.toml`)](#configuration-reference-catchtoml)
- [Detailed Usage Examples](#detailed-usage-examples)
- [Comparison: Catch vs Alternatives](#comparison-catch-vs-alternatives)
- [Contributing](#contributing)
- [License](#license)

---

## Features

- **Cargo-like Workflow** – Simple CLI for creating, building, running, testing, and cleaning C++ projects.
- **Declarative Configuration** – All settings in `catch.toml`; never touch `CMakeLists.txt` by hand.
- **Existing CMake Support** – Build existing CMake projects with `catch cmake` without a `catch.toml`.
- **Ninja / Make Backends** – Prefers Ninja when available; falls back to Make. Existing `build/` directories keep their configured generator.
- **Dependency Management** – Git deps with precise refs, local path deps, vcpkg and Conan binary packages, deterministic locking (`catch.lock`), global source cache (`~/.cache/catch`).
- **Test Framework Auto-Discovery** – CTest (default), GoogleTest, Catch2, and doctest — discovered from dep names, include headers, or an explicit `[test]` section.
- **CUDA & LLVM/MLIR** – Named GPU arch presets (`ampere`, `hopper`, …), separable compilation, TableGen pipelines, automatic MLIR library wiring.
- **Workspace Support** – Multi-package workspaces (like Cargo workspaces) with glob expansion, exclude lists, and topological build ordering.
- **Watch Mode** – `catch watch` rebuilds on source/config changes (stdlib polling, no extra deps).
- **IDE Integration** – `catch ide vscode` / `catch ide clion` generate ready-to-use workspace files and `compile_commands.json`.
- **Cross-Compilation Profiles** – Named `[profile.*]` sections with toolchain, sysroot, and compiler overrides.
- **CMakeLists.txt Eject** – `catch eject` stops catch from regenerating `CMakeLists.txt` for full CMake control.
- **Doctor Diagnostic** – `catch doctor` checks cmake, ninja, git, nvcc, vcpkg, conan, llvm-config, mlir-opt with actionable hints.
- **Doc Generation** – `catch docs` extracts layout, settings, targets, and dependencies into `docs/PROJECT.md`.

---

## Installation

### Requirements

| Tool | Minimum Version | Notes |
|------|----------------|-------|
| **Rust** / Cargo | **1.88** | Required to build catch |
| **CMake** | **3.24** | Required at runtime |
| **Ninja** | **1.10** (recommended) | Falls back to Make |
| **Git** | any recent | Required for git dependencies |
| **nvcc** | ≥ 11.0 | Only for CUDA projects |
| **llvm-config** | ≥ 16 | Only for LLVM/MLIR projects |

### Install from crates.io

```sh
cargo install catch-cpp
```

> The crate is published as `catch-cpp` (the name `catch` was taken); the binary installed on your PATH is still named `catch`.

### Install from Source

```sh
git clone https://github.com/Ammar-Alnagar/Catch.git
cd Catch
cargo install --path .
```

### Pre-built Binaries

Pre-built binaries for Linux (x86-64, arm64), macOS (x86-64, arm64), and Windows (x86-64) are available on the [GitHub Releases page](https://github.com/Ammar-Alnagar/Catch/releases). Download, extract, and place `catch` on your PATH.

---

## Quick Start

```sh
# 1. Create a new project
catch new my_app
cd my_app

# 2. Add an external dependency
catch add https://github.com/fmtlib/fmt.git --tag 10.1.1 --target fmt::fmt

# 3. Build and run
catch build
catch run

# 4. Run tests
catch test

# 5. Generate documentation
catch docs
```

---

## Command Reference

### `catch new <name> [options]`

Creates a new C++ project directory.

| Option | Description |
|--------|-------------|
| `--cuda` | Add CUDA support (`[cuda]` section, `src/main.cu`) |
| `--mlir` | Add LLVM/MLIR support (`[llvm]` section, MLIR context template) |
| `--lib` | Create a library project (`type = "lib"`) instead of a binary |
| `--template <name>` | Scaffold a template: `basic` (default), `kernel` (CUDA kernel), `inference` (bias+ReLU), `dialect` (MLIR dialect), `pass` (MLIR pass) |
| `--ide <name>` | Generate IDE files: `vscode` or `clion` |
| `-f, --force` | Overwrite existing files |

```sh
catch new my_kernel --cuda --template kernel
catch new my_dialect --mlir --template dialect
catch new mylib --lib --ide vscode
```

### `catch init [path] [options]`

Initialises a catch project **in an existing directory** (non-destructive). Accepts the same `--cuda`, `--mlir`, `--lib`, `--template`, and `--ide` flags as `catch new`.

```sh
cd existing_project
catch init            # initialise in current dir
catch init ./subdir   # initialise in a subdirectory
```

### `catch build [options]`

Generates `CMakeLists.txt` and compiles the project.

| Option | Description |
|--------|-------------|
| `--release` | Build with `CMAKE_BUILD_TYPE=Release` |
| `--profile <name>` | Use a named cross-compilation profile from `[profile.<name>]` |
| `-p, --package <name>` | Build only the named workspace member |
| `--generator auto\|ninja\|make` | Override the CMake generator |
| `-j <N>` | Parallel build jobs |
| `--target <name>` | CMake target to build |
| `--reconfigure` | Force CMake reconfigure (delete `build/CMakeCache.txt`) |
| `--keep-cmake` | Do not regenerate `CMakeLists.txt` even if `catch.toml` is newer |
| `--verbose` | Show full build output |

```sh
catch build --release
catch build --profile arm --release
catch build -p mylib
```

### `catch run [options] [-- <args>]`

Builds then runs the project binary. Passes `--release`, `--profile`, `-p/--package`, and `-j` through to build; any arguments after `--` are forwarded to the executable.

```sh
catch run -- --input data.bin
catch run --release -p app
```

### `catch test [options]`

Builds and runs the CTest suite.

```sh
catch test
catch test --release -p mylib
```

### `catch watch [options]`

Watches source files and `catch.toml` for changes, then rebuilds automatically.

| Option | Description |
|--------|-------------|
| `--test` | Run `catch test` after each successful build |
| `--run` | Run the binary after each successful build |
| `--interval <ms>` | Polling interval in milliseconds (default: 500) |
| `--release` | Build in release mode while watching |

```sh
catch watch
catch watch --test --interval 1000
```

### `catch clean [options]`

Removes the `build/` directory. With `--cache`, also deletes the global source cache (`~/.cache/catch`).

```sh
catch clean
catch clean --cache
```

### `catch add <url-or-spec> [options]`

Adds an external dependency and updates `catch.toml` and `catch.lock`.

| Option | Description |
|--------|-------------|
| `--tag <tag>` | Pin to a git tag |
| `--branch <branch>` | Track a git branch |
| `--rev <sha>` | Pin to a specific commit |
| `--target <cmake-target>` | CMake link target (e.g. `fmt::fmt`) |
| `--vcpkg <pkg-name>` | Add a vcpkg binary package instead of a git dep |
| `--conan <pkg/version>` | Add a Conan binary package |

```sh
catch add https://github.com/fmtlib/fmt.git --tag 10.1.1 --target fmt::fmt
catch add --vcpkg boost-filesystem
catch add --conan fmt/10.2.1
```

### `catch remove <name>`

Removes a dependency from `catch.toml` and `catch.lock`.

### `catch update [name]`

Re-resolves dependency refs (re-runs git fetch, updates `catch.lock`). Omit `name` to update all.

### `catch deps`

Lists all project dependencies with their kind (git/path/vcpkg/conan), source, and locked ref.

```
NAME       KIND    SOURCE                                     REF
fmt        git     https://github.com/fmtlib/fmt.git         10.1.1 (locked: a3370fc)
mylib      path    ../mylib                                   -
boost      vcpkg   boost-filesystem                          -
```

### `catch eject`

Sets `generate_cmakelists = false` in `catch.toml` so `catch` stops overwriting `CMakeLists.txt`. Use this for advanced CMake customisation.

```sh
catch eject
# Now edit CMakeLists.txt freely — catch will never overwrite it
```

### `catch ide <vscode|clion>`

Generates IDE-specific workspace files in the current project.

- **`vscode`** – Creates `.vscode/settings.json`, `.vscode/c_cpp_properties.json`, `.vscode/tasks.json`, `.vscode/launch.json`, and sets `CMAKE_EXPORT_COMPILE_COMMANDS=ON`.
- **`clion`** – Creates `.idea/cmake.xml` with the project's CMake settings.

```sh
catch ide vscode
catch ide clion
```

### `catch docs`

Extracts project layout, settings, targets, dependencies, and source symbols into `docs/PROJECT.md`.

### `catch doctor`

Checks all required and optional toolchain components:

```
[✓] cmake        FOUND (3.28.1)
[✓] ninja        FOUND (1.11.1)
[✓] git          FOUND (2.43.0)
[✓] nvcc         FOUND (12.3)
[✓] llvm-config  FOUND (17.0.6)
[✓] mlir-opt     FOUND
[!] vcpkg        MISSING (optional) — install from https://github.com/microsoft/vcpkg
[!] conan        MISSING (optional) — pip install conan
```

### `catch cmake [path] [options]`

Builds an **existing** CMake project (no `catch.toml` required). Discovers `CMakeLists.txt` in the current or parent directories.

```sh
catch cmake                # current dir
catch cmake ./libs/legacy  # explicit path
catch cmake -- -DFOO=ON    # extra CMake args
```

---

## Configuration Reference (`catch.toml`)

### `[package]`

```toml
[package]
name    = "my_project"      # Required. Must be a valid C identifier.
version = "0.1.0"
type    = "bin"             # "bin" (default) | "lib" | "shared-lib"
```

### `[build]`

```toml
[build]
std               = "20"              # C++ standard (14, 17, 20, 23)
flags             = ["-Wall", "-Wextra"]
defines           = ["FOO=1", "BAR"]
release_flags     = ["-O3", "-DNDEBUG"]
languages         = ["CXX"]          # ["CXX", "CUDA", "C"]
generator         = "ninja"          # "auto" (default) | "ninja" | "make"
jobs              = 8                # parallel build jobs
cmake_args        = ["-DFOO=ON"]     # extra CMake configure args
generate_cmakelists = true           # set false after `catch eject`
```

### `[dependencies]`

Each dependency is a TOML table key. Exactly one source field is required:

```toml
[dependencies]

# Git dependency (pinned to tag)
fmt = { git = "https://github.com/fmtlib/fmt.git", tag = "10.1.1", target = "fmt::fmt" }

# Git dependency (pinned to branch)
spdlog = { git = "https://github.com/gabime/spdlog.git", branch = "v1.x" }

# Local path dependency
mylib = { path = "../mylib" }

# vcpkg binary package
boost = { vcpkg = "boost-filesystem" }

# Conan binary package
zlib = { conan = "zlib/1.3.1" }
```

Fields for git deps: `git`, `tag`, `branch`, `rev`, `version`, `target`.

### `[test]`

```toml
[test]
framework = "auto"   # "auto" (detect) | "ctest" | "googletest" | "catch2" | "doctest"
```

Auto-detection order: `[test].framework` → dep names → `#include` headers in `tests/*.cpp`.

### `[cuda]`

```toml
[cuda]
arch       = ["ampere"]   # named presets or numeric: "75", "80", "86", "90"
                          # presets: volta, turing, ampere, jetson/orin, ada/lovelace, hopper, blackwell, all, native, auto
std        = "17"
flags      = ["-lineinfo"]
separable  = false        # separable compilation
```

### `[llvm]`

```toml
[llvm]
dir        = "/opt/llvm/lib/cmake/llvm"   # LLVM_DIR
mlir_dir   = "/opt/llvm/lib/cmake/mlir"  # MLIR_DIR (inferred from dir if omitted)
mlir       = true
components = ["Support", "Core", "IR"]
mlir_libs  = ["MLIRIR", "MLIRPass", "MLIRTransforms"]

[[llvm.tablegen]]
td     = "include/MyDialect.td"
output = "MyDialect.h.inc"
flags  = ["--gen-op-decls"]
target = "MLIRMyDialectOpsIncGen"      # optional CMake target name
```

### `[profile.<name>]` — Cross-Compilation

```toml
[profile.arm]
system_name      = "Linux"
system_processor = "aarch64"
c_compiler       = "aarch64-linux-gnu-gcc"
cxx_compiler     = "aarch64-linux-gnu-g++"
cuda_compiler    = ""                     # optional
sysroot          = "/sysroot/aarch64"
toolchain_file   = ""                     # optional — overrides all other fields
flags            = ["-march=armv8-a"]
defines          = ["ARM_BUILD"]
cmake_args       = ["-DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY"]
```

Use with `catch build --profile arm`.

### `[workspace]` — Multi-Package Projects

```toml
[workspace]
members         = ["app", "lib", "packages/*"]  # exact paths or trailing /* globs
default_members = ["app"]                        # built when no -p is given
exclude         = ["packages/experimental"]
```

Each member directory must contain its own `catch.toml`.

---

## Detailed Usage Examples

### 1. Basic C++ Binary

```sh
catch new hello_world
cd hello_world
catch build
catch run
```

### 2. Library Project

```sh
catch new mylib --lib
cd mylib
catch build
```

### 3. CUDA Kernel Project

```sh
catch new vec_add --cuda --template kernel
cd vec_add
catch build
catch run
```

The generated `catch.toml` will contain:

```toml
[cuda]
arch = ["native"]
std  = "17"
```

### 4. MLIR Dialect Scaffold

```sh
catch new toy_dialect --mlir --template dialect
cd toy_dialect
catch build
```

This creates `.td` files, a dialect header/source, and wires up `mlir_tablegen()` in `CMakeLists.txt`.

### 5. Workspace (Monorepo)

```sh
mkdir myworkspace && cd myworkspace
cat > catch.toml <<'EOF'
[workspace]
members = ["app", "lib"]
EOF

catch new lib --lib
catch new app
# Edit app/catch.toml to add: [dependencies.lib] path = "../lib"

catch build          # builds lib then app
catch build -p app   # build only app
```

### 6. Watch Mode

```sh
catch watch           # rebuild on any .cpp/.h/catch.toml change
catch watch --test    # rebuild + rerun tests
```

### 7. Cross-Compilation

Add a profile to `catch.toml`:

```toml
[profile.arm]
system_name  = "Linux"
cxx_compiler = "aarch64-linux-gnu-g++"
```

Then:

```sh
catch build --profile arm --release
```

### 8. IDE Integration

```sh
catch ide vscode      # creates .vscode/ with CMake, build, and debug config
catch ide clion       # creates .idea/cmake.xml
```

### 9. vcpkg / Conan Dependencies

```toml
[dependencies.fmt]
vcpkg  = "fmt"
target = "fmt::fmt"

[dependencies.zlib]
conan = "zlib/1.3.1"
```

```sh
# Then build — catch detects toolchain files automatically
catch build
```

### 10. GoogleTest Integration

```toml
[test]
framework = "googletest"
```

Or add a dep named `googletest` and catch auto-wires `gtest_discover_tests()`.

---

## Comparison: Catch vs Alternatives

| Feature | **Catch** | xmake | Meson | Pure CMake |
|---------|-----------|-------|-------|-----------|
| Config format | TOML | Lua | Python-DSL | CMake DSL |
| CUDA named presets | ✅ | ✅ | ❌ | Manual |
| MLIR TableGen wiring | ✅ | ❌ | ❌ | Manual |
| Deterministic lock file | ✅ | ❌ | ❌ | ❌ |
| vcpkg / Conan support | ✅ | ✅ | ✅ | Manual |
| Watch mode | ✅ | ✅ | ❌ | ❌ |
| Workspace / monorepo | ✅ | ✅ | ✅ | Manual |
| Cross-compilation profiles | ✅ | ✅ | ✅ | Manual |
| Eject to raw CMake | ✅ | ❌ | ❌ | Native |
| Written in | Rust | Lua/C++ | Python | CMake |

**Choose Catch when:** you want a Cargo-like DX for C++, first-class CUDA/MLIR support, and a lockfile-based reproducible build, with the ability to eject to raw CMake if needed.

**Choose xmake** for a richer plugin ecosystem and cross-platform scripting.  
**Choose Meson** for excellent IDE integration and a large existing community.  
**Use pure CMake** for maximum portability and control.

---

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

---

## License

This project is licensed under the MIT License — see [LICENSE](LICENSE) for details.
