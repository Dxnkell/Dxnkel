//! `gpu_identity` Tauri command (DXNKEL Phase 4.4).
//!
//! Exposes the central GPU identity engine (`dxnkel-gpu-identity`) to the
//! launcher UI as a second, additive command. It does not replace or touch the
//! existing `hardware_info` command: that keeps its shape and callers.
//!
//! On Windows it enumerates the real adapters and returns only the real GPUs,
//! each with its model, PCI ids, architecture, dedicated VRAM, shared system
//! memory (kept apart), driver version, Direct3D 12 feature level and ray
//! tracing runtime tier. On platforms without a detection backend yet (Linux),
//! it returns `DetectionUnavailable` rather than any fabricated GPU data.

use dxnkel_gpu_identity::detect::GpuDeviceInfo;
use serde::Serialize;

/// The outcome of a GPU identity detection attempt. Four distinct states so an
/// error or an empty result is never dressed up as a successful one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GpuIdentityStatus {
    /// Detection ran and found at least one real GPU; `gpus` is non-empty.
    Available,
    /// Detection ran but found no real GPU (for example only a software
    /// adapter); `gpus` is empty.
    NoHardwareFound,
    /// Detection failed; `reason` carries the error.
    DetectionError,
    /// No detection backend on this platform yet (Linux); `reason` says so.
    DetectionUnavailable,
}

/// The `gpu_identity` command's reply. `gpus` carries the per-adapter facts
/// from the identity engine serialized as JSON; `reason` is set only for the
/// error and unavailable states.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuIdentityReport {
    pub status: GpuIdentityStatus,
    pub gpus: Vec<GpuDeviceInfo>,
    pub reason: Option<String>,
}

impl GpuIdentityReport {
    // Produced only by the Windows detection path (and the tests); on a target
    // without a backend the sole outcome is `unavailable`.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn available(gpus: Vec<GpuDeviceInfo>) -> Self {
        Self {
            status: GpuIdentityStatus::Available,
            gpus,
            reason: None,
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn no_hardware() -> Self {
        Self {
            status: GpuIdentityStatus::NoHardwareFound,
            gpus: Vec::new(),
            reason: None,
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn error(reason: impl Into<String>) -> Self {
        Self {
            status: GpuIdentityStatus::DetectionError,
            gpus: Vec::new(),
            reason: Some(reason.into()),
        }
    }

    #[cfg_attr(windows, allow(dead_code))]
    fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            status: GpuIdentityStatus::DetectionUnavailable,
            gpus: Vec::new(),
            reason: Some(reason.into()),
        }
    }
}

/// Produce the report for the current platform. Windows enumerates real
/// adapters; everywhere else reports detection as unavailable.
#[cfg(windows)]
#[must_use]
pub fn report() -> GpuIdentityReport {
    match dxnkel_gpu_identity::detect::dxgi::detect_real_gpus() {
        Ok(gpus) if gpus.is_empty() => GpuIdentityReport::no_hardware(),
        Ok(gpus) => GpuIdentityReport::available(gpus),
        Err(error) => {
            GpuIdentityReport::error(format!("DXGI adapter enumeration failed: {error}"))
        }
    }
}

/// Non-Windows: detection is not implemented yet, so no GPU data is produced.
#[cfg(not(windows))]
#[must_use]
pub fn report() -> GpuIdentityReport {
    GpuIdentityReport::unavailable(
        "GPU identity detection is not implemented on this platform yet",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use dxnkel_gpu_identity::detect::{RawAdapter, classify_all, real_gpus};

    const GIB: u64 = 1024 * 1024 * 1024;

    fn sample_adapters() -> Vec<RawAdapter> {
        vec![
            RawAdapter {
                vendor_id: 0x1002,
                device_id: 0x73BF,
                name: "AMD Radeon RX 6800 XT".to_owned(),
                dedicated_video_memory: 16 * GIB,
                shared_system_memory: 16 * GIB,
                is_software: false,
                driver_version_raw: Some(0x0020_0000_0001_8000),
                dx12_feature_level_raw: Some(0xc200),
                raytracing_tier_raw: Some(11),
            },
            RawAdapter {
                vendor_id: 0x10de,
                device_id: 0x2786,
                name: "NVIDIA GeForce RTX 4070".to_owned(),
                dedicated_video_memory: 12 * GIB,
                shared_system_memory: 16 * GIB,
                is_software: false,
                // Missing driver version: must surface as null, never guessed.
                driver_version_raw: None,
                dx12_feature_level_raw: Some(0xc200),
                raytracing_tier_raw: Some(11),
            },
            RawAdapter {
                vendor_id: 0x1234,
                device_id: 0x5678,
                name: "Unknown Accelerator".to_owned(),
                dedicated_video_memory: 4 * GIB,
                shared_system_memory: 8 * GIB,
                is_software: false,
                driver_version_raw: Some(0x0001_0000_0000_0000),
                dx12_feature_level_raw: Some(0xc000),
                raytracing_tier_raw: Some(0),
            },
            RawAdapter {
                vendor_id: 0x1414,
                device_id: 0x008c,
                name: "Microsoft Basic Render Driver".to_owned(),
                dedicated_video_memory: 0,
                shared_system_memory: 0,
                is_software: true,
                driver_version_raw: None,
                dx12_feature_level_raw: Some(0xc000),
                raytracing_tier_raw: Some(0),
            },
        ]
    }

    #[test]
    fn report_serializes_available_with_multiple_gpus() {
        let gpus = real_gpus(classify_all(&sample_adapters()));
        // Software adapter filtered out: three real GPUs.
        assert_eq!(gpus.len(), 3);
        let report = GpuIdentityReport::available(gpus);
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["status"], "available");
        assert_eq!(json["gpus"].as_array().unwrap().len(), 3);
        assert!(json["reason"].is_null());
    }

    #[test]
    fn missing_driver_surfaces_as_null_not_a_guess() {
        let gpus = real_gpus(classify_all(&sample_adapters()));
        let report = GpuIdentityReport::available(gpus);
        let json = serde_json::to_value(&report).unwrap();
        let nvidia = json["gpus"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["identity"]["modelName"] == "NVIDIA GeForce RTX 4070")
            .unwrap();
        assert!(nvidia["driverVersion"].is_null());
    }

    #[test]
    fn unknown_gpu_is_kept_but_marked_unknown() {
        let gpus = real_gpus(classify_all(&sample_adapters()));
        let report = GpuIdentityReport::available(gpus);
        let json = serde_json::to_value(&report).unwrap();
        let unknown = json["gpus"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["identity"]["modelName"] == "Unknown Accelerator")
            .unwrap();
        assert_eq!(unknown["identity"]["class"]["vendor"], "unknown");
        assert_eq!(unknown["identity"]["class"]["architecture"], "unknown");
    }

    #[test]
    fn report_serializes_unavailable_without_gpus() {
        let report = GpuIdentityReport::unavailable("not implemented here");
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["status"], "detectionUnavailable");
        assert_eq!(json["gpus"].as_array().unwrap().len(), 0);
        assert_eq!(json["reason"], "not implemented here");
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_report_is_unavailable() {
        let report = report();
        assert_eq!(report.status, GpuIdentityStatus::DetectionUnavailable);
        assert!(report.gpus.is_empty());
        assert!(report.reason.is_some());
    }
}
