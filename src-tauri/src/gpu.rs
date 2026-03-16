use serde::{Deserialize, Serialize};
use std::process::Command;

/// GPU backend detected on the current platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuBackend {
    Metal,
    Cuda,
    Cpu,
}

/// Detect the best available GPU backend for the current platform.
pub fn detect_gpu() -> GpuBackend {
    #[cfg(target_os = "macos")]
    {
        if cfg!(target_arch = "aarch64") {
            return GpuBackend::Metal;
        }
        // x86_64 Mac — check system_profiler for Metal support
        if let Ok(output) = Command::new("system_profiler")
            .arg("SPDisplaysDataType")
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("Metal") {
                return GpuBackend::Metal;
            }
        }
        return GpuBackend::Cpu;
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        if Command::new("nvidia-smi").output().is_ok() {
            return GpuBackend::Cuda;
        }
        return GpuBackend::Cpu;
    }

    #[allow(unreachable_code)]
    GpuBackend::Cpu
}

impl GpuBackend {
    pub fn as_str(&self) -> &'static str {
        match self {
            GpuBackend::Metal => "metal",
            GpuBackend::Cuda => "cuda",
            GpuBackend::Cpu => "cpu",
        }
    }
}

/// Number of GPU layers to offload. Returns 99 for accelerated backends,
/// 0 for CPU (or when `force_cpu` is set).
pub fn ngl_for_backend(backend: GpuBackend, force_cpu: bool) -> u32 {
    if force_cpu {
        return 0;
    }
    match backend {
        GpuBackend::Metal | GpuBackend::Cuda => 99,
        GpuBackend::Cpu => 0,
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_gpu_runs_without_panic() {
        let _backend = detect_gpu();
    }

    #[test]
    fn ngl_for_metal() {
        assert_eq!(ngl_for_backend(GpuBackend::Metal, false), 99);
    }

    #[test]
    fn ngl_for_cuda() {
        assert_eq!(ngl_for_backend(GpuBackend::Cuda, false), 99);
    }

    #[test]
    fn ngl_for_cpu() {
        assert_eq!(ngl_for_backend(GpuBackend::Cpu, false), 0);
    }

    #[test]
    fn ngl_force_cpu_overrides_gpu() {
        assert_eq!(ngl_for_backend(GpuBackend::Metal, true), 0);
        assert_eq!(ngl_for_backend(GpuBackend::Cuda, true), 0);
    }

    #[test]
    fn gpu_backend_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&GpuBackend::Metal).unwrap(),
            "\"metal\""
        );
        assert_eq!(
            serde_json::to_string(&GpuBackend::Cuda).unwrap(),
            "\"cuda\""
        );
        assert_eq!(
            serde_json::to_string(&GpuBackend::Cpu).unwrap(),
            "\"cpu\""
        );
    }
}
