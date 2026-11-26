// Fused Bias-Add + ReLU Inference Kernel
// Typical primitive for neural network inference.

#include <cuda_runtime.h>
#include <cstdio>
#include <cstdlib>
#include <cmath>

/// Fused kernel: out[i] = max(0, in[i] + bias[i % bias_size])
__global__ void bias_relu_fused(
    const float* __restrict__ in,
    const float* __restrict__ bias,
    float* __restrict__ out,
    int n,
    int bias_size)
{
    int idx = blockIdx.x * blockDim.x + threadIdx.x;
    if (idx < n) {
        float val = in[idx] + bias[idx % bias_size];
        out[idx] = val > 0.f ? val : 0.f;
    }
}

int main() {
    const int N = 2048;
    const int BIAS = 64;
    const size_t bytes = N * sizeof(float);
    const size_t bias_bytes = BIAS * sizeof(float);

    float* h_in   = (float*)malloc(bytes);
    float* h_bias = (float*)malloc(bias_bytes);
    float* h_out  = (float*)malloc(bytes);

    for (int i = 0; i < N;    i++) h_in[i]   = (float)(i % 128) - 64.f;
    for (int i = 0; i < BIAS; i++) h_bias[i] = 1.f;  // +1 bias

    float *d_in, *d_bias, *d_out;
    cudaMalloc(&d_in,   bytes);
    cudaMalloc(&d_bias, bias_bytes);
    cudaMalloc(&d_out,  bytes);

    cudaMemcpy(d_in,   h_in,   bytes,      cudaMemcpyHostToDevice);
    cudaMemcpy(d_bias, h_bias, bias_bytes, cudaMemcpyHostToDevice);

    int threads = 256;
    int blocks  = (N + threads - 1) / threads;
    bias_relu_fused<<<blocks, threads>>>(d_in, d_bias, d_out, N, BIAS);
    cudaDeviceSynchronize();

    cudaMemcpy(h_out, d_out, bytes, cudaMemcpyDeviceToHost);

    // Validate: each output >= 0
    bool ok = true;
    for (int i = 0; i < N; i++) {
        float expected = fmaxf(0.f, h_in[i] + h_bias[i % BIAS]);
        if (fabsf(h_out[i] - expected) > 1e-5f) {
            fprintf(stderr, "MISMATCH at %d: got %f, expected %f\n", i, h_out[i], expected);
            ok = false;
            break;
        }
    }

    printf("%s\n", ok ? "PASS: bias_relu_fused result correct" : "FAIL");

    cudaFree(d_in); cudaFree(d_bias); cudaFree(d_out);
    free(h_in); free(h_bias); free(h_out);
    return ok ? 0 : 1;
}
