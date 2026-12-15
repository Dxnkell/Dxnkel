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
// Only the two FFI modules, `detect::dxgi` (Windows) and `detect::vulkan`
// (`vulkan` feature), opt back in locally with `#[allow(unsafe_code)]`; no
// other module may.
#![deny(unsafe_code)]

pub mod detect;
pub mod registry;
pub mod report;
pub mod telemetry;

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
    /// Meteor Lake / Arrow Lake integrated "Intel Arc Graphics" (Xe-LPG).
    XeLpg,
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

/// Lowercase alphanumeric words of a name ("Radeon RX 7900 XTX" ->
/// ["radeon", "rx", "7900", "xtx"]).
fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// The four-digit model number at the start of `word` ("7900", "6800m").
fn model_number(word: &str) -> Option<u32> {
    let digits: String = word.chars().take_while(char::is_ascii_digit).collect();
    (digits.len() == 4).then(|| digits.parse().ok()).flatten()
}

/// RDNA generation from the name: a `pci.ids` chip codename ("Navi 21") or a
/// Radeon RX model number ("RX 7900"). A bare number is not enough: "Radeon
/// HD 7700" is a 2012 GCN card, not RDNA 3.
fn amd_arch_from_name(name: &str) -> Option<Architecture> {
    let w = words(name);
    let after = |key: &str| w.iter().position(|x| x == key).and_then(|i| w.get(i + 1));
    if let Some(navi) = after("navi") {
        return match navi.as_bytes().first() {
            Some(b'2') if navi.len() == 2 => Some(Architecture::Rdna2),
            Some(b'3') if navi.len() == 2 => Some(Architecture::Rdna3),
            Some(b'4') if navi.len() == 2 => Some(Architecture::Rdna4),
            _ => None,
        };
    }
    match after("rx").and_then(|m| model_number(m)) {
        Some(9000..=9999) => Some(Architecture::Rdna4),
        Some(7000..=7999) => Some(Architecture::Rdna3),
        Some(6000..=6999) => Some(Architecture::Rdna2),
        _ => None,
    }
}

/// NVIDIA generation from the adapter name. Always tentative: the PCI device
/// id does not map cleanly to a marketing generation, and the real DLSS
/// capability is left to the runtime. In order of reliability: an explicit
/// architecture name ("RTX 4000 Ada Generation"), a `pci.ids` chip codename
/// ("AD104", "TU104GL"), the professional Quadro RTX (Turing) and RTX A-series
/// (Ampere) names, then a GeForce model number. Professional "RTX 4000/5000"
/// numbers are never read as GeForce RTX 40/50 cards.
fn nvidia_arch(name: &str) -> (Architecture, DetectionConfidence) {
    let w = words(name);
    let has = |k: &str| w.iter().any(|x| x == k);
    let codename = |x: &str| -> Option<Architecture> {
        let b = x.as_bytes();
        let digits = b.len() >= 5 && b[2..5].iter().all(u8::is_ascii_digit);
        match (digits, &x[..x.len().min(3)]) {
            (true, "gb2") => Some(Architecture::Blackwell),
            (true, "ad1") => Some(Architecture::Ada),
            (true, "ga1") => Some(Architecture::Ampere),
            (true, "tu1") => Some(Architecture::Turing),
            _ => None,
        }
    };
    let rtx_model = w.windows(2).find(|p| p[0] == "rtx").map(|p| p[1].as_str());
    let arch = if has("blackwell") {
        Some(Architecture::Blackwell)
    } else if has("ada") {
        Some(Architecture::Ada)
    } else if has("ampere") {
        Some(Architecture::Ampere)
    } else if has("turing") {
        Some(Architecture::Turing)
    } else if let Some(a) = w.iter().find_map(|x| codename(x)) {
        Some(a)
    } else if has("quadro") && has("rtx") {
        Some(Architecture::Turing)
    } else if rtx_model.is_some_and(|m| {
        m.len() > 1 && m.starts_with('a') && m[1..].bytes().all(|b| b.is_ascii_digit())
    }) {
        Some(Architecture::Ampere)
    } else {
        // GeForce RTX 2060 ... 5090: never a professional "RTX 4000".
        match rtx_model.and_then(model_number).filter(|n| n % 1000 != 0) {
            Some(5000..=5999) => Some(Architecture::Blackwell),
            Some(4000..=4999) => Some(Architecture::Ada),
            Some(3000..=3999) => Some(Architecture::Ampere),
            Some(2000..=2999) => Some(Architecture::Turing),
            _ => w
                .windows(2)
                .any(|p| {
                    p[0] == "gtx" && model_number(&p[1]).is_some_and(|n| (1600..1700).contains(&n))
                })
                .then_some(Architecture::Turing),
        }
    };
    match arch {
        Some(a) => (a, DetectionConfidence::Tentative),
        None => (Architecture::Unknown, DetectionConfidence::Unknown),
    }
}

// Intel device ids, generated from the Linux kernel's
// include/drm/intel/pciids.h (torvalds/linux master @ 741be8d29b7e) and kept
// sorted for binary search. Each table holds one GPU family only.

/// Xe-LP (Gen12): Tiger Lake, Rocket Lake, DG1, Alder Lake S/P/N, Raptor Lake
/// S/U/P. Integrated UHD / Iris Xe graphics (and the DG1 discrete card).
const INTEL_XE_LP_IDS: &[u16] = &[
    0x4626, 0x4628, 0x462A, 0x4680, 0x4682, 0x4688, 0x468A, 0x468B, 0x4690, 0x4692, 0x4693, 0x46A0,
    0x46A1, 0x46A2, 0x46A3, 0x46A6, 0x46A8, 0x46AA, 0x46B0, 0x46B1, 0x46B2, 0x46B3, 0x46C0, 0x46C1,
    0x46C2, 0x46C3, 0x46D0, 0x46D1, 0x46D2, 0x46D3, 0x46D4, 0x4905, 0x4906, 0x4907, 0x4908, 0x4909,
    0x4C80, 0x4C8A, 0x4C8B, 0x4C8C, 0x4C90, 0x4C9A, 0x9A40, 0x9A49, 0x9A59, 0x9A60, 0x9A68, 0x9A70,
    0x9A78, 0x9AC0, 0x9AC9, 0x9AD9, 0x9AF8, 0xA720, 0xA721, 0xA780, 0xA781, 0xA782, 0xA783, 0xA788,
    0xA789, 0xA78A, 0xA78B, 0xA7A0, 0xA7A1, 0xA7A8, 0xA7A9, 0xA7AA, 0xA7AB, 0xA7AC, 0xA7AD,
];

/// Xe-HPG: Arc Alchemist (DG2 G10/G11/G12: desktop, embedded and mobile) and
/// Arctic Sound-M.
const INTEL_XE_HPG_IDS: &[u16] = &[
    0x5690, 0x5691, 0x5692, 0x5693, 0x5694, 0x5695, 0x5696, 0x5697, 0x56A0, 0x56A1, 0x56A2, 0x56A3,
    0x56A4, 0x56A5, 0x56A6, 0x56B0, 0x56B1, 0x56B2, 0x56B3, 0x56BA, 0x56BB, 0x56BC, 0x56BD, 0x56BE,
    0x56BF, 0x56C0, 0x56C1, 0x56C2,
];

/// Xe-LPG: Meteor Lake and Arrow Lake integrated "Intel Arc Graphics".
const INTEL_XE_LPG_IDS: &[u16] = &[
    0x7D40, 0x7D41, 0x7D45, 0x7D51, 0x7D55, 0x7D60, 0x7D67, 0x7DD1, 0x7DD5, 0xB640,
];

/// Xe2: Arc Battlemage (BMG) discrete and Lunar Lake integrated graphics.
const INTEL_XE2_IDS: &[u16] = &[
    0x6420, 0x64A0, 0x64B0, 0xE202, 0xE209, 0xE20B, 0xE20C, 0xE20D, 0xE210, 0xE211, 0xE212, 0xE216,
    0xE220, 0xE221, 0xE222, 0xE223,
];

/// Intel architecture from a verified device-id table, if the id is listed.
fn intel_arch_from_id(device: u16) -> Option<Architecture> {
    [
        (INTEL_XE_LP_IDS, Architecture::XeLp),
        (INTEL_XE_LPG_IDS, Architecture::XeLpg),
        (INTEL_XE_HPG_IDS, Architecture::XeHpg),
        (INTEL_XE2_IDS, Architecture::Xe2),
    ]
    .into_iter()
    .find_map(|(ids, arch)| ids.binary_search(&device).is_ok().then_some(arch))
}

fn intel_arch(device: u16, name: &str) -> (Architecture, DetectionConfidence) {
    if let Some(arch) = intel_arch_from_id(device) {
        return (arch, DetectionConfidence::Confirmed);
    }
    match intel_arch_from_name(name) {
        Some(arch) => (arch, DetectionConfidence::Tentative),
        None => (Architecture::Unknown, DetectionConfidence::Unknown),
    }
}

/// Name fallback for an id outside the tables. "Arc" alone is ambiguous (it
/// names discrete Alchemist and Battlemage cards and several integrated
/// families), so only the model token after it decides; anything else stays
/// unknown rather than guessed.
fn intel_arch_from_name(name: &str) -> Option<Architecture> {
    let n = name.to_ascii_lowercase();
    let tokens: Vec<&str> = n
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty() && *t != "r" && *t != "tm")
        .collect();
    if let Some(i) = tokens.iter().position(|t| *t == "arc") {
        let model = tokens.get(i + 1).copied().unwrap_or("");
        let series = |p: char| {
            model
                .strip_prefix(p)
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        };
        let lunar_lake = model.ends_with('v') && model.starts_with(|c: char| c.is_ascii_digit());
        return if series('a') {
            Some(Architecture::XeHpg)
        } else if series('b') || lunar_lake || n.contains("battlemage") {
            // B-series (Battlemage) or Lunar Lake's "Arc 140V / 130V".
            Some(Architecture::Xe2)
        } else if model == "graphics" {
            // Meteor Lake / Arrow Lake integrated "Intel Arc Graphics".
            Some(Architecture::XeLpg)
        } else {
            None
        };
    }
    // "UHD Graphics" alone also names older Gen9 parts (UHD 620/630); the
    // Xe-LP UHD parts are covered by the id table above.
    if n.contains("iris xe") || n.contains("xe graphics") {
        return Some(Architecture::XeLp);
    }
    None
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

/// A GeForce GTX / MX or a pre-RTX Quadro: no DLSS Frame Generation of any
/// generation, even when the architecture itself is not recognised.
fn nvidia_without_rtx(name: &str) -> bool {
    let w = words(name);
    let rtx = w.iter().any(|x| x.starts_with("rtx"));
    let mx = |x: &str| {
        x.strip_prefix("mx")
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    };
    !rtx && w
        .iter()
        .any(|x| x.starts_with("gtx") || mx(x) || x == "quadro")
}

fn name_has_gtx(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    n.contains("GTX") && !n.contains("RTX")
}

fn capabilities(vendor: Vendor, arch: Architecture, name: &str) -> Capabilities {
    use Architecture::{
        Ada, Ampere, Blackwell, Rdna2, Rdna3, Rdna4, Turing, Xe2, XeHpg, XeLp, XeLpg,
    };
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
    let no_rtx = nvidia_without_rtx(name);
    let dlss_frame_generation = if !nvidia {
        Support::unsupported("Requires an NVIDIA GeForce RTX 40-series or newer GPU")
    } else {
        match arch {
            Ada | Blackwell => {
                Support::needs_runtime("Hardware-eligible; confirmed at runtime by Streamline")
            }
            Turing | Ampere => Support::unsupported(
                "DLSS Frame Generation requires a GeForce RTX 40-series or newer GPU",
            ),
            _ if no_rtx => Support::unsupported(
                "DLSS Frame Generation requires a GeForce RTX 40-series or newer GPU",
            ),
            _ => Support::needs_runtime("NVIDIA GPU; generation unknown, confirmed at runtime"),
        }
    };
    let dlss_multi_frame_generation = if !nvidia {
        Support::unsupported("Requires an NVIDIA GeForce RTX 50-series GPU")
    } else {
        match arch {
            Blackwell => Support::needs_runtime(
                "Hardware-eligible (RTX 50); confirmed at runtime by Streamline",
            ),
            Turing | Ampere | Ada => {
                Support::unsupported("Multi Frame Generation requires a GeForce RTX 50-series GPU")
            }
            _ if no_rtx => {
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
            _ if no_rtx => {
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
            XeLpg | XeHpg | Xe2 => Supported,
            XeLp => {
                Support::unsupported("Intel integrated (Xe-LP) GPUs have no hardware ray tracing")
            }
            _ => Support::needs_runtime("Confirmed at runtime by the Direct3D 12 feature check"),
        },
        Vendor::Unknown => {
            Support::needs_runtime("Confirmed at runtime by the Direct3D 12 feature check")
        }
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

        // 0x9A49 (Tiger Lake GT2) is in the verified Xe-LP table.
        let igpu = intel_iris_xe();
        assert_eq!(igpu.class.vendor, Vendor::Intel);
        assert_eq!(igpu.class.architecture, Architecture::XeLp);
        assert_eq!(igpu.class.confidence, DetectionConfidence::Confirmed);

        // An id outside the tables falls back to the name, tentatively.
        let named = GpuIdentity::classify(0x8086, 0x0001, "Intel(R) Iris(R) Xe Graphics");
        assert_eq!(named.class.architecture, Architecture::XeLp);
        assert_eq!(named.class.confidence, DetectionConfidence::Tentative);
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
        assert!(matches!(
            bw.dlss_frame_generation,
            Support::NeedsRuntimeCheck(_)
        ));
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
        assert_eq!(
            amd_rx_6800_xt().capabilities.ray_tracing,
            Support::Supported
        );
        assert_eq!(
            amd_rx_7900_xtx().capabilities.ray_tracing,
            Support::Supported
        );
        assert_eq!(
            nvidia_rtx_3070().capabilities.ray_tracing,
            Support::Supported
        );
        assert_eq!(
            intel_arc_a770().capabilities.ray_tracing,
            Support::Supported
        );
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
            GpuIdentity::classify(0x0000, 0x0000, "NVIDIA GeForce RTX 4080")
                .class
                .vendor,
            Vendor::Nvidia
        );
        assert_eq!(
            GpuIdentity::classify(0x0000, 0x0000, "AMD Radeon RX 7800 XT")
                .class
                .vendor,
            Vendor::Amd
        );
        assert_eq!(
            GpuIdentity::classify(0x0000, 0x0000, "Intel Arc B580")
                .class
                .vendor,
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
        // 0xE20B is a verified Battlemage id.
        let b580 = GpuIdentity::classify(0x8086, 0xE20B, "Intel Arc B580 Graphics");
        assert_eq!(b580.class.architecture, Architecture::Xe2);
        assert_eq!(b580.class.confidence, DetectionConfidence::Confirmed);
        // Name-only fallback stays tentative.
        let named = GpuIdentity::classify(0x8086, 0x0001, "Intel Arc B570 Graphics");
        assert_eq!(named.class.architecture, Architecture::Xe2);
        assert_eq!(named.class.confidence, DetectionConfidence::Tentative);
    }

    #[test]
    fn intel_integrated_arc_names_are_not_alchemist() {
        // Meteor Lake "Intel Arc Graphics" is Xe-LPG, by id and by name.
        let mtl = GpuIdentity::classify(0x8086, 0x7D55, "Intel(R) Arc(TM) Graphics");
        assert_eq!(mtl.class.architecture, Architecture::XeLpg);
        assert_eq!(mtl.class.confidence, DetectionConfidence::Confirmed);
        let mtl_named = GpuIdentity::classify(0x8086, 0x0001, "Intel(R) Arc(TM) Graphics");
        assert_eq!(mtl_named.class.architecture, Architecture::XeLpg);
        assert!(mtl.capabilities.ray_tracing.claims_support());
        // Lunar Lake "Arc 140V" is Xe2.
        let lnl = GpuIdentity::classify(0x8086, 0x0001, "Intel(R) Arc(TM) 140V GPU (16GB)");
        assert_eq!(lnl.class.architecture, Architecture::Xe2);
        // A bare, model-less "Arc" mention stays unknown instead of guessed.
        let vague = GpuIdentity::classify(0x8086, 0x0001, "Intel Arc");
        assert_eq!(vague.class.architecture, Architecture::Unknown);
        // UHD Graphics 770 (Alder Lake-S, 0x4680) is a verified Xe-LP id.
        let uhd = GpuIdentity::classify(0x8086, 0x4680, "Intel(R) UHD Graphics 770");
        assert_eq!(uhd.class.architecture, Architecture::XeLp);
        assert_eq!(uhd.class.confidence, DetectionConfidence::Confirmed);
    }

    #[test]
    fn intel_id_tables_are_sorted_and_disjoint() {
        let tables = [
            INTEL_XE_LP_IDS,
            INTEL_XE_LPG_IDS,
            INTEL_XE_HPG_IDS,
            INTEL_XE2_IDS,
        ];
        let mut all = Vec::new();
        for t in tables {
            assert!(
                t.windows(2).all(|w| w[0] < w[1]),
                "table must be sorted for binary search"
            );
            all.extend_from_slice(t);
        }
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n, "a device id appears in two families");
    }
}
