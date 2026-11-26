# CUDA Inference Kernel Example

Demonstrates a fused bias-add + ReLU activation kernel, typical in neural-network
inference pipelines, using `catch` for the build.

## Kernels

- `bias_relu_fused` — fused bias-add + ReLU in a single pass (avoids a second global-memory round-trip)

## Build & Run

```sh
catch build
catch run
```

## What It Shows

- Multiple arch presets in a single `[cuda]` block (`ampere`, `hopper`)
- Pure CUDA in `src/main.cu`
- CTest integration via `tests/test_inference.cu`
