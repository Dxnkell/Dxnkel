//! `gpu_identity` Tauri command (DXNKEL Phase 4.4).
//!
//! Exposes the central GPU identity engine (`dxnkel-gpu-identity`) to the
//! launcher UI as a second, additive command. It does not replace or touch the
//! existing `hardware_info` command: that keeps its shape and callers.
//!
//! On Windows it enumerates the real adapters and returns only the real GPUs,
//! each with its model, PCI ids, architecture, dedicated VRAM, shared system
//! memory (kept apart), driver version, Direct3D 12 feature level and ray
//! tracing runtime tier. Since Phase 4.5, Linux reports real sysfs DRM data;
//! a platform with no detection source returns `DetectionUnavailable` rather
//! than any fabricated GPU data.

// The report type and its four states live in the identity crate, shared with
// the `dxnkel-gpu-probe` CLI, so the launcher and the tool cannot drift apart.
pub use dxnkel_gpu_identity::report::{GpuIdentityReport, GpuIdentityStatus};

/// Produce the report for the current platform: DXGI on Windows, sysfs DRM
/// (plus Vulkan when built in) on Linux, `detectionUnavailable` elsewhere.
#[must_use]
pub fn report() -> GpuIdentityReport {
    dxnkel_gpu_identity::report::detect_report()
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

    #[test]
    fn empty_detection_is_no_hardware_not_available() {
        let report = GpuIdentityReport::available(Vec::new());
        assert_eq!(report.status, GpuIdentityStatus::NoHardwareFound);
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["status"], "noHardwareFound");
    }

    #[test]
    fn errors_are_not_reported_as_success() {
        let report = GpuIdentityReport::error("DXGI adapter enumeration failed: test");
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["status"], "detectionError");
        assert!(json["gpus"].as_array().unwrap().is_empty());
        assert!(json["reason"].as_str().unwrap().contains("failed"));
    }

    #[test]
    fn report_on_this_platform_never_panics_and_has_a_known_state() {
        // Whatever this machine has (a CI runner may have no GPU), the
        // command returns one of the four states and only real GPUs.
        let report = report();
        assert!(report.gpus.iter().all(|g| g.is_real_gpu()));
        assert_eq!(
            report.status == GpuIdentityStatus::Available,
            !report.gpus.is_empty()
        );
    }
}
