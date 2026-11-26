# MLIR Custom Dialect Example

A minimal custom MLIR dialect (`Toy`) demonstrating how to scaffold a new MLIR dialect
using `catch` and TableGen.

## Structure

```
mlir_dialect/
├── catch.toml              # catch configuration with [[llvm.tablegen]] entries
├── include/
│   └── Toy/
│       ├── ToyDialect.td   # TableGen dialect definition
│       └── ToyOps.td       # TableGen operation definitions
└── src/
    └── main.cpp            # Driver: initialises context and creates Toy ops
```

## Build

```sh
# Requires LLVM/MLIR ≥ 16 on PATH or LLVM_DIR set
catch build
catch run
```

## What It Shows

- `[llvm]` section with `mlir = true` and `mlir_libs`
- `[[llvm.tablegen]]` array — multiple `.td` → `.inc` generation steps
- Automatic `mlir_tablegen()` / `add_public_tablegen_target()` emission in `CMakeLists.txt`
