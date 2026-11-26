use std::process::Command;

/// Expand named CUDA architecture presets (e.g. `"ampere"`, `"hopper"`, `"auto"`)
/// into CMake `CMAKE_CUDA_ARCHITECTURES` tokens.
pub fn resolve_cuda_architectures(archs: &[String]) -> Vec<String> {
    let mut resolved = Vec::new();
    for arch in archs {
        let trimmed = arch.trim();
        if trimmed.is_empty() {
            continue;
        }
        match trimmed.to_ascii_lowercase().as_str() {
            "auto" => {
                let detected = detect_local_cuda_architectures();
                if detected.is_empty() {
                    push_unique(&mut resolved, "native");
                } else {
                    for item in detected {
                        push_unique(&mut resolved, &item);
                    }
                }
            }
            "volta" => push_unique(&mut resolved, "70"),
            "turing" => push_unique(&mut resolved, "75"),
            "ampere" => {
                push_unique(&mut resolved, "80");
                push_unique(&mut resolved, "86");
            }
            "jetson" | "orin" => push_unique(&mut resolved, "87"),
            "ada" | "lovelace" => push_unique(&mut resolved, "89"),
            "hopper" => push_unique(&mut resolved, "90"),
            "blackwell" => {
                push_unique(&mut resolved, "100");
                push_unique(&mut resolved, "120");
            }
            "all" => push_unique(&mut resolved, "all"),
            "all-major" => push_unique(&mut resolved, "all-major"),
            "native" => push_unique(&mut resolved, "native"),
            _ => push_unique(&mut resolved, trimmed),
        }
    }
    if resolved.is_empty() {
        resolved.push("native".to_string());
    }
    resolved
}

/// Detect local NVIDIA GPU compute capabilities via `nvidia-smi`.
pub fn detect_local_cuda_architectures() -> Vec<String> {
    let Ok(output) = Command::new("nvidia-smi")
        .args(["--query-gpu=compute_cap", "--format=csv,noheader"])
        .output()
    else {
        return Vec::new();
    };

    if !output.status.success() {
        return Vec::new();
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_nvidia_smi_compute_caps(&stdout)
}

/// Parse `nvidia-smi --query-gpu=compute_cap --format=csv,noheader` lines such as `"8.6"` into `"86"`.
pub fn parse_nvidia_smi_compute_caps(output: &str) -> Vec<String> {
    let mut caps = Vec::new();
    for line in output.lines() {
        let cleaned = line.trim().replace('.', "");
        if !cleaned.is_empty() && cleaned.chars().all(|c| c.is_ascii_digit()) {
            push_unique(&mut caps, &cleaned);
        }
    }
    caps
}

fn push_unique(target: &mut Vec<String>, value: &str) {
    if !target.iter().any(|existing| existing == value) {
        target.push(value.to_string());
    }
}
