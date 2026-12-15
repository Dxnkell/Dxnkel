//! The GPU identity report shared by the launcher's `gpu_identity` command and
//! the `dxnkel-gpu-probe` CLI (Phase 4.4 contract, extended in Phase 4.5).
//!
//! Four distinct states, so an error or an empty result is never presented as
//! a successful detection:
//!
//! - `available`: at least one real GPU; `gpus` lists them.
//! - `noHardwareFound`: detection ran but found no real GPU (only software or
//!   virtual adapters, or nothing at all).
//! - `detectionError`: detection failed; `reason` says how.
//! - `detectionUnavailable`: this platform has no detection source.
//!
//! `gpus` never contains software adapters; `notes` explains anything that was
//! skipped. Fields added after Phase 4.4 default on deserialization.

use crate::detect::{GpuDeviceInfo, real_gpus};

/// The outcome of a detection attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum GpuIdentityStatus {
    Available,
    NoHardwareFound,
    DetectionError,
    DetectionUnavailable,
}

/// The report: status, real GPUs, and an explanation when there are none.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct GpuIdentityReport {
    pub status: GpuIdentityStatus,
    pub gpus: Vec<GpuDeviceInfo>,
    pub reason: Option<String>,
    /// `windows`, `linux`, … — the platform that produced the report.
    #[cfg_attr(feature = "serde", serde(default))]
    pub platform: String,
    /// Diagnostics: skipped cards, duplicate Vulkan devices, Vulkan status.
    #[cfg_attr(feature = "serde", serde(default))]
    pub notes: Vec<String>,
}

impl GpuIdentityReport {
    fn new(status: GpuIdentityStatus, gpus: Vec<GpuDeviceInfo>, reason: Option<String>) -> Self {
        Self {
            status,
            gpus,
            reason,
            platform: std::env::consts::OS.to_owned(),
            notes: Vec::new(),
        }
    }

    /// Real GPUs were found. An empty list is reported as
    /// [`GpuIdentityStatus::NoHardwareFound`] instead.
    #[must_use]
    pub fn available(gpus: Vec<GpuDeviceInfo>) -> Self {
        if gpus.is_empty() {
            Self::no_hardware()
        } else {
            Self::new(GpuIdentityStatus::Available, gpus, None)
        }
    }

    #[must_use]
    pub fn no_hardware() -> Self {
        Self::new(GpuIdentityStatus::NoHardwareFound, Vec::new(), None)
    }

    #[must_use]
    pub fn error(reason: impl Into<String>) -> Self {
        Self::new(
            GpuIdentityStatus::DetectionError,
            Vec::new(),
            Some(reason.into()),
        )
    }

    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::new(
            GpuIdentityStatus::DetectionUnavailable,
            Vec::new(),
            Some(reason.into()),
        )
    }

    #[must_use]
    pub fn with_notes(mut self, notes: Vec<String>) -> Self {
        self.notes = notes;
        self
    }
}

/// Turn a Linux detection into a report. Pure.
#[must_use]
pub fn from_linux(det: crate::detect::linux::LinuxDetection) -> GpuIdentityReport {
    use crate::detect::linux::VulkanStatus;
    let mut notes = det.notes;
    notes.push(match &det.vulkan {
        VulkanStatus::Available(n) => format!("Vulkan: {n} physical device(s)"),
        VulkanStatus::Unavailable(why) => format!("Vulkan unavailable: {why}"),
        VulkanStatus::NotBuilt => "Vulkan: not built into this binary".to_owned(),
    });
    if !det.drm_present {
        notes.push("/sys/class/drm is not available".to_owned());
    }
    let vulkan_ok = matches!(det.vulkan, VulkanStatus::Available(_));
    let report = if !det.drm_present && !vulkan_ok {
        GpuIdentityReport::unavailable("Neither /sys/class/drm nor Vulkan is available")
    } else {
        GpuIdentityReport::available(real_gpus(det.adapters))
    };
    let mut report = report.with_notes(notes);
    report.platform = "linux".to_owned();
    report
}

/// Detect the GPUs of this machine and report them.
#[must_use]
pub fn detect_report() -> GpuIdentityReport {
    #[cfg(windows)]
    {
        match crate::detect::dxgi::detect_real_gpus() {
            Ok(gpus) => GpuIdentityReport::available(gpus),
            Err(error) => {
                GpuIdentityReport::error(format!("DXGI adapter enumeration failed: {error}"))
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        from_linux(crate::detect::linux::detect())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        GpuIdentityReport::unavailable("GPU identity detection is not implemented on this platform")
    }
}
