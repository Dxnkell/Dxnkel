//! Technology registry (DXNKEL Phase 4.8): a read-only, data-only encoding of
//! the NVIDIA / AMD / Intel technology matrix, joined to the honest
//! [`Capabilities`](crate::Capabilities) model so the launcher can show, for a
//! detected GPU, only the rows that card is actually eligible for.
//!
//! What this module is, and is not:
//!
//! - It is **static data**: a fixed list of [`TechEntry`] describing each
//!   technology, its vendor, the latest *officially verified* SDK string, the
//!   hardware it needs, and its [`IntegrationStatus`] / [`BenchmarkStatus`] in
//!   DXNKEL today. No version, API or status here is invented; every value
//!   mirrors the audited runtime code or an official vendor source.
//! - It **never** turns an unsupported feature into something selectable. A
//!   per-card verdict is produced only by reading the model layer's existing
//!   [`Support`](crate::Support) for the feature; the registry adds no new
//!   support logic of its own, so it can never disagree with the runtime.
//! - Rows that are not a per-card, user-facing toggle (Reflex, neural-rendering
//!   research tech, developer tools, driver-level features) carry no capability
//!   gate and report [`Eligibility::Informational`]: shown for transparency,
//!   never offered as a switch.
//!
//! The benchmark column is [`BenchmarkStatus::NotRun`] for every runtime
//! feature: real measurement needs physical hardware, a game and the
//! user-provided SDK DLLs, none of which exist in CI or this model layer.

use crate::{Capabilities, GpuIdentity, Support, Vendor};

/// How complete a technology's integration is in DXNKEL. The variants are
/// exactly the statuses the technology matrix is allowed to use; nothing else
/// may be reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum IntegrationStatus {
    /// Integrated and verified by a real test (detection/classification only;
    /// never claimed for a runtime feature that was not benchmarked).
    IntegratedAndVerified,
    /// The code is wired to a real runtime entry point and compiles in CI, but
    /// it was not run or measured here.
    IntegratedNotBenchmarked,
    /// Present but incomplete, experimental, or off by default.
    PartiallyImplemented,
    /// Officially available from the vendor, but not integrated into DXNKEL
    /// (for example engine/asset-time tech that cannot run through the
    /// injected present path).
    AvailableNotIntegrated,
    /// A specific capability whose availability in DXNKEL still needs
    /// investigation before any claim is made.
    ResearchRequired,
    /// Not usable in DXNKEL's model (for example a driver-level feature outside
    /// the application).
    Unsupported,
    /// Announced or expected but not yet released by the vendor.
    NotPubliclyAvailable,
}

impl IntegrationStatus {
    /// The exact matrix string for this status.
    #[must_use]
    pub const fn as_matrix_str(self) -> &'static str {
        match self {
            IntegrationStatus::IntegratedAndVerified => "INTEGRATED AND VERIFIED",
            IntegrationStatus::IntegratedNotBenchmarked => "INTEGRATED, NOT BENCHMARKED",
            IntegrationStatus::PartiallyImplemented => "PARTIALLY IMPLEMENTED",
            IntegrationStatus::AvailableNotIntegrated => "AVAILABLE, NOT INTEGRATED",
            IntegrationStatus::ResearchRequired => "RESEARCH REQUIRED",
            IntegrationStatus::Unsupported => "UNSUPPORTED",
            IntegrationStatus::NotPubliclyAvailable => "NOT PUBLICLY AVAILABLE",
        }
    }
}

/// Whether a technology was benchmarked, and the only reason it was not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum BenchmarkStatus {
    /// Measured and verified (used only for the detection/classification rows).
    Verified,
    /// Not benchmarked: a physical GPU, a game and the SDK DLLs are required,
    /// and none are present here.
    NotRun,
    /// Benchmarking does not apply (the row is not a runtime feature).
    NotApplicable,
}

impl BenchmarkStatus {
    /// The exact matrix string for this benchmark status.
    #[must_use]
    pub const fn as_matrix_str(self) -> &'static str {
        match self {
            BenchmarkStatus::Verified => "VERIFIED",
            BenchmarkStatus::NotRun => "NOT RUN — REAL HARDWARE REQUIRED",
            BenchmarkStatus::NotApplicable => "N/A",
        }
    }
}

/// A selector for one field of [`Capabilities`], so an entry can point at the
/// model layer's existing per-feature [`Support`] without duplicating any
/// support logic. Entries that are not a per-card toggle use `None` instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum CapabilityKey {
    FsrUpscaling,
    FsrFrameGeneration,
    DlssFrameGeneration,
    DlssMultiFrameGeneration,
    DlssNeuralRendering,
    XessUpscaling,
    XessFrameGeneration,
    RayTracing,
}

impl CapabilityKey {
    /// Borrow the matching field out of a [`Capabilities`]. This is the only
    /// place the registry reads support from, so a card's verdict is always the
    /// runtime model's verdict.
    #[must_use]
    pub fn support(self, caps: &Capabilities) -> &Support {
        match self {
            CapabilityKey::FsrUpscaling => &caps.fsr_upscaling,
            CapabilityKey::FsrFrameGeneration => &caps.fsr_frame_generation,
            CapabilityKey::DlssFrameGeneration => &caps.dlss_frame_generation,
            CapabilityKey::DlssMultiFrameGeneration => &caps.dlss_multi_frame_generation,
            CapabilityKey::DlssNeuralRendering => &caps.dlss_neural_rendering,
            CapabilityKey::XessUpscaling => &caps.xess_upscaling,
            CapabilityKey::XessFrameGeneration => &caps.xess_frame_generation,
            CapabilityKey::RayTracing => &caps.ray_tracing,
        }
    }
}

/// One technology's fixed description. All fields are `'static` data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TechEntry {
    /// A stable, machine-readable slug (used by the launcher and tests).
    pub id: &'static str,
    /// Human-readable technology name.
    pub name: &'static str,
    pub vendor: Vendor,
    /// The latest officially verified SDK / version string for this technology.
    pub latest_sdk: &'static str,
    /// The hardware the technology needs, in short form.
    pub hardware: &'static str,
    pub integration: IntegrationStatus,
    pub benchmark: BenchmarkStatus,
    /// The model-layer capability that gates this technology on a given card,
    /// or `None` for an informational row (no per-card toggle).
    pub capability: Option<CapabilityKey>,
    /// A short, honest note (experimental, driver-level, engine-time, …).
    pub note: &'static str,
}

/// A detected card's verdict for one technology, derived only from the model
/// layer's [`Support`]. The registry invents no support logic of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(rename_all = "camelCase", tag = "kind", content = "reason")
)]
pub enum Eligibility {
    /// The card supports this as a hardware/vendor fact.
    Eligible,
    /// Hardware-eligible, but real availability needs an SDK, driver or DLL the
    /// runtime confirms. The string is the model layer's own reason.
    RuntimeGated(String),
    /// Not available on this card; the string is the model layer's reason.
    NotEligible(String),
    /// Could not be determined (an unrecognised GPU).
    Unknown,
    /// This row is not a per-card toggle (shown for transparency only).
    Informational,
}

impl TechEntry {
    /// The card-specific verdict for this technology, read straight from the
    /// GPU's [`Capabilities`]. An informational row (no capability gate) is
    /// always [`Eligibility::Informational`], whatever the card is.
    #[must_use]
    pub fn eligibility(&self, gpu: &GpuIdentity) -> Eligibility {
        let Some(key) = self.capability else {
            return Eligibility::Informational;
        };
        match key.support(&gpu.capabilities) {
            Support::Supported => Eligibility::Eligible,
            Support::NeedsRuntimeCheck(why) => Eligibility::RuntimeGated(why.to_string()),
            Support::Unsupported(why) => Eligibility::NotEligible(why.to_string()),
            Support::Unknown => Eligibility::Unknown,
        }
    }
}

/// The full technology matrix as static data, in matrix order. Verified against
/// the DXNKEL runtime code audit and official vendor SDK sources (2026-12).
pub const REGISTRY: &[TechEntry] = &[
    TechEntry {
        id: "dlss-sr",
        name: "DLSS Super Resolution (4.x)",
        vendor: Vendor::Nvidia,
        latest_sdk: "DLSS 4.5 / Streamline 2.14.16 (user DLL)",
        hardware: "GeForce RTX",
        integration: IntegrationStatus::IntegratedNotBenchmarked,
        benchmark: BenchmarkStatus::NotRun,
        // No dedicated DLSS-SR capability field in the model layer; shown as an
        // informational row rather than inventing a gate.
        capability: None,
        note: "dlss.rs: replaces the title's FidelityFX upscaler with the card's newest DLSS.",
    },
    TechEntry {
        id: "dlss-ray-reconstruction",
        name: "DLSS Ray Reconstruction (DLSS-NR)",
        vendor: Vendor::Nvidia,
        latest_sdk: "DLSS 4.5 (user DLL)",
        hardware: "GeForce RTX 50",
        integration: IntegrationStatus::PartiallyImplemented,
        benchmark: BenchmarkStatus::NotRun,
        capability: Some(CapabilityKey::DlssNeuralRendering),
        note: "dlss/nr.rs: experimental, off by default; needs a signed nvngx_dlssnr.dll.",
    },
    TechEntry {
        id: "dlss-frame-generation",
        name: "DLSS Frame Generation (single)",
        vendor: Vendor::Nvidia,
        latest_sdk: "Streamline 2.14.16",
        hardware: "GeForce RTX 40+",
        integration: IntegrationStatus::IntegratedNotBenchmarked,
        benchmark: BenchmarkStatus::NotRun,
        capability: Some(CapabilityKey::DlssFrameGeneration),
        note: "dlssfg.rs + streamline.rs: Streamline frame generation, Reflex included.",
    },
    TechEntry {
        id: "dlss-multi-frame-generation",
        name: "DLSS Multi Frame Generation (2x–4x)",
        vendor: Vendor::Nvidia,
        latest_sdk: "Streamline 2.14.16 / DLSS 4.x",
        hardware: "GeForce RTX 50",
        integration: IntegrationStatus::PartiallyImplemented,
        benchmark: BenchmarkStatus::NotRun,
        capability: Some(CapabilityKey::DlssMultiFrameGeneration),
        note: "Up to 4x offered; the real factor depends on the DLL and hardware.",
    },
    TechEntry {
        id: "dlss45-dynamic-mfg",
        name: "DLSS 4.5 Dynamic MFG (dedicated path)",
        vendor: Vendor::Nvidia,
        latest_sdk: "DLSS 4.5 SDK",
        hardware: "GeForce RTX 50",
        integration: IntegrationStatus::ResearchRequired,
        benchmark: BenchmarkStatus::NotRun,
        capability: None,
        note: "The 4.5-specific dynamic MFG path is not verified against the runtime yet.",
    },
    TechEntry {
        id: "reflex",
        name: "NVIDIA Reflex",
        vendor: Vendor::Nvidia,
        latest_sdk: "Reflex SDK / Streamline",
        hardware: "GeForce",
        integration: IntegrationStatus::IntegratedNotBenchmarked,
        benchmark: BenchmarkStatus::NotRun,
        capability: None,
        note: "reflex.rs: low-latency; a latency feature, not a per-card toggle here.",
    },
    TechEntry {
        id: "reflex2-frame-warp",
        name: "NVIDIA Reflex 2 Frame Warp",
        vendor: Vendor::Nvidia,
        latest_sdk: "NGX nvngx_latewarp.dll (feature 15)",
        hardware: "GeForce RTX",
        integration: IntegrationStatus::PartiallyImplemented,
        benchmark: BenchmarkStatus::NotRun,
        capability: None,
        note: "framewarp.rs: experimental, off by default.",
    },
    TechEntry {
        id: "rtx-neural-texture-compression",
        name: "RTX Neural Texture Compression",
        vendor: Vendor::Nvidia,
        latest_sdk: "NTC 0.10 Beta (RTX Kit 2026.3)",
        hardware: "RTX Tensor",
        integration: IntegrationStatus::AvailableNotIntegrated,
        benchmark: BenchmarkStatus::NotApplicable,
        capability: None,
        note: "Asset/engine-time tech; cannot run through the injected present path.",
    },
    TechEntry {
        id: "rtx-mega-geometry",
        name: "RTX Mega Geometry 2.0",
        vendor: Vendor::Nvidia,
        latest_sdk: "RTX Kit 2026.3",
        hardware: "GeForce RTX",
        integration: IntegrationStatus::AvailableNotIntegrated,
        benchmark: BenchmarkStatus::NotApplicable,
        capability: None,
        note: "Engine BVH integration; outside the compatibility layer's scope.",
    },
    TechEntry {
        id: "rtx-neural-shaders",
        name: "RTX Neural Shaders (RTXNS)",
        vendor: Vendor::Nvidia,
        latest_sdk: "RTX Kit (Slang + Vulkan Cooperative Vectors)",
        hardware: "GeForce RTX",
        integration: IntegrationStatus::AvailableNotIntegrated,
        benchmark: BenchmarkStatus::NotApplicable,
        capability: None,
        note: "Engine-time shader integration.",
    },
    TechEntry {
        id: "rtx-neural-materials",
        name: "RTX Neural Materials",
        vendor: Vendor::Nvidia,
        latest_sdk: "—",
        hardware: "GeForce RTX",
        integration: IntegrationStatus::NotPubliclyAvailable,
        benchmark: BenchmarkStatus::NotApplicable,
        capability: None,
        note: "Not yet part of RTX Kit.",
    },
    TechEntry {
        id: "cuda-optix-nsight",
        name: "CUDA / OptiX / Nsight",
        vendor: Vendor::Nvidia,
        latest_sdk: "current",
        hardware: "—",
        integration: IntegrationStatus::AvailableNotIntegrated,
        benchmark: BenchmarkStatus::NotApplicable,
        capability: None,
        note: "Compute / profiling tooling; unrelated to the present path.",
    },
    TechEntry {
        id: "fsr-upscaling",
        name: "FSR Upscaling (card's newest)",
        vendor: Vendor::Amd,
        latest_sdk: "FSR SDK 2.4.0 (user DLL)",
        hardware: "any D3D12 GPU (FSR4 = RDNA 4)",
        integration: IntegrationStatus::IntegratedNotBenchmarked,
        benchmark: BenchmarkStatus::NotRun,
        capability: Some(CapabilityKey::FsrUpscaling),
        note: "fsr.rs / ffx.rs: function-pointer loader, nothing bundled (LARP_FSR_PATH).",
    },
    TechEntry {
        id: "fsr-frame-generation",
        name: "FSR Frame Generation (4.0.2 / 3.1 fallback)",
        vendor: Vendor::Amd,
        latest_sdk: "FSR SDK 2.4.0",
        hardware: "any D3D12 GPU",
        integration: IntegrationStatus::IntegratedNotBenchmarked,
        benchmark: BenchmarkStatus::NotRun,
        capability: Some(CapabilityKey::FsrFrameGeneration),
        note: "fsrfg.rs: the card's newest FSR FG, else FSR 3.1.",
    },
    TechEntry {
        id: "fsr-ray-regeneration",
        name: "FSR Ray Regeneration 1.2.1",
        vendor: Vendor::Amd,
        latest_sdk: "FSR SDK 2.4.0",
        hardware: "RDNA 4",
        integration: IntegrationStatus::ResearchRequired,
        benchmark: BenchmarkStatus::NotRun,
        capability: None,
        note: "Not yet verified as wired in the runtime.",
    },
    TechEntry {
        id: "amd-afmf",
        name: "AMD Fluid Motion Frames (AFMF)",
        vendor: Vendor::Amd,
        latest_sdk: "Adrenalin driver",
        hardware: "RDNA",
        integration: IntegrationStatus::Unsupported,
        benchmark: BenchmarkStatus::NotApplicable,
        capability: None,
        note: "Driver-level, outside the application; a different API from SDK FSR FG.",
    },
    TechEntry {
        id: "fidelityfx-effects",
        name: "FidelityFX effects (denoiser, caustics, RT)",
        vendor: Vendor::Amd,
        latest_sdk: "FidelityFX SDK 2.x",
        hardware: "—",
        integration: IntegrationStatus::AvailableNotIntegrated,
        benchmark: BenchmarkStatus::NotApplicable,
        capability: None,
        note: "Engine-time effects; not part of the upscale/FG path.",
    },
    TechEntry {
        id: "rocm-hip",
        name: "ROCm / HIP / Radeon GPU Profiler",
        vendor: Vendor::Amd,
        latest_sdk: "current",
        hardware: "—",
        integration: IntegrationStatus::AvailableNotIntegrated,
        benchmark: BenchmarkStatus::NotApplicable,
        capability: None,
        note: "Development tooling.",
    },
    TechEntry {
        id: "xess-sr",
        name: "XeSS Super Resolution",
        vendor: Vendor::Intel,
        latest_sdk: "XeSS SDK 3.0.2 (user DLL)",
        hardware: "cross-vendor (SM 6.4; Arc best)",
        integration: IntegrationStatus::IntegratedNotBenchmarked,
        benchmark: BenchmarkStatus::NotRun,
        capability: Some(CapabilityKey::XessUpscaling),
        note: "xess.rs: XMX on Arc, DP4a elsewhere (LARP_XESS_PATH).",
    },
    TechEntry {
        id: "xess-frame-generation",
        name: "XeSS Frame Generation (2x–4x)",
        vendor: Vendor::Intel,
        latest_sdk: "XeSS SDK 3.0.2",
        hardware: "Arc (cross-vendor FG)",
        integration: IntegrationStatus::IntegratedNotBenchmarked,
        benchmark: BenchmarkStatus::NotRun,
        capability: Some(CapabilityKey::XessFrameGeneration),
        note: "xefg.rs: needs libxess_fg.dll and libxell.dll.",
    },
    TechEntry {
        id: "xell",
        name: "Xe Low Latency (XeLL)",
        vendor: Vendor::Intel,
        latest_sdk: "XeLL 1.3.2.10",
        hardware: "cross-vendor",
        integration: IntegrationStatus::IntegratedNotBenchmarked,
        benchmark: BenchmarkStatus::NotRun,
        capability: None,
        note: "Enabled via xefg; a latency feature, not a per-card toggle here.",
    },
    TechEntry {
        id: "dxr-detection",
        name: "Hardware ray tracing (DXR 1.1) detection",
        vendor: Vendor::Unknown,
        latest_sdk: "—",
        hardware: "DXR 1.1",
        integration: IntegrationStatus::IntegratedAndVerified,
        benchmark: BenchmarkStatus::Verified,
        capability: Some(CapabilityKey::RayTracing),
        note: "Detection and classification are verified in CI (Linux fixtures + unit tests).",
    },
    TechEntry {
        id: "capability-detection",
        name: "Unified capability detection (dxnkel-gpu-identity)",
        vendor: Vendor::Unknown,
        latest_sdk: "—",
        hardware: "—",
        integration: IntegrationStatus::IntegratedAndVerified,
        benchmark: BenchmarkStatus::Verified,
        capability: None,
        note: "This crate: vendor/architecture/capability classification, verified in CI.",
    },
];

/// Look up one entry by its stable [`TechEntry::id`].
#[must_use]
pub fn entry(id: &str) -> Option<&'static TechEntry> {
    REGISTRY.iter().find(|e| e.id == id)
}

/// A single technology row joined to a detected GPU's verdict, ready for the
/// launcher or the CLI. Pure data.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct TechnologyView {
    pub id: String,
    pub name: String,
    pub vendor: Vendor,
    pub latest_sdk: String,
    pub hardware: String,
    pub integration: IntegrationStatus,
    pub benchmark: BenchmarkStatus,
    /// `true` when the technology is a real per-card toggle (has a capability
    /// gate); `false` for an informational row.
    pub per_card: bool,
    pub eligibility: Eligibility,
    pub note: String,
}

impl TechnologyView {
    fn from_entry(e: &TechEntry, gpu: &GpuIdentity) -> Self {
        Self {
            id: e.id.to_owned(),
            name: e.name.to_owned(),
            vendor: e.vendor,
            latest_sdk: e.latest_sdk.to_owned(),
            hardware: e.hardware.to_owned(),
            integration: e.integration,
            benchmark: e.benchmark,
            per_card: e.capability.is_some(),
            eligibility: e.eligibility(gpu),
            note: e.note.to_owned(),
        }
    }
}

/// The whole registry joined to one detected GPU. The matrix order is kept, so
/// the launcher shows every technology with that card's honest verdict.
#[must_use]
pub fn views_for(gpu: &GpuIdentity) -> Vec<TechnologyView> {
    REGISTRY
        .iter()
        .map(|e| TechnologyView::from_entry(e, gpu))
        .collect()
}

/// The registry with no GPU to join against (detection found none, or has not
/// run). The matrix columns are still shown; a per-card row reports
/// [`Eligibility::Unknown`] rather than a guessed verdict, so nothing is
/// presented as unsupported when the truth is simply "no card detected".
#[must_use]
pub fn views_matrix() -> Vec<TechnologyView> {
    REGISTRY
        .iter()
        .map(|e| TechnologyView {
            id: e.id.to_owned(),
            name: e.name.to_owned(),
            vendor: e.vendor,
            latest_sdk: e.latest_sdk.to_owned(),
            hardware: e.hardware.to_owned(),
            integration: e.integration,
            benchmark: e.benchmark,
            per_card: e.capability.is_some(),
            eligibility: if e.capability.is_some() {
                Eligibility::Unknown
            } else {
                Eligibility::Informational
            },
            note: e.note.to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Architecture;

    fn rtx_5080() -> GpuIdentity {
        GpuIdentity::classify(0x10de, 0x2c02, "NVIDIA GeForce RTX 5080")
    }
    fn rtx_3070() -> GpuIdentity {
        GpuIdentity::classify(0x10de, 0x2484, "NVIDIA GeForce RTX 3070")
    }
    fn rx_6800_xt() -> GpuIdentity {
        GpuIdentity::classify(0x1002, 0x73BF, "AMD Radeon RX 6800 XT")
    }
    fn arc_a770() -> GpuIdentity {
        GpuIdentity::classify(0x8086, 0x56A0, "Intel(R) Arc(TM) A770 Graphics")
    }
    fn unknown() -> GpuIdentity {
        GpuIdentity::classify(0x1234, 0x5678, "Mystery Accelerator 9000")
    }

    #[test]
    fn ids_are_unique_and_nonempty() {
        let mut ids: Vec<&str> = REGISTRY.iter().map(|e| e.id).collect();
        let n = ids.len();
        assert!(n >= 20, "the matrix should encode every row");
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "a technology id is duplicated");
        for e in REGISTRY {
            assert!(!e.id.is_empty() && !e.name.is_empty(), "empty id or name");
            assert!(!e.latest_sdk.is_empty() && !e.hardware.is_empty());
        }
    }

    #[test]
    fn entry_lookup_round_trips() {
        for e in REGISTRY {
            assert_eq!(entry(e.id).map(|x| x.id), Some(e.id));
        }
        assert!(entry("no-such-technology").is_none());
    }

    #[test]
    fn every_capability_key_is_backed_by_a_real_field() {
        // If a key is present, it must read an existing Capabilities field.
        let gpu = rtx_5080();
        for e in REGISTRY {
            if let Some(k) = e.capability {
                // `support` is exhaustive over the enum, so this just proves the
                // join never panics and returns a real Support.
                let _ = k.support(&gpu.capabilities);
            }
        }
    }

    #[test]
    fn informational_rows_never_claim_per_card_eligibility() {
        let gpu = rtx_5080();
        for e in REGISTRY {
            if e.capability.is_none() {
                assert_eq!(
                    e.eligibility(&gpu),
                    Eligibility::Informational,
                    "{} must be informational",
                    e.id
                );
            }
        }
    }

    #[test]
    fn eligibility_mirrors_the_model_layer_verdict() {
        // Every per-card view's eligibility is exactly the model's Support for
        // that field — the registry must add no support logic of its own.
        for gpu in [rtx_5080(), rtx_3070(), rx_6800_xt(), arc_a770(), unknown()] {
            for e in REGISTRY {
                let Some(k) = e.capability else { continue };
                let expected = match k.support(&gpu.capabilities) {
                    Support::Supported => Eligibility::Eligible,
                    Support::NeedsRuntimeCheck(w) => Eligibility::RuntimeGated(w.to_string()),
                    Support::Unsupported(w) => Eligibility::NotEligible(w.to_string()),
                    Support::Unknown => Eligibility::Unknown,
                };
                assert_eq!(
                    e.eligibility(&gpu),
                    expected,
                    "{} on {}",
                    e.id,
                    gpu.model_name
                );
            }
        }
    }

    #[test]
    fn no_runtime_feature_is_marked_benchmarked() {
        // Only the two detection/classification rows may be VERIFIED; every
        // feature that needs real hardware must be NOT RUN, never fabricated.
        for e in REGISTRY {
            if e.benchmark == BenchmarkStatus::Verified {
                assert_eq!(
                    e.integration,
                    IntegrationStatus::IntegratedAndVerified,
                    "{} claims a benchmark without verified integration",
                    e.id
                );
                assert!(
                    e.capability == Some(CapabilityKey::RayTracing) || e.capability.is_none(),
                    "{} is a runtime feature but marked benchmarked",
                    e.id
                );
            }
        }
    }

    #[test]
    fn dlss_rows_are_never_eligible_without_the_runtime() {
        // DLSS FG / MFG / NR must never read as plain Eligible from the model
        // layer: they are SDK/driver/DLL gated, so at most RuntimeGated.
        let bw = rtx_5080();
        for id in [
            "dlss-frame-generation",
            "dlss-multi-frame-generation",
            "dlss-ray-reconstruction",
        ] {
            let e = entry(id).unwrap();
            assert!(
                !matches!(e.eligibility(&bw), Eligibility::Eligible),
                "{id} must not be plainly Eligible"
            );
        }
        // On an RTX 30 (Ampere) all three are NotEligible.
        let amp = rtx_3070();
        assert_eq!(amp.class.architecture, Architecture::Ampere);
        for id in [
            "dlss-frame-generation",
            "dlss-multi-frame-generation",
            "dlss-ray-reconstruction",
        ] {
            assert!(matches!(
                entry(id).unwrap().eligibility(&amp),
                Eligibility::NotEligible(_)
            ));
        }
    }

    #[test]
    fn views_cover_the_whole_matrix_in_order() {
        let gpu = rx_6800_xt();
        let views = views_for(&gpu);
        assert_eq!(views.len(), REGISTRY.len());
        for (v, e) in views.iter().zip(REGISTRY) {
            assert_eq!(v.id, e.id);
            assert_eq!(v.per_card, e.capability.is_some());
        }
        // The RX 6800 XT (RDNA 2) is eligible for FSR upscaling and has RT.
        let fsr = views.iter().find(|v| v.id == "fsr-upscaling").unwrap();
        assert_eq!(fsr.eligibility, Eligibility::Eligible);
        let rt = views.iter().find(|v| v.id == "dxr-detection").unwrap();
        assert_eq!(rt.eligibility, Eligibility::Eligible);
        // It is not eligible for DLSS frame generation (not an NVIDIA card).
        let dlss = views
            .iter()
            .find(|v| v.id == "dlss-frame-generation")
            .unwrap();
        assert!(matches!(dlss.eligibility, Eligibility::NotEligible(_)));
    }

    #[test]
    fn views_matrix_defers_per_card_rows_instead_of_guessing() {
        let views = views_matrix();
        assert_eq!(views.len(), REGISTRY.len());
        for v in &views {
            if v.per_card {
                assert_eq!(v.eligibility, Eligibility::Unknown, "{} should defer", v.id);
            } else {
                assert_eq!(v.eligibility, Eligibility::Informational);
            }
        }
    }

    #[test]
    fn matrix_strings_match_the_allowed_statuses() {
        assert_eq!(
            IntegrationStatus::IntegratedNotBenchmarked.as_matrix_str(),
            "INTEGRATED, NOT BENCHMARKED"
        );
        assert_eq!(
            BenchmarkStatus::NotRun.as_matrix_str(),
            "NOT RUN — REAL HARDWARE REQUIRED"
        );
        assert_eq!(BenchmarkStatus::NotApplicable.as_matrix_str(), "N/A");
    }
}
