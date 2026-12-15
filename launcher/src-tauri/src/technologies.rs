//! `gpu_technologies` Tauri command (DXNKEL Phase 4.8).
//!
//! Exposes the read-only technology registry (`dxnkel-gpu-identity::registry`)
//! to the launcher UI. It runs the same detection as the `gpu_identity`
//! command and joins the technology matrix to the first real GPU, so every row
//! carries that card's honest, model-derived eligibility. When detection found
//! no GPU, the matrix is still returned with its per-card rows deferred
//! (`unknown`) rather than guessed — an unsupported feature is never presented
//! as available.
//!
//! This command adds nothing to the support model: eligibility is read straight
//! from the crate's [`Capabilities`], so the panel can never disagree with the
//! runtime.

use dxnkel_gpu_identity::registry::{self, TechnologyView};
use dxnkel_gpu_identity::report::{self, GpuIdentityStatus};

/// The payload for the launcher's Technologies panel: the matrix joined to the
/// detected GPU (if any), plus that GPU's model name for context.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechnologiesReport {
    /// The detected GPU the rows were joined to, or `null` when none was found.
    pub gpu_model: Option<String>,
    pub views: Vec<TechnologyView>,
}

impl TechnologiesReport {
    /// Build the report from the current platform's detection.
    #[must_use]
    pub fn detect() -> Self {
        Self::from_report(report::detect_report())
    }

    /// Join the matrix to the first real GPU of a report, or defer per-card
    /// rows when the report has none. Pure, so it is unit-tested below.
    #[must_use]
    pub fn from_report(report: report::GpuIdentityReport) -> Self {
        match report.status {
            GpuIdentityStatus::Available => match report.gpus.first() {
                Some(gpu) => Self {
                    gpu_model: Some(gpu.identity.model_name.clone()),
                    views: registry::views_for(&gpu.identity),
                },
                None => Self {
                    gpu_model: None,
                    views: registry::views_matrix(),
                },
            },
            _ => Self {
                gpu_model: None,
                views: registry::views_matrix(),
            },
        }
    }
}

/// Produce the technology report for the launcher.
#[must_use]
pub fn report() -> TechnologiesReport {
    TechnologiesReport::detect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dxnkel_gpu_identity::detect::{RawAdapter, classify_all, real_gpus};
    use dxnkel_gpu_identity::report::GpuIdentityReport;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn amd_adapter() -> RawAdapter {
        RawAdapter {
            vendor_id: 0x1002,
            device_id: 0x73BF,
            name: "AMD Radeon RX 6800 XT".to_owned(),
            dedicated_video_memory: 16 * GIB,
            shared_system_memory: 16 * GIB,
            is_software: false,
            driver_version_raw: None,
            dx12_feature_level_raw: Some(0xc200),
            raytracing_tier_raw: Some(11),
        }
    }

    #[test]
    fn available_report_joins_the_first_gpu() {
        let gpus = real_gpus(classify_all(&[amd_adapter()]));
        let report = TechnologiesReport::from_report(GpuIdentityReport::available(gpus));
        assert_eq!(report.gpu_model.as_deref(), Some("AMD Radeon RX 6800 XT"));
        assert_eq!(report.views.len(), registry::REGISTRY.len());
        // The RX 6800 XT is a real AMD card: FSR upscaling is eligible, DLSS FG
        // is not (not an NVIDIA GPU). The command invents no support logic.
        let fsr = report
            .views
            .iter()
            .find(|v| v.id == "fsr-upscaling")
            .unwrap();
        assert_eq!(fsr.eligibility, registry::Eligibility::Eligible);
        let dlss = report
            .views
            .iter()
            .find(|v| v.id == "dlss-frame-generation")
            .unwrap();
        assert!(matches!(
            dlss.eligibility,
            registry::Eligibility::NotEligible(_)
        ));
    }

    #[test]
    fn no_gpu_defers_per_card_rows_instead_of_guessing() {
        for report in [
            GpuIdentityReport::no_hardware(),
            GpuIdentityReport::unavailable("no detection source"),
            GpuIdentityReport::error("DXGI failed"),
        ] {
            let r = TechnologiesReport::from_report(report);
            assert!(r.gpu_model.is_none());
            assert_eq!(r.views.len(), registry::REGISTRY.len());
            let fsr = r.views.iter().find(|v| v.id == "fsr-upscaling").unwrap();
            assert_eq!(fsr.eligibility, registry::Eligibility::Unknown);
        }
    }

    #[test]
    fn serializes_camel_case_for_the_launcher() {
        let r = TechnologiesReport::from_report(GpuIdentityReport::no_hardware());
        let json = serde_json::to_value(&r).unwrap();
        assert!(json["gpuModel"].is_null());
        assert!(
            json["views"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v["perCard"].is_boolean())
        );
    }
}
