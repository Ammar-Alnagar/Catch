pub const CATCH_TOML_TEMPLATE: &str = r#"[package]
name = "{name}"
version = "0.1.0"
type = "{pkg_type}"

[build]
std = "20"
flags = ["-Wall", "-Wextra"]
defines = []
release_flags = ["-O3", "-DNDEBUG"]
languages = {languages}
generator = "auto"
{cuda_section}{llvm_section}"#;

pub const MAIN_CPP_TEMPLATE: &str = r#"#include <iostream>

int main() {
    std::cout << "Hello, World!" << std::endl;
    return 0;
}
"#;

pub const LIB_HPP_TEMPLATE: &str = r#"#pragma once

namespace {name} {
    int add(int a, int b);
}
"#;

pub const LIB_CPP_TEMPLATE: &str = r#"#include "{name}.hpp"

namespace {name} {
    int add(int a, int b) {
        return a + b;
    }
}
"#;

pub const LIB_TEST_CPP_TEMPLATE: &str = r#"#include "{name}.hpp"
#include <cassert>

int main() {
    assert({name}::add(2, 3) == 5);
    return 0;
}
"#;

pub const MLIR_MAIN_CPP_TEMPLATE: &str = r#"#include "mlir/IR/MLIRContext.h"
#include "mlir/IR/BuiltinOps.h"
#include <iostream>

int main() {
    mlir::MLIRContext context;
    std::cout << "MLIR Context initialized successfully!" << std::endl;
    return 0;
}
"#;

pub const MLIR_DIALECT_TD_TEMPLATE: &str = r#"#ifndef {GUARD}_DIALECT_TD
#define {GUARD}_DIALECT_TD

include "mlir/IR/OpBase.td"

def {Prefix}_Dialect : Dialect {
  let name = "{ns}";
  let summary = "A custom {name} MLIR dialect.";
  let cppNamespace = "::mlir::{ns}";
}

class {Prefix}_Op<string mnemonic, list<Trait> traits = []> :
    Op<{Prefix}_Dialect, mnemonic, traits>;

#endif
"#;

pub const MLIR_OPS_TD_TEMPLATE: &str = r#"#ifndef {GUARD}_OPS_TD
#define {GUARD}_OPS_TD

include "{Prefix}Dialect.td"
include "mlir/Interfaces/SideEffectInterfaces.td"

def {Prefix}_ConstantOp : {Prefix}_Op<"constant", [Pure]> {
  let summary = "Produces a constant integer value.";
  let arguments = (ins I64Attr:$value);
  let results = (outs I64:$res);
}

#endif
"#;

pub const MLIR_DIALECT_H_TEMPLATE: &str = r#"#pragma once

#include "mlir/IR/Dialect.h"
#include "mlir/IR/OpDefinition.h"
#include "mlir/Interfaces/SideEffectInterfaces.h"

#include "Dialect/{Prefix}Dialect.h.inc"

#define GET_OP_CLASSES
#include "Dialect/{Prefix}Ops.h.inc"
"#;

pub const MLIR_DIALECT_CPP_TEMPLATE: &str = r#"#include "Dialect/{Prefix}Dialect.h"

using namespace mlir;
using namespace mlir::{ns};

#include "Dialect/{Prefix}Dialect.cpp.inc"

void {Prefix}Dialect::initialize() {
  addOperations<
#define GET_OP_LIST
#include "Dialect/{Prefix}Ops.cpp.inc"
      >();
}

#define GET_OP_CLASSES
#include "Dialect/{Prefix}Ops.cpp.inc"
"#;

pub const MLIR_DIALECT_MAIN_CPP_TEMPLATE: &str = r#"#include "Dialect/{Prefix}Dialect.h"
#include "mlir/IR/Builders.h"
#include "mlir/IR/BuiltinOps.h"
#include "mlir/IR/MLIRContext.h"
#include <iostream>

int main() {
    mlir::MLIRContext context;
    context.getOrLoadDialect<mlir::{ns}::{Prefix}Dialect>();

    mlir::OpBuilder builder(&context);
    auto module = mlir::ModuleOp::create(builder.getUnknownLoc());
    module->print(llvm::outs());
    std::cout << "\nLoaded {Prefix}Dialect successfully!\n";
    return 0;
}
"#;

pub const MLIR_PASS_H_TEMPLATE: &str = r#"#pragma once

#include "mlir/Pass/Pass.h"
#include <memory>

namespace {ns} {
std::unique_ptr<mlir::Pass> createDemoRewritePass();
} // namespace {ns}
"#;

pub const MLIR_PASS_CPP_TEMPLATE: &str = r#"#include "Passes/DemoPass.h"
#include "mlir/IR/BuiltinOps.h"
#include "llvm/Support/raw_ostream.h"

namespace {
struct DemoRewritePass
    : public mlir::PassWrapper<DemoRewritePass, mlir::OperationPass<mlir::ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(DemoRewritePass)

  llvm::StringRef getArgument() const final { return "demo-rewrite"; }
  llvm::StringRef getDescription() const final {
    return "Sample MLIR module pass scaffolded by catch.";
  }

  void runOnOperation() override {
    mlir::ModuleOp module = getOperation();
    module.walk([](mlir::Operation *op) {
      llvm::outs() << "Visiting op: " << op->getName() << "\n";
    });
  }
};
} // namespace

namespace {ns} {
std::unique_ptr<mlir::Pass> createDemoRewritePass() {
  return std::make_unique<DemoRewritePass>();
}
} // namespace {ns}
"#;

pub const MLIR_PASS_MAIN_CPP_TEMPLATE: &str = r#"#include "Passes/DemoPass.h"
#include "mlir/IR/Builders.h"
#include "mlir/IR/BuiltinOps.h"
#include "mlir/IR/MLIRContext.h"
#include "mlir/Pass/PassManager.h"
#include <iostream>

int main() {
    mlir::MLIRContext context;
    mlir::OpBuilder builder(&context);
    auto module = mlir::ModuleOp::create(builder.getUnknownLoc());

    mlir::PassManager pm(&context);
    pm.addPass({ns}::createDemoRewritePass());
    if (mlir::failed(pm.run(module))) {
        std::cerr << "Pass pipeline failed!\n";
        return 1;
    }

    std::cout << "MLIR pass pipeline succeeded!\n";
    return 0;
}
"#;

pub const MAIN_CU_TEMPLATE: &str = r#"#include <cstdio>
#include <cuda_runtime.h>

__global__ void hello_kernel() {
    printf("Hello from GPU thread %d\n", threadIdx.x);
}

int main() {
    hello_kernel<<<1, 1>>>();
    cudaDeviceSynchronize();
    return 0;
}
"#;

pub const CUDA_KERNEL_CUH_TEMPLATE: &str = r#"#pragma once

#include <cuda_runtime.h>

namespace kernels {

/// Launch vector addition: c = a + b for n elements.
void launch_vector_add(const float* d_a, const float* d_b, float* d_c, int n, cudaStream_t stream = nullptr);

} // namespace kernels
"#;

pub const CUDA_KERNEL_MAIN_CU_TEMPLATE: &str = r#"#include "kernels.cuh"
#include <cmath>
#include <cstdio>
#include <vector>

#define CUDA_CHECK(call)                                                       \
    do {                                                                       \
        cudaError_t err = (call);                                              \
        if (err != cudaSuccess) {                                              \
            std::fprintf(stderr, "CUDA error at %s:%d: %s\n", __FILE__,        \
                         __LINE__, cudaGetErrorString(err));                   \
            return 1;                                                          \
        }                                                                      \
    } while (0)

__global__ void vector_add_kernel(const float* __restrict__ a,
                                  const float* __restrict__ b,
                                  float* __restrict__ c,
                                  int n) {
    int idx = blockIdx.x * blockDim.x + threadIdx.x;
    if (idx < n) {
        c[idx] = a[idx] + b[idx];
    }
}

namespace kernels {
void launch_vector_add(const float* d_a, const float* d_b, float* d_c, int n, cudaStream_t stream) {
    constexpr int kBlockSize = 256;
    int grid_size = (n + kBlockSize - 1) / kBlockSize;
    vector_add_kernel<<<grid_size, kBlockSize, 0, stream>>>(d_a, d_b, d_c, n);
}
} // namespace kernels

int main() {
    constexpr int N = 1 << 20;
    const size_t bytes = N * sizeof(float);

    std::vector<float> h_a(N, 1.5f);
    std::vector<float> h_b(N, 2.5f);
    std::vector<float> h_c(N, 0.0f);

    float *d_a = nullptr, *d_b = nullptr, *d_c = nullptr;
    CUDA_CHECK(cudaMalloc(&d_a, bytes));
    CUDA_CHECK(cudaMalloc(&d_b, bytes));
    CUDA_CHECK(cudaMalloc(&d_c, bytes));

    CUDA_CHECK(cudaMemcpy(d_a, h_a.data(), bytes, cudaMemcpyHostToDevice));
    CUDA_CHECK(cudaMemcpy(d_b, h_b.data(), bytes, cudaMemcpyHostToDevice));

    cudaEvent_t start, stop;
    CUDA_CHECK(cudaEventCreate(&start));
    CUDA_CHECK(cudaEventCreate(&stop));

    CUDA_CHECK(cudaEventRecord(start));
    kernels::launch_vector_add(d_a, d_b, d_c, N);
    CUDA_CHECK(cudaEventRecord(stop));
    CUDA_CHECK(cudaEventSynchronize(stop));

    float ms = 0.0f;
    CUDA_CHECK(cudaEventElapsedTime(&ms, start, stop));
    CUDA_CHECK(cudaMemcpy(h_c.data(), d_c, bytes, cudaMemcpyDeviceToHost));

    for (int i = 0; i < N; ++i) {
        if (std::fabs(h_c[i] - 4.0f) > 1e-5f) {
            std::fprintf(stderr, "Mismatch at index %d: got %f\n", i, h_c[i]);
            return 1;
        }
    }

    std::printf("Verified %d elements in %.3f ms\n", N, ms);

    cudaEventDestroy(start);
    cudaEventDestroy(stop);
    cudaFree(d_a);
    cudaFree(d_b);
    cudaFree(d_c);
    return 0;
}
"#;

pub const CUDA_INFERENCE_CUH_TEMPLATE: &str = r#"#pragma once

#include <cstddef>
#include <cuda_runtime.h>
#include <stdexcept>

namespace infer {

struct DeviceBuffer {
    float* ptr = nullptr;
    size_t count = 0;

    explicit DeviceBuffer(size_t n) : count(n) {
        if (cudaMalloc(&ptr, n * sizeof(float)) != cudaSuccess) {
            throw std::runtime_error("cudaMalloc failed");
        }
    }

    ~DeviceBuffer() {
        if (ptr) {
            cudaFree(ptr);
        }
    }

    DeviceBuffer(const DeviceBuffer&) = delete;
    DeviceBuffer& operator=(const DeviceBuffer&) = delete;
};

} // namespace infer
"#;

pub const CUDA_INFERENCE_MAIN_CU_TEMPLATE: &str = r#"#include "tensor.cuh"
#include <algorithm>
#include <cstdio>
#include <vector>

__global__ void fused_bias_relu_kernel(const float* __restrict__ x,
                                       const float* __restrict__ bias,
                                       float* __restrict__ out,
                                       int batch,
                                       int hidden) {
    int idx = blockIdx.x * blockDim.x + threadIdx.x;
    int total = batch * hidden;
    if (idx < total) {
        int col = idx % hidden;
        float v = x[idx] + bias[col];
        out[idx] = v > 0.0f ? v : 0.0f;
    }
}

int main() {
    constexpr int batch = 4;
    constexpr int hidden = 8;
    constexpr int total = batch * hidden;

    std::vector<float> h_x(total, -0.5f);
    h_x[0] = 2.0f;
    std::vector<float> h_bias(hidden, 1.0f);
    std::vector<float> h_out(total, 0.0f);

    infer::DeviceBuffer d_x(total), d_bias(hidden), d_out(total);
    cudaMemcpy(d_x.ptr, h_x.data(), total * sizeof(float), cudaMemcpyHostToDevice);
    cudaMemcpy(d_bias.ptr, h_bias.data(), hidden * sizeof(float), cudaMemcpyHostToDevice);

    fused_bias_relu_kernel<<<1, total>>>(d_x.ptr, d_bias.ptr, d_out.ptr, batch, hidden);
    cudaDeviceSynchronize();
    cudaMemcpy(h_out.data(), d_out.ptr, total * sizeof(float), cudaMemcpyDeviceToHost);

    std::printf("Fused Bias+ReLU inference output[0]=%.2f output[1]=%.2f\n", h_out[0], h_out[1]);
    return 0;
}
"#;

pub const GITIGNORE_TEMPLATE: &str = r#"build/
.cache/
.catch/
compile_commands.json
*.o
*.a
*.so
*.dylib
*.exe
"#;

pub const VSCODE_CPP_PROPERTIES_TEMPLATE: &str = r#"{
  "configurations": [
    {
      "name": "catch",
      "compileCommands": "${workspaceFolder}/compile_commands.json",
      "cppStandard": "c++{std}",
      "intelliSenseMode": "${default}"
    }
  ],
  "version": 4
}
"#;

pub const VSCODE_TASKS_TEMPLATE: &str = r#"{
  "version": "2.0.0",
  "tasks": [
    {
      "label": "catch: build",
      "type": "shell",
      "command": "catch build",
      "group": {
        "kind": "build",
        "isDefault": true
      },
      "problemMatcher": ["$gcc"]
    },
    {
      "label": "catch: build (release)",
      "type": "shell",
      "command": "catch build --release",
      "group": "build",
      "problemMatcher": ["$gcc"]
    },
    {
      "label": "catch: test",
      "type": "shell",
      "command": "catch test",
      "group": {
        "kind": "test",
        "isDefault": true
      }
    }
  ]
}
"#;

pub const VSCODE_LAUNCH_TEMPLATE: &str = r#"{
  "version": "0.2.0",
  "configurations": [
    {
      "name": "catch: debug {name}",
      "type": "cppdbg",
      "request": "launch",
      "program": "${workspaceFolder}/build/{name}",
      "args": [],
      "cwd": "${workspaceFolder}",
      "preLaunchTask": "catch: build"
    }
  ]
}
"#;

