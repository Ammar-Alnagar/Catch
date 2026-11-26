# CUDA Vector-Add Kernel Example

A minimal CUDA project using `catch` that demonstrates a device vector-add kernel,
host validation, and the `catch.toml`-based CUDA workflow.

## Build & Run

```sh
# From the repository root:
catch build
catch run

# Or with an explicit GPU architecture:
catch build  # arch = ["ampere"] is set in catch.toml
```

## What It Shows

- `[cuda]` section with named arch preset (`ampere`)
- Separable compilation disabled (default)
- Pure CUDA kernel in `src/main.cu`
- CTest integration via `tests/test_vecadd.cu`
