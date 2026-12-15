//! Linux GPU detection against fixture sysfs trees (Phase 4.5).
//!
//! Each directory under `tests/fixtures/linux/` is a fake root holding
//! `sys/class/drm/...` (and usually a `pci.ids` subset) plus an
//! `expected.json`. Detection runs with Vulkan unavailable, so these cases pin
//! the sysfs path alone; Vulkan merging is unit-tested in `detect::linux`.
//! The same fixtures are meant to be shared with the Linux launcher's Python
//! reader, so both stay in lockstep.
//!
//! These are simulated inputs, not real hardware.

use std::fs;
use std::path::{Path, PathBuf};

use dxnkel_gpu_identity::detect::linux::{self, VulkanStatus};
use dxnkel_gpu_identity::report::{self, GpuIdentityStatus};
use serde_json::Value;

fn fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/linux");
    let mut out: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("fixture directory")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.join("expected.json").is_file())
        .collect();
    out.sort();
    out
}

/// `DetectedWithGaps` -> `detectedWithGaps`, matching the serde camelCase names.
fn camel<T: std::fmt::Debug>(v: T) -> String {
    let s = format!("{v:?}");
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_ascii_lowercase().to_string() + c.as_str())
        .unwrap_or_default()
}

fn status_name(s: GpuIdentityStatus) -> String {
    camel(s)
}

fn opt_u64(v: &Value) -> Option<u64> {
    v.as_u64()
}

fn opt_str(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

#[test]
fn every_linux_fixture_matches_its_expectation() {
    let all = fixtures();
    assert!(
        all.len() >= 12,
        "expected the full fixture set, found {}",
        all.len()
    );
    for root in all {
        let name = root.file_name().unwrap().to_string_lossy().into_owned();
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(root.join("expected.json")).unwrap()).unwrap();

        let det = linux::detect_at(
            &root,
            Err(VulkanStatus::Unavailable("fixture: no Vulkan".to_owned())),
        );
        let skipped = linux::scan_sysfs(&root).skipped.len() as u64;
        let rep = report::from_linux(det);

        assert_eq!(
            status_name(rep.status),
            expected["status"],
            "{name}: status"
        );
        assert_eq!(
            skipped,
            expected["skipped"].as_u64().unwrap(),
            "{name}: skipped cards"
        );

        let want = expected["gpus"].as_array().unwrap();
        assert_eq!(rep.gpus.len(), want.len(), "{name}: GPU count");
        for (gpu, w) in rep.gpus.iter().zip(want) {
            let id = &gpu.identity;
            assert_eq!(
                u64::from(id.pci_vendor_id),
                w["vendorId"].as_u64().unwrap(),
                "{name}: vendor"
            );
            assert_eq!(
                u64::from(id.pci_device_id),
                w["deviceId"].as_u64().unwrap(),
                "{name}: device"
            );
            assert_eq!(id.model_name, w["name"].as_str().unwrap(), "{name}: name");
            assert_eq!(
                camel(id.class.architecture),
                w["architecture"],
                "{name}: architecture"
            );
            assert_eq!(
                camel(id.class.confidence),
                w["confidence"],
                "{name}: confidence"
            );
            assert_eq!(gpu.pci_bus_id, opt_str(&w["pciBusId"]), "{name}: bus id");
            assert_eq!(gpu.driver_name, opt_str(&w["driver"]), "{name}: driver");
            assert_eq!(
                gpu.driver_version,
                opt_str(&w["driverVersion"]),
                "{name}: driver version"
            );
            assert_eq!(
                gpu.memory.dedicated_vram_bytes,
                opt_u64(&w["dedicatedVramBytes"]),
                "{name}: VRAM"
            );
            assert_eq!(
                gpu.memory.shared_system_memory_bytes,
                opt_u64(&w["sharedSystemMemoryBytes"]),
                "{name}: shared memory"
            );
            assert_eq!(
                gpu.memory.used_bytes,
                opt_u64(&w["usedBytes"]),
                "{name}: used"
            );
            assert_eq!(
                camel(gpu.memory.source),
                w["memorySource"],
                "{name}: memory source"
            );
            assert_eq!(camel(gpu.gpu_kind), w["gpuKind"], "{name}: kind");
            assert_eq!(
                camel(gpu.detection_status),
                w["detectionStatus"],
                "{name}: status"
            );
            assert!(
                gpu.is_real_gpu(),
                "{name}: a software adapter leaked into gpus"
            );
        }
    }
}

#[test]
fn missing_root_is_unavailable_not_a_panic() {
    let det = linux::detect_at(
        Path::new("/definitely/not/a/dxnkel/root"),
        Err(VulkanStatus::NotBuilt),
    );
    assert!(!det.drm_present);
    let rep = report::from_linux(det);
    assert_eq!(rep.status, GpuIdentityStatus::DetectionUnavailable);
    assert!(rep.gpus.is_empty());
    assert!(rep.reason.is_some());
}

#[test]
fn software_fixture_keeps_virtio_as_a_classified_software_adapter() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/linux/software-adapter");
    let det = linux::detect_at(&root, Err(VulkanStatus::NotBuilt));
    // Recognisable for diagnostics, excluded from the GPU list.
    assert_eq!(det.adapters.len(), 1);
    assert!(!det.adapters[0].is_real_gpu());
    assert_eq!(det.adapters[0].driver_name.as_deref(), Some("virtio_gpu"));
    assert!(
        det.notes
            .iter()
            .any(|n| n.contains("no PCI vendor/device id"))
    );
}
