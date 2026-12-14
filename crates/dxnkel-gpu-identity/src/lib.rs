//! Central GPU identity model (DXNKEL Phase 4.2): classify a GPU from its PCI
//! vendor id, PCI device id and adapter name into a [`Vendor`], an
//! [`Architecture`] and per-feature [`Capabilities`].
//!
//! This is the **pure model layer only**. It performs no hardware detection and
//! has no operating-system dependency: callers pass the three inputs and get a
//! [`GpuIdentity`] back. Reading real adapters (DXGI on Windows, `/sys` on
//! Linux), the launcher commands and any runtime wiring are later slices and
//! are not part of this crate yet.
//!
//! Rules this layer keeps:
//!
//! - **Hardware facts are separated from software availability.** Vendor and
//!   architecture describe the silicon. A feature whose real availability can
//!   only be known once an SDK, a driver or a DLL is present is
//!   [`Support::NeedsRuntimeCheck`], never [`Support::Supported`].
//! - **No definite software-support claim from a name or a device id alone.**
//!   DLSS Frame Generation, Multi Frame Generation and Neural Rendering are at
//!   most `NeedsRuntimeCheck` here; the runtime (Streamline) has the final say.
//! - **AMD RDNA 2 and RDNA 4 device ids match the runtime's own ranges**
//!   (`larp_shader::emit::rdna2_device` / `rx_9000_device`), mirrored here so
//!   the two never disagree. RDNA 3 has no verified id range in the runtime, so
//!   it is classified from the adapter name only (tentatively), never from
//!   invented device ids.
//! - **NVIDIA generation is a tentative, name-based classification only.** The
//!   PCI device id does not map cleanly to a marketing generation, so the real
//!   DLSS capability is deferred to the runtime.
//! - **An unrecognised GPU stays [`Vendor::Unknown`] / [`Architecture::Unknown`]**
//!   and is given safe, conservative capabilities.

// The model layer below contains no `unsafe`, and `deny` keeps it that way.
// Only the Windows-only `detect::dxgi` FFI module opts back in locally with
// `#[allow(unsafe_code)]`; no other module may.
#![deny(unsafe_code)]

pub mod detect;

use std::borrow::Cow;

/// GPU vendor, by PCI vendor id (or adapter name when the id is unknown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum Vendor {
    Amd,
    Nvidia,
    Intel,
    Unknown,
}

/// GPU architecture family. Only the families this phase targets are named;
/// anything else (older AMD GCN, NVIDIA Pascal, Intel Gen9, …) is
/// [`Architecture::Unknown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum Architecture {
    // AMD
    Rdna2,
    Rdna3,
    Rdna4,
    // NVIDIA
    Turing,
    Ampere,
    Ada,
    Blackwell,
    // Intel
    XeLp,
    XeHpg,
    Xe2,
    Unknown,
}

/// How a classification was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum DetectionConfidence {
    /// The PCI device id matched a verified table.
    Confirmed,
    /// Derived from the adapter-name heuristic.
    Tentative,
    /// Neither id nor name identified it.
    Unknown,
}

/// Whether a single feature is available. A reason accompanies the two
/// conditional states.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum Support {
    /// Available on this GPU as a hardware/vendor fact.
    Supported,
    /// Not available; the reason says why.
    Unsupported(Cow<'static, str>),
    /// The hardware is eligible, but real availability depends on an SDK, a
    /// driver or a DLL that only the runtime can confirm.
    NeedsRuntimeCheck(Cow<'static, str>),
    /// Could not be determined (for example an unrecognised GPU).
    Unknown,
}

impl Support {
    /// Build an [`Unsupported`](Support::Unsupported) from a static reason,
    /// keeping call sites that pass a string literal ergonomic while the enum
    /// stores a [`Cow`] so it can round-trip through serde.
    #[must_use]
    pub const fn unsupported(reason: &'static str) -> Self {
        Support::Unsupported(Cow::Borrowed(reason))
    }

    /// Build a [`NeedsRuntimeCheck`](Support::NeedsRuntimeCheck) from a static
    /// reason.
    #[must_use]
    pub const fn needs_runtime(reason: &'static str) -> Self {
        Support::NeedsRuntimeCheck(Cow::Borrowed(reason))
    }
}

impl Support {
    /// Whether this is a definite, unconditional support claim. Used by tests
    /// to guard against false positives for runtime-gated features.
    #[must_use]
    pub fn claims_support(&self) -> bool {
        matches!(self, Support::Supported)
    }
}

/// Per-feature support, each field independent of the others.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct Capabilities {
    pub fsr_upscaling: Support,
    pub fsr_frame_generation: Support,
    pub dlss_frame_generation: Support,
    pub dlss_multi_frame_generation: Support,
    pub dlss_neural_rendering: Support,
    pub xess_upscaling: Support,
    pub xess_frame_generation: Support,
    pub ray_tracing: Support,
}

/// The classification of a GPU: what it is and how sure we are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct GpuClass {
    pub vendor: Vendor,
    pub architecture: Architecture,
    pub confidence: DetectionConfidence,
}

/// A GPU's identity: the inputs it was classified from, its [`GpuClass`] and
/// its [`Capabilities`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct GpuIdentity {
    pub pci_vendor_id: u16,
    pub pci_device_id: u16,
    pub model_name: String,
    pub class: GpuClass,
    pub capabilities: Capabilities,
}

impl GpuIdentity {
    /// Classify a GPU from its PCI vendor id, PCI device id and adapter name.
    #[must_use]
    pub fn classify(pci_vendor_id: u16, pci_device_id: u16, model_name: &str) -> Self {
        let vendor = vendor_of(pci_vendor_id, model_name);
        let (architecture, confidence) = match vendor {
            Vendor::Amd => amd_arch(pci_device_id, model_name),
            Vendor::Nvidia => nvidia_arch(model_name),
            Vendor::Intel => intel_arch(pci_device_id, model_name),
            Vendor::Unknown => (Architecture::Unknown, DetectionConfidence::Unknown),
        };
        let class = GpuClass {
            vendor,
            architecture,
            confidence,
        };
        let capabilities = capabilities(vendor, architecture, model_name);
        Self {
            pci_vendor_id,
            pci_device_id,
            model_name: model_name.to_owned(),
            class,
            capabilities,
        }
    }
}

const VENDOR_AMD: u16 = 0x1002;
const VENDOR_NVIDIA: u16 = 0x10de;
const VENDOR_INTEL: u16 = 0x8086;

/// Vendor from the PCI id, falling back to the adapter name.
#[must_use]
pub fn vendor_of(vendor_id: u16, name: &str) -> Vendor {
    match vendor_id {
        VENDOR_AMD => Vendor::Amd,
        VENDOR_NVIDIA => Vendor::Nvidia,
        VENDOR_INTEL => Vendor::Intel,
        _ => vendor_from_name(name),
    }
}

fn vendor_from_name(name: &str) -> Vendor {
    let n = name.to_ascii_lowercase();
    if n.contains("nvidia") || n.contains("geforce") || n.contains("rtx") || n.contains("gtx") {
        Vendor::Nvidia
    } else if n.contains("amd") || n.contains("radeon") {
        Vendor::Amd
    } else if n.contains("intel") || has_word(&n, "arc") {
        Vendor::Intel
    } else {
        Vendor::Unknown
    }
}

/// AMD RDNA 2 device id, mirrored verbatim from the runtime's
/// `larp_shader::emit::rdna2_device` so the two never disagree.
fn rdna2_device(device: u16) -> bool {
    device != 0x73F0 && matches!(device, 0x73A0..=0x73FF | 0x7420..=0x743F)
}

/// AMD RDNA 4 (RX 9000) device id, mirrored from the runtime's
/// `larp_shader::emit::rx_9000_device`.
fn rdna4_device(device: u16) -> bool {
    matches!(device, 0x7550 | 0x7590)
}

fn amd_arch(device: u16, name: &str) -> (Architecture, DetectionConfidence) {
    if rdna2_device(device) {
        return (Architecture::Rdna2, DetectionConfidence::Confirmed);
    }
    if rdna4_device(device) {
        return (Architecture::Rdna4, DetectionConfidence::Confirmed);
    }
    // RDNA 3 has no verified device-id range in the runtime, so it is never
    // claimed from an id. Fall back to the adapter name, tentatively.
    match amd_arch_from_name(name) {
        Some(arch) => (arch, DetectionConfidence::Tentative),
        None => (Architecture::Unknown, DetectionConfidence::Unknown),
    }
}

fn amd_arch_from_name(name: &str) -> Option<Architecture> {
    let n = name.to_ascii_lowercase();
    // RX 9000 (RDNA 4), RX 7000 (RDNA 3), RX 6000 (RDNA 2) desktop families.
    if n.contains("rx 90") || n.contains("9070") || n.contains("9060") {
        Some(Architecture::Rdna4)
    } else if n.contains("rx 79")
        || n.contains("rx 78")
        || n.contains("rx 77")
        || n.contains("rx 76")
        || n.contains("7900")
        || n.contains("7800")
        || n.contains("7700")
        || n.contains("7600")
    {
        Some(Architecture::Rdna3)
    } else if n.contains("rx 69")
        || n.contains("rx 68")
        || n.contains("rx 67")
        || n.contains("rx 66")
        || n.contains("rx 65")
    {
        Some(Architecture::Rdna2)
    } else {
        None
    }
}

/// NVIDIA generation from the adapter name. Always tentative: the PCI device id
/// does not map cleanly to a marketing generation, and the real DLSS capability
/// is left to the runtime.
fn nvidia_arch(name: &str) -> (Architecture, DetectionConfidence) {
    let n = name.to_ascii_uppercase();
    let arch = if n.contains("RTX 50") || n.contains("BLACKWELL") {
        Architecture::Blackwell
    } else if n.contains("RTX 40") || n.contains("ADA") {
        Architecture::Ada
    } else if n.contains("RTX 30") || n.contains("AMPERE") {
        Architecture::Ampere
    } else if n.contains("RTX 20") || n.contains("GTX 16") || n.contains("TURING") {
        Architecture::Turing
    } else {
        return (Architecture::Unknown, DetectionConfidence::Unknown);
    };
    (arch, DetectionConfidence::Tentative)
}

/// Intel Arc Alchemist (DG2, Xe-HPG) desktop device ids: a small verified seed
/// (A770 / A750 / A380). Expanded from Intel's public PCI list in a later slice.
fn arc_alchemist_device(device: u16) -> bool {
    matches!(device, 0x56A0 | 0x56A1 | 0x56A5)
}

fn intel_arch(device: u16, name: &str) -> (Architecture, DetectionConfidence) {
    if arc_alchemist_device(device) {
        return (Architecture::XeHpg, DetectionConfidence::Confirmed);
    }
    let n = name.to_ascii_lowercase();
    if has_word(&n, "arc") {
        // Battlemage (Xe2) B-series vs Alchemist (Xe-HPG) A-series, by name.
        if n.contains("battlemage") || n.contains("arc b") {
            return (Architecture::Xe2, DetectionConfidence::Tentative);
        }
        return (Architecture::XeHpg, DetectionConfidence::Tentative);
    }
    if n.contains("iris xe") || n.contains("xe graphics") {
        return (Architecture::XeLp, DetectionConfidence::Tentative);
    }
    (Architecture::Unknown, DetectionConfidence::Unknown)
}

/// Whether `haystack` (already lowercased) contains `word` as a whole word,
/// so "arc" matches "Intel Arc A770" but not "architecture".
fn has_word(haystack: &str, word: &str) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| token == word)
}

fn name_has_rtx(name: &str) -> bool {
    name.to_ascii_uppercase().contains("RTX")
}

fn name_has_gtx(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    n.contains("GTX") && !n.contains("RTX")
}

fn capabilities(vendor: Vendor, arch: Architecture, name: &str) -> Capabilities {
    use Architecture::{Ada, Ampere, Blackwell, Rdna2, Rdna3, Rdna4, Turing, Xe2, XeHpg, XeLp};
    use Support::Supported;

    let known_vendor = !matches!(vendor, Vendor::Unknown);

    // FSR upscaling and FSR frame generation are vendor-agnostic: they run on
    // any Direct3D 12 GPU (frame generation at 2x). Only a GPU we cannot even
    // recognise is deferred.
    let (fsr_upscaling, fsr_frame_generation) = if known_vendor {
        (Supported, Supported)
    } else {
        let why = "GPU not recognised; FSR normally runs on any Direct3D 12 GPU";
        (Support::needs_runtime(why), Support::needs_runtime(why))
    };

    // DLSS: NVIDIA only, and never a definite claim from the model layer.
    let nvidia = matches!(vendor, Vendor::Nvidia);
    let dlss_frame_generation = if !nvidia {
        Support::unsupported("Requires an NVIDIA GeForce RTX 40-series or newer GPU")
    } else {
        match arch {
            Ada | Blackwell => {
                Support::needs_runtime("Hardware-eligible; confirmed at runtime by Streamline")
            }
            Turing | Ampere => {
                Support::unsupported("DLSS Frame Generation requires a GeForce RTX 40-series or newer GPU")
            }
            _ => Support::needs_runtime("NVIDIA GPU; generation unknown, confirmed at runtime"),
        }
    };
    let dlss_multi_frame_generation = if !nvidia {
        Support::unsupported("Requires an NVIDIA GeForce RTX 50-series GPU")
    } else {
        match arch {
            Blackwell => {
                Support::needs_runtime("Hardware-eligible (RTX 50); confirmed at runtime by Streamline")
            }
            Turing | Ampere | Ada => {
                Support::unsupported("Multi Frame Generation requires a GeForce RTX 50-series GPU")
            }
            _ => Support::needs_runtime("NVIDIA GPU; generation unknown, confirmed at runtime"),
        }
    };
    let dlss_neural_rendering = if !nvidia {
        Support::unsupported("Requires an NVIDIA GeForce RTX 50-series GPU")
    } else {
        match arch {
            Blackwell => Support::needs_runtime(
                "RTX 50 plus a signed nvngx_dlssnr.dll required; off by default",
            ),
            Turing | Ampere | Ada => {
                Support::unsupported("Neural Rendering requires a GeForce RTX 50-series GPU")
            }
            _ => Support::needs_runtime("NVIDIA GPU; generation unknown, confirmed at runtime"),
        }
    };

    // XeSS upscaling is cross-vendor (XMX on Intel Arc, DP4a elsewhere). Its
    // frame generation always needs the Intel DLLs, so it is runtime-gated.
    let xess_upscaling = if known_vendor {
        Supported
    } else {
        Support::needs_runtime("GPU not recognised")
    };
    let xess_frame_generation = Support::needs_runtime(
        "Requires libxess_fg.dll and libxell.dll; up to 4x on Intel Arc, 2x otherwise",
    );

    // Hardware ray tracing. AMD RDNA 2+ and Intel Arc have it; NVIDIA RTX does,
    // GeForce GTX does not; Intel Xe-LP integrated does not.
    let ray_tracing = match vendor {
        Vendor::Amd => match arch {
            Rdna2 | Rdna3 | Rdna4 => Supported,
            _ => Support::needs_runtime("Confirmed at runtime by the Direct3D 12 feature check"),
        },
        Vendor::Nvidia => {
            if name_has_gtx(name) {
                Support::unsupported("GeForce GTX GPUs have no hardware ray tracing")
            } else if name_has_rtx(name) || matches!(arch, Ampere | Ada | Blackwell) {
                Supported
            } else {
                Support::needs_runtime("Confirmed at runtime by the Direct3D 12 feature check")
            }
        }
        Vendor::Intel => match arch {
            XeHpg | Xe2 => Supported,
            XeLp => Support::unsupported("Intel integrated (Xe-LP) GPUs have no hardware ray tracing"),
            _ => Support::needs_runtime("Confirmed at runtime by the Direct3D 12 feature check"),
        },
        Vendor::Unknown => Support::needs_runtime("Confirmed at runtime by the Direct3D 12 feature check"),
    };

    Capabilities {
        fsr_upscaling,
        fsr_frame_generation,
        dlss_frame_generation,
        dlss_multi_frame_generation,
        dlss_neural_rendering,
        xess_upscaling,
        xess_frame_generation,
        ray_tracing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amd_rx_6800_xt() -> GpuIdentity {
        GpuIdentity::classify(0x1002, 0x73BF, "AMD Radeon RX 6800 XT")
    }
    fn amd_rx_7900_xtx() -> GpuIdentity {
        // A real Navi 31 device id, but RDNA 3 is classified from the name, so
        // the id is not what identifies it (confidence stays Tentative).
        GpuIdentity::classify(0x1002, 0x744C, "AMD Radeon RX 7900 XTX")
    }
    fn amd_rx_9070_xt() -> GpuIdentity {
        GpuIdentity::classify(0x1002, 0x7550, "AMD Radeon RX 9070 XT")
    }
    fn nvidia_gtx_1660() -> GpuIdentity {
        GpuIdentity::classify(0x10de, 0x2184, "NVIDIA GeForce GTX 1660")
    }
    fn nvidia_rtx_3070() -> GpuIdentity {
        GpuIdentity::classify(0x10de, 0x2484, "NVIDIA GeForce RTX 3070")
    }
    fn nvidia_rtx_4070() -> GpuIdentity {
        GpuIdentity::classify(0x10de, 0x2786, "NVIDIA GeForce RTX 4070")
    }
    fn nvidia_rtx_5080() -> GpuIdentity {
        GpuIdentity::classify(0x10de, 0x2c02, "NVIDIA GeForce RTX 5080")
    }
    fn intel_arc_a770() -> GpuIdentity {
        GpuIdentity::classify(0x8086, 0x56A0, "Intel(R) Arc(TM) A770 Graphics")
    }
    fn intel_iris_xe() -> GpuIdentity {
        GpuIdentity::classify(0x8086, 0x9A49, "Intel(R) Iris(R) Xe Graphics")
    }
    fn unknown_gpu() -> GpuIdentity {
        GpuIdentity::classify(0x1234, 0x5678, "Mystery Accelerator 9000")
    }

    fn all_samples() -> Vec<GpuIdentity> {
        vec![
            amd_rx_6800_xt(),
            amd_rx_7900_xtx(),
            amd_rx_9070_xt(),
            nvidia_gtx_1660(),
            nvidia_rtx_3070(),
            nvidia_rtx_4070(),
            nvidia_rtx_5080(),
            intel_arc_a770(),
            intel_iris_xe(),
            unknown_gpu(),
        ]
    }

    #[test]
    fn amd_architectures_match_the_runtime_ids_and_name_fallback() {
        let rdna2 = amd_rx_6800_xt();
        assert_eq!(rdna2.class.vendor, Vendor::Amd);
        assert_eq!(rdna2.class.architecture, Architecture::Rdna2);
        assert_eq!(rdna2.class.confidence, DetectionConfidence::Confirmed);

        let rdna4 = amd_rx_9070_xt();
        assert_eq!(rdna4.class.architecture, Architecture::Rdna4);
        assert_eq!(rdna4.class.confidence, DetectionConfidence::Confirmed);

        // RDNA 3 is name-based only: tentative, never claimed from the id.
        let rdna3 = amd_rx_7900_xtx();
        assert_eq!(rdna3.class.architecture, Architecture::Rdna3);
        assert_eq!(rdna3.class.confidence, DetectionConfidence::Tentative);
    }

    #[test]
    fn mirrored_amd_ranges_match_the_runtime_definitions() {
        // rdna2_device: device != 0x73F0 && (0x73A0..=0x73FF | 0x7420..=0x743F)
        assert!(rdna2_device(0x73BF));
        assert!(rdna2_device(0x7421));
        assert!(!rdna2_device(0x73F0));
        assert!(!rdna2_device(0x744C));
        // rdna4_device: 0x7550 | 0x7590
        assert!(rdna4_device(0x7550));
        assert!(rdna4_device(0x7590));
        assert!(!rdna4_device(0x7551));
    }

    #[test]
    fn nvidia_generations_are_tentative_and_name_based() {
        for (gpu, arch) in [
            (nvidia_gtx_1660(), Architecture::Turing),
            (nvidia_rtx_3070(), Architecture::Ampere),
            (nvidia_rtx_4070(), Architecture::Ada),
            (nvidia_rtx_5080(), Architecture::Blackwell),
        ] {
            assert_eq!(gpu.class.vendor, Vendor::Nvidia);
            assert_eq!(gpu.class.architecture, arch);
            assert_eq!(gpu.class.confidence, DetectionConfidence::Tentative);
        }
    }

    #[test]
    fn intel_arc_is_confirmed_by_id_and_integrated_is_named() {
        let arc = intel_arc_a770();
        assert_eq!(arc.class.vendor, Vendor::Intel);
        assert_eq!(arc.class.architecture, Architecture::XeHpg);
        assert_eq!(arc.class.confidence, DetectionConfidence::Confirmed);

        let igpu = intel_iris_xe();
        assert_eq!(igpu.class.vendor, Vendor::Intel);
        assert_eq!(igpu.class.architecture, Architecture::XeLp);
        assert_eq!(igpu.class.confidence, DetectionConfidence::Tentative);
    }

    #[test]
    fn unknown_gpu_stays_unknown_with_safe_defaults() {
        let gpu = unknown_gpu();
        assert_eq!(gpu.class.vendor, Vendor::Unknown);
        assert_eq!(gpu.class.architecture, Architecture::Unknown);
        assert_eq!(gpu.class.confidence, DetectionConfidence::Unknown);
        // Safe default: nothing vendor-specific is claimed; FSR is deferred, not asserted.
        assert!(!gpu.capabilities.fsr_upscaling.claims_support());
        assert!(matches!(
            gpu.capabilities.dlss_frame_generation,
            Support::Unsupported(_)
        ));
    }

    #[test]
    fn no_false_positive_dlss_claims_for_any_sample() {
        // The model layer must never make a definite DLSS FG / MFG / NR support
        // claim: those are hardware-gated by an SDK/driver/DLL the runtime owns.
        for gpu in all_samples() {
            let c = gpu.capabilities;
            assert!(
                !c.dlss_frame_generation.claims_support(),
                "DLSS FG claimed for {}",
                gpu.model_name
            );
            assert!(
                !c.dlss_multi_frame_generation.claims_support(),
                "DLSS MFG claimed for {}",
                gpu.model_name
            );
            assert!(
                !c.dlss_neural_rendering.claims_support(),
                "DLSS NR claimed for {}",
                gpu.model_name
            );
            // XeSS frame generation always needs the Intel DLLs.
            assert!(
                !c.xess_frame_generation.claims_support(),
                "XeSS FG claimed for {}",
                gpu.model_name
            );
        }
    }

    #[test]
    fn dlss_tiers_follow_the_generation() {
        // RTX 30 (Ampere): no DLSS FG at all.
        assert!(matches!(
            nvidia_rtx_3070().capabilities.dlss_frame_generation,
            Support::Unsupported(_)
        ));
        // RTX 40 (Ada): FG runtime-eligible, but MFG needs RTX 50.
        let ada = nvidia_rtx_4070().capabilities;
        assert!(matches!(
            ada.dlss_frame_generation,
            Support::NeedsRuntimeCheck(_)
        ));
        assert!(matches!(
            ada.dlss_multi_frame_generation,
            Support::Unsupported(_)
        ));
        // RTX 50 (Blackwell): FG, MFG and NR all runtime-eligible.
        let bw = nvidia_rtx_5080().capabilities;
        assert!(matches!(bw.dlss_frame_generation, Support::NeedsRuntimeCheck(_)));
        assert!(matches!(
            bw.dlss_multi_frame_generation,
            Support::NeedsRuntimeCheck(_)
        ));
        assert!(matches!(
            bw.dlss_neural_rendering,
            Support::NeedsRuntimeCheck(_)
        ));
    }

    #[test]
    fn ray_tracing_follows_the_hardware() {
        assert_eq!(amd_rx_6800_xt().capabilities.ray_tracing, Support::Supported);
        assert_eq!(amd_rx_7900_xtx().capabilities.ray_tracing, Support::Supported);
        assert_eq!(nvidia_rtx_3070().capabilities.ray_tracing, Support::Supported);
        assert_eq!(intel_arc_a770().capabilities.ray_tracing, Support::Supported);
        // GTX and Intel integrated have no hardware RT.
        assert!(matches!(
            nvidia_gtx_1660().capabilities.ray_tracing,
            Support::Unsupported(_)
        ));
        assert!(matches!(
            intel_iris_xe().capabilities.ray_tracing,
            Support::Unsupported(_)
        ));
    }

    #[test]
    fn fsr_and_xess_upscaling_run_on_known_vendors() {
        for gpu in [amd_rx_6800_xt(), nvidia_rtx_3070(), intel_arc_a770()] {
            assert_eq!(gpu.capabilities.fsr_upscaling, Support::Supported);
            assert_eq!(gpu.capabilities.fsr_frame_generation, Support::Supported);
            assert_eq!(gpu.capabilities.xess_upscaling, Support::Supported);
        }
    }

    #[test]
    fn vendor_falls_back_to_the_name_when_the_id_is_unfamiliar() {
        // Unfamiliar vendor id, but the name identifies the vendor.
        assert_eq!(
            GpuIdentity::classify(0x0000, 0x0000, "NVIDIA GeForce RTX 4080").class.vendor,
            Vendor::Nvidia
        );
        assert_eq!(
            GpuIdentity::classify(0x0000, 0x0000, "AMD Radeon RX 7800 XT").class.vendor,
            Vendor::Amd
        );
        assert_eq!(
            GpuIdentity::classify(0x0000, 0x0000, "Intel Arc B580").class.vendor,
            Vendor::Intel
        );
        // "architecture" must not be mistaken for an Intel "Arc".
        assert_eq!(
            vendor_from_name("Some architecture demo device"),
            Vendor::Unknown
        );
    }

    #[test]
    fn intel_battlemage_name_is_xe2() {
        let b580 = GpuIdentity::classify(0x8086, 0xE20B, "Intel Arc B580 Graphics");
        assert_eq!(b580.class.architecture, Architecture::Xe2);
        assert_eq!(b580.class.confidence, DetectionConfidence::Tentative);
    }
}
