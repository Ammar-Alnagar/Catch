use catch::cuda::{parse_nvidia_smi_compute_caps, resolve_cuda_architectures};

// ── Preset expansion ────────────────────────────────────────────────────────

#[test]
fn test_resolve_cuda_architectures_passthrough() {
    let result = resolve_cuda_architectures(&["75".to_string()]);
    assert_eq!(result, vec!["75"]);
}

#[test]
fn test_resolve_cuda_architectures_turing() {
    let result = resolve_cuda_architectures(&["turing".to_string()]);
    assert_eq!(result, vec!["75"]);
}

#[test]
fn test_resolve_cuda_architectures_ampere() {
    let result = resolve_cuda_architectures(&["ampere".to_string()]);
    assert_eq!(result, vec!["80", "86"]);
}

#[test]
fn test_resolve_cuda_architectures_hopper() {
    let result = resolve_cuda_architectures(&["hopper".to_string()]);
    assert_eq!(result, vec!["90"]);
}

#[test]
fn test_resolve_cuda_architectures_ada() {
    let result = resolve_cuda_architectures(&["ada".to_string()]);
    assert_eq!(result, vec!["89"]);
}

#[test]
fn test_resolve_cuda_architectures_lovelace_alias() {
    // "lovelace" is an alias for "ada"
    let result = resolve_cuda_architectures(&["lovelace".to_string()]);
    assert_eq!(result, vec!["89"]);
}

#[test]
fn test_resolve_cuda_architectures_blackwell() {
    let result = resolve_cuda_architectures(&["blackwell".to_string()]);
    assert_eq!(result, vec!["100", "120"]);
}

#[test]
fn test_resolve_cuda_architectures_volta() {
    let result = resolve_cuda_architectures(&["volta".to_string()]);
    assert_eq!(result, vec!["70"]);
}

#[test]
fn test_resolve_cuda_architectures_orin() {
    let result = resolve_cuda_architectures(&["orin".to_string()]);
    assert_eq!(result, vec!["87"]);
}

#[test]
fn test_resolve_cuda_architectures_all_passthrough() {
    let result = resolve_cuda_architectures(&["all".to_string()]);
    assert_eq!(result, vec!["all"]);
}

#[test]
fn test_resolve_cuda_architectures_native_passthrough() {
    let result = resolve_cuda_architectures(&["native".to_string()]);
    assert_eq!(result, vec!["native"]);
}

#[test]
fn test_resolve_cuda_architectures_multiple_presets() {
    let result = resolve_cuda_architectures(&[
        "turing".to_string(),
        "ampere".to_string(),
    ]);
    assert_eq!(result, vec!["75", "80", "86"]);
}

#[test]
fn test_resolve_cuda_architectures_deduplication() {
    // "86" explicitly + "ampere" (which also includes 86) → no duplicate
    let result = resolve_cuda_architectures(&[
        "ampere".to_string(),
        "86".to_string(),
    ]);
    assert_eq!(result, vec!["80", "86"]);
}

#[test]
fn test_resolve_cuda_architectures_empty_defaults_to_native() {
    let result = resolve_cuda_architectures(&[]);
    assert_eq!(result, vec!["native"]);
}

#[test]
fn test_resolve_cuda_architectures_case_insensitive() {
    let result = resolve_cuda_architectures(&["AMPERE".to_string()]);
    assert_eq!(result, vec!["80", "86"]);
    let result2 = resolve_cuda_architectures(&["Hopper".to_string()]);
    assert_eq!(result2, vec!["90"]);
}

// ── nvidia-smi parsing ───────────────────────────────────────────────────────

#[test]
fn test_parse_nvidia_smi_compute_caps_single() {
    let output = "8.6\n";
    let result = parse_nvidia_smi_compute_caps(output);
    assert_eq!(result, vec!["86"]);
}

#[test]
fn test_parse_nvidia_smi_compute_caps_multi_gpu() {
    let output = "8.6\n7.5\n";
    let result = parse_nvidia_smi_compute_caps(output);
    assert_eq!(result, vec!["86", "75"]);
}

#[test]
fn test_parse_nvidia_smi_compute_caps_whitespace() {
    let output = "  9.0  \n  8.6  \n";
    let result = parse_nvidia_smi_compute_caps(output);
    assert_eq!(result, vec!["90", "86"]);
}

#[test]
fn test_parse_nvidia_smi_compute_caps_duplicate_gpu() {
    // Two identical GPUs → deduplicated
    let output = "8.6\n8.6\n";
    let result = parse_nvidia_smi_compute_caps(output);
    assert_eq!(result, vec!["86"]);
}

#[test]
fn test_parse_nvidia_smi_compute_caps_empty() {
    let output = "";
    let result = parse_nvidia_smi_compute_caps(output);
    assert!(result.is_empty());
}

#[test]
fn test_parse_nvidia_smi_compute_caps_ignores_non_numeric() {
    let output = "N/A\n8.6\nERROR\n";
    let result = parse_nvidia_smi_compute_caps(output);
    assert_eq!(result, vec!["86"]);
}
