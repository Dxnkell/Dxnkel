//! Real-adapter detection results (DXNKEL Phase 4.3).
//!
//! The pure [`GpuIdentity`](crate::GpuIdentity) model of Phase 4.2 describes
//! *what a GPU is* from three inputs and has no operating-system dependency.
//! This module adds the data that only a live query of a real adapter can
//! provide — VRAM, driver version, the Direct3D 12 feature level and the
//! Direct3D ray tracing tier — carried in a separate [`GpuDeviceInfo`] so the
//! model layer stays OS-independent.
//!
//! The mapping from a raw adapter descriptor to a [`GpuDeviceInfo`] lives here
//! as the pure function [`classify_adapter`], tested on all platforms with
//! simulated DXGI descriptors ([`RawAdapter`]). The actual, `unsafe` DXGI
//! enumeration that fills a [`RawAdapter`] from a real adapter is Windows-only
//! and lives in the [`dxgi`] submodule; it is the only code in this crate that
//! is allowed to use `unsafe`.
//!
//! Rules this layer keeps:
//!
//! - **Hardware architecture is kept separate from runtime/API availability.**
//!   [`GpuIdentity::capabilities`](crate::GpuIdentity) reports the *theoretical*
//!   support of the silicon. [`GpuDeviceInfo::ray_tracing_runtime`] reports what
//!   the live Direct3D 12 device actually exposes. The two are reported apart.
//! - **A software (WARP) adapter is never presented as a real GPU.** It is
//!   tagged [`DetectionStatus::SoftwareAdapter`] and excluded by
//!   [`real_gpus`].
//! - **Missing metadata is `None` / `Unknown`, never guessed.** An adapter with
//!   no readable driver version or feature data is still returned, tagged
//!   [`DetectionStatus::DetectedWithGaps`].
//! - **DLSS Frame Generation / MFG are not confirmed from a name or id here
//!   either.** They remain whatever the Phase 4.2 model decided (at most
//!   `NeedsRuntimeCheck`); this layer never upgrades them.

use crate::GpuIdentity;

#[cfg(windows)]
pub mod dxgi;
pub mod linux;
#[cfg(feature = "vulkan")]
pub mod vulkan;

/// Query Vulkan when the `vulkan` feature is built in. A missing loader or
/// driver is an [`Err`] describing why, never a panic; detection then carries
/// on from DXGI or sysfs alone.
pub fn vulkan_probe() -> Result<Vec<VulkanInfo>, linux::VulkanStatus> {
    #[cfg(feature = "vulkan")]
    {
        vulkan::probe().map_err(linux::VulkanStatus::Unavailable)
    }
    #[cfg(not(feature = "vulkan"))]
    {
        Err(linux::VulkanStatus::NotBuilt)
    }
}

/// Microsoft Basic Render Driver (WARP): a software rasteriser, not a GPU.
const WARP_VENDOR_ID: u16 = 0x1414;
const WARP_DEVICE_ID: u16 = 0x008c;

/// A raw adapter descriptor: the OS-independent shape of the fields the
/// Windows DXGI/D3D12 query produces. Used directly by [`classify_adapter`]
/// and by the simulated tests; the real [`dxgi`] enumerator fills one of these
/// per adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct RawAdapter {
    /// PCI vendor id (`DXGI_ADAPTER_DESC1::VendorId`, truncated to 16 bits).
    pub vendor_id: u16,
    /// PCI device id (`DXGI_ADAPTER_DESC1::DeviceId`, truncated to 16 bits).
    pub device_id: u16,
    /// Adapter description string (`DXGI_ADAPTER_DESC1::Description`).
    pub name: String,
    /// Dedicated video memory in bytes (`DedicatedVideoMemory`). Zero on an
    /// integrated GPU, which carries its memory as shared system memory — a
    /// zero here is **not** "no GPU memory".
    pub dedicated_video_memory: u64,
    /// Shared system memory in bytes (`SharedSystemMemory`). Kept apart from the
    /// dedicated figure so an integrated GPU's memory is never lost.
    pub shared_system_memory: u64,
    /// `true` when `DXGI_ADAPTER_FLAG_SOFTWARE` is set.
    pub is_software: bool,
    /// Raw user-mode driver version from
    /// `IDXGIAdapter::CheckInterfaceSupport(&IDXGIDevice::IID)`, or `None` when
    /// the query failed.
    pub driver_version_raw: Option<u64>,
    /// Highest supported Direct3D feature level (`D3D_FEATURE_LEVEL` value), or
    /// `None` when a Direct3D 12 device could not be created on the adapter.
    pub dx12_feature_level_raw: Option<u32>,
    /// Direct3D 12 ray tracing tier (`D3D12_RAYTRACING_TIER` value: 0, 10, 11),
    /// or `None` when the feature could not be queried.
    pub raytracing_tier_raw: Option<u32>,
}

/// The highest Direct3D feature level a real device reports for the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum Dx12FeatureLevel {
    Level11_0,
    Level11_1,
    Level12_0,
    Level12_1,
    Level12_2,
    /// A device was created but the level did not match a known constant.
    Other(u32),
    /// No Direct3D 12 device could be created on the adapter.
    Unknown,
}

impl Dx12FeatureLevel {
    #[must_use]
    fn from_raw(raw: u32) -> Self {
        match raw {
            0xb000 => Self::Level11_0,
            0xb100 => Self::Level11_1,
            0xc000 => Self::Level12_0,
            0xc100 => Self::Level12_1,
            0xc200 => Self::Level12_2,
            other => Self::Other(other),
        }
    }

    /// Whether the adapter runs at least Direct3D feature level 12.0, the floor
    /// this project targets.
    #[must_use]
    pub fn is_dx12(self) -> bool {
        match self {
            Self::Level12_0 | Self::Level12_1 | Self::Level12_2 => true,
            Self::Other(raw) => raw >= 0xc000,
            Self::Level11_0 | Self::Level11_1 | Self::Unknown => false,
        }
    }
}

/// Direct3D 12 (DXR) ray tracing support of the live device — the runtime/API
/// side, kept distinct from the hardware-architecture judgement in
/// [`GpuIdentity::capabilities`](crate::GpuIdentity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum RayTracingRuntime {
    /// `D3D12_RAYTRACING_TIER_NOT_SUPPORTED`.
    NotSupported,
    /// `D3D12_RAYTRACING_TIER_1_0`.
    Tier1_0,
    /// `D3D12_RAYTRACING_TIER_1_1`.
    Tier1_1,
    /// The tier could not be queried.
    Unknown,
}

impl RayTracingRuntime {
    #[must_use]
    fn from_tier(tier: u32) -> Self {
        match tier {
            0 => Self::NotSupported,
            10 => Self::Tier1_0,
            t if t >= 11 => Self::Tier1_1,
            _ => Self::Unknown,
        }
    }

    /// Whether the live Direct3D 12 device exposes any DXR tier.
    #[must_use]
    pub fn is_available(self) -> bool {
        matches!(self, Self::Tier1_0 | Self::Tier1_1)
    }
}

/// How complete the detection of one adapter was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum DetectionStatus {
    /// A real GPU, fully detected (driver version and feature data present).
    Detected,
    /// A real GPU, but some metadata (driver version or feature data) was not
    /// readable; the affected fields are `None` / `Unknown`.
    DetectedWithGaps,
    /// A software rasteriser (WARP / `DXGI_ADAPTER_FLAG_SOFTWARE`), not a GPU.
    SoftwareAdapter,
}

/// Integrated, discrete, virtual or CPU device. [`GpuKind::Unknown`] unless a
/// source (Vulkan's device type) actually says so; never inferred from memory
/// size alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum GpuKind {
    Integrated,
    Discrete,
    Virtual,
    Cpu,
    #[default]
    Unknown,
}

/// Which subsystem produced a [`GpuDeviceInfo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum DetectionSource {
    /// Windows DXGI / Direct3D 12.
    Dxgi,
    /// Linux `/sys/class/drm`, optionally completed by Vulkan.
    LinuxSysfs,
    /// Vulkan only (no matching DRM entry was found).
    Vulkan,
    /// Built from a caller-supplied descriptor (tests, simulations).
    #[default]
    Unspecified,
}

/// Where the memory figures in [`GpuMemory`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum MemorySource {
    /// `DXGI_ADAPTER_DESC1` (and `QueryVideoMemoryInfo` for budget/usage).
    Dxgi,
    /// amdgpu `mem_info_*` sysfs files.
    Sysfs,
    /// Vulkan memory heaps (and `VK_EXT_memory_budget`).
    Vulkan,
    /// Taken as given from a caller-supplied descriptor.
    Reported,
    /// No source could provide memory figures.
    #[default]
    Unavailable,
}

/// GPU memory, with every figure kept apart and optional: dedicated VRAM is
/// never mixed with shared system memory, and the budget and current usage
/// are separate again. `None` means the figure was not available — it is never
/// guessed. An integrated GPU can report `Some(0)` dedicated VRAM; that is not
/// an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct GpuMemory {
    /// Physical memory on the GPU (or reserved for it).
    pub dedicated_vram_bytes: Option<u64>,
    /// System memory the GPU can use. Never physical VRAM.
    pub shared_system_memory_bytes: Option<u64>,
    /// How much of the dedicated memory the OS lets this process use.
    pub budget_bytes: Option<u64>,
    /// Dedicated memory currently in use.
    pub used_bytes: Option<u64>,
    pub source: MemorySource,
}

/// Facts a Vulkan physical device reported. Complements DXGI / sysfs; never
/// replaces them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct VulkanInfo {
    /// Device API version, `major.minor.patch`.
    pub api_version: String,
    pub device_name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    /// `VkPhysicalDeviceIDProperties::deviceUUID`, lowercase hex.
    pub device_uuid: Option<String>,
    /// `VK_EXT_pci_bus_info`, formatted like sysfs (`0000:03:00.0`).
    pub pci_bus_id: Option<String>,
    /// `VkPhysicalDeviceDriverProperties::driverName` (e.g. "radv").
    pub driver_name: Option<String>,
    /// `VkPhysicalDeviceDriverProperties::driverInfo` (e.g. "Mesa 24.0.5").
    pub driver_info: Option<String>,
    pub device_kind: GpuKind,
    pub ray_tracing_pipeline: bool,
    pub acceleration_structure: bool,
    pub ray_query: bool,
    /// Size of the largest `DEVICE_LOCAL` heap.
    pub largest_device_local_heap_bytes: Option<u64>,
    /// Size of the largest heap that is not `DEVICE_LOCAL` (system memory).
    pub largest_host_heap_bytes: Option<u64>,
    /// `VK_EXT_memory_budget` budget and usage of the largest device-local heap.
    pub device_local_budget_bytes: Option<u64>,
    pub device_local_usage_bytes: Option<u64>,
}

/// Platform facts that are not part of a [`RawAdapter`] descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AdapterExtras {
    pub pci_bus_id: Option<String>,
    /// DXGI adapter LUID as `HighPart:LowPart` in hex (Windows only).
    pub adapter_luid: Option<String>,
    pub driver_name: Option<String>,
    pub gpu_kind: GpuKind,
    pub memory: GpuMemory,
    pub vulkan: Option<VulkanInfo>,
    pub source: DetectionSource,
    /// Driver version to use when the descriptor carries no raw DXGI version
    /// (Linux kernel module or Vulkan driver info).
    pub driver_version_text: Option<String>,
}

impl AdapterExtras {
    /// The extras implied by a descriptor alone: both memory figures as given.
    #[must_use]
    pub fn reported(raw: &RawAdapter) -> Self {
        Self {
            memory: GpuMemory {
                dedicated_vram_bytes: Some(raw.dedicated_video_memory),
                shared_system_memory_bytes: Some(raw.shared_system_memory),
                budget_bytes: None,
                used_bytes: None,
                source: MemorySource::Reported,
            },
            ..Self::default()
        }
    }
}

/// A detected adapter: its pure [`GpuIdentity`] plus the live facts a real
/// query provides. Missing facts are `None` / `Unknown`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct GpuDeviceInfo {
    pub identity: GpuIdentity,
    /// Dedicated video memory in bytes. Zero on an integrated GPU — read
    /// [`shared_memory_bytes`](Self::shared_memory_bytes) alongside it, never as
    /// "no memory".
    pub vram_bytes: u64,
    /// Shared system memory in bytes, kept distinct from dedicated VRAM.
    pub shared_memory_bytes: u64,
    pub driver_version: Option<String>,
    pub dx12_feature_level: Dx12FeatureLevel,
    pub ray_tracing_runtime: RayTracingRuntime,
    pub detection_status: DetectionStatus,
    // Phase 4.5 additions. Defaulted on deserialization so Phase 4.4 JSON still
    // parses; `memory` is the authoritative memory view (the two legacy byte
    // fields above are `0` when a figure is unknown).
    /// PCI bus id (`0000:03:00.0`), when the platform exposes it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub pci_bus_id: Option<String>,
    /// DXGI adapter LUID (`HighPart:LowPart`, hex) on Windows: the key the
    /// runtime's `runtime adapter:` log line uses, so the adapter the game
    /// really runs on can be matched exactly (Phase 5.1).
    #[cfg_attr(feature = "serde", serde(default))]
    pub adapter_luid: Option<String>,
    /// Kernel / OS driver name (e.g. `amdgpu`, `nvidia`, `i915`, `xe`).
    #[cfg_attr(feature = "serde", serde(default))]
    pub driver_name: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub gpu_kind: GpuKind,
    #[cfg_attr(feature = "serde", serde(default))]
    pub memory: GpuMemory,
    #[cfg_attr(feature = "serde", serde(default))]
    pub vulkan: Option<VulkanInfo>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub source: DetectionSource,
}

impl GpuDeviceInfo {
    /// Whether this entry is a real GPU (as opposed to a software adapter).
    #[must_use]
    pub fn is_real_gpu(&self) -> bool {
        !matches!(self.detection_status, DetectionStatus::SoftwareAdapter)
    }

    /// Dedicated plus shared memory. For an integrated GPU, where dedicated
    /// VRAM is zero, this still reflects the memory it can use — a zero
    /// dedicated figure must never be read as zero total memory.
    #[must_use]
    pub fn total_memory_bytes(&self) -> u64 {
        self.vram_bytes.saturating_add(self.shared_memory_bytes)
    }
}

/// `true` for the Microsoft Basic Render Driver (WARP) pseudo-adapter.
#[must_use]
fn is_warp(raw: &RawAdapter) -> bool {
    (raw.vendor_id, raw.device_id) == (WARP_VENDOR_ID, WARP_DEVICE_ID)
}

/// Decode a raw user-mode driver version (a packed `LARGE_INTEGER`) into the
/// conventional `product.version.subversion.build` string.
#[must_use]
fn format_driver_version(raw: u64) -> String {
    let product = (raw >> 48) & 0xFFFF;
    let version = (raw >> 32) & 0xFFFF;
    let subversion = (raw >> 16) & 0xFFFF;
    let build = raw & 0xFFFF;
    format!("{product}.{version}.{subversion}.{build}")
}

/// Map a raw adapter descriptor to a [`GpuDeviceInfo`]. Pure and
/// OS-independent: the tests call it with simulated descriptors. Memory is
/// taken as given by the descriptor.
#[must_use]
pub fn classify_adapter(raw: &RawAdapter) -> GpuDeviceInfo {
    classify_adapter_with(raw, AdapterExtras::reported(raw))
}

/// Map a raw descriptor plus platform facts to a [`GpuDeviceInfo`]. Used by the
/// DXGI and Linux detectors. Pure.
#[must_use]
pub fn classify_adapter_with(raw: &RawAdapter, extras: AdapterExtras) -> GpuDeviceInfo {
    let identity = GpuIdentity::classify(raw.vendor_id, raw.device_id, &raw.name);

    let driver_version = raw
        .driver_version_raw
        .map(format_driver_version)
        .or(extras.driver_version_text);
    let dx12_feature_level = raw
        .dx12_feature_level_raw
        .map_or(Dx12FeatureLevel::Unknown, Dx12FeatureLevel::from_raw);
    let ray_tracing_runtime = raw
        .raytracing_tier_raw
        .map_or(RayTracingRuntime::Unknown, RayTracingRuntime::from_tier);

    // What counts as a gap depends on the platform: DXGI should yield a
    // driver version and a Direct3D 12 feature level; Linux gets its runtime
    // facts (driver info, ray tracing) from Vulkan.
    let gaps = driver_version.is_none()
        || match extras.source {
            DetectionSource::LinuxSysfs | DetectionSource::Vulkan => extras.vulkan.is_none(),
            DetectionSource::Dxgi | DetectionSource::Unspecified => {
                raw.dx12_feature_level_raw.is_none()
            }
        };
    let software = raw.is_software || is_warp(raw);
    // A software rasteriser is never an integrated or discrete GPU, whatever
    // the platform's flags say (WARP reports itself as UMA to D3D12).
    let gpu_kind = match extras.gpu_kind {
        GpuKind::Virtual | GpuKind::Cpu => extras.gpu_kind,
        _ if software => GpuKind::Cpu,
        kind => kind,
    };
    let detection_status = if software {
        DetectionStatus::SoftwareAdapter
    } else if gaps {
        DetectionStatus::DetectedWithGaps
    } else {
        DetectionStatus::Detected
    };

    GpuDeviceInfo {
        identity,
        vram_bytes: extras.memory.dedicated_vram_bytes.unwrap_or(0),
        shared_memory_bytes: extras.memory.shared_system_memory_bytes.unwrap_or(0),
        driver_version,
        dx12_feature_level,
        ray_tracing_runtime,
        detection_status,
        pci_bus_id: extras.pci_bus_id,
        adapter_luid: extras.adapter_luid,
        driver_name: extras.driver_name,
        gpu_kind,
        memory: extras.memory,
        vulkan: extras.vulkan,
        source: extras.source,
    }
}

/// Classify every adapter in a list (for example every `EnumAdapters1` result),
/// preserving order.
#[must_use]
pub fn classify_all(raw: &[RawAdapter]) -> Vec<GpuDeviceInfo> {
    raw.iter().map(classify_adapter).collect()
}

/// Keep only the real GPUs, dropping software adapters. Never presents a
/// software rasteriser as a GPU.
#[must_use]
pub fn real_gpus(infos: Vec<GpuDeviceInfo>) -> Vec<GpuDeviceInfo> {
    infos
        .into_iter()
        .filter(GpuDeviceInfo::is_real_gpu)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Architecture, DetectionConfidence, Support, Vendor};

    const GIB: u64 = 1024 * 1024 * 1024;

    fn amd_rx6800xt() -> RawAdapter {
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
        }
    }

    fn nvidia_rtx4070() -> RawAdapter {
        RawAdapter {
            vendor_id: 0x10de,
            device_id: 0x2786,
            name: "NVIDIA GeForce RTX 4070".to_owned(),
            dedicated_video_memory: 12 * GIB,
            shared_system_memory: 16 * GIB,
            is_software: false,
            driver_version_raw: Some(0x0020_0000_000f_6400),
            dx12_feature_level_raw: Some(0xc200),
            raytracing_tier_raw: Some(11),
        }
    }

    fn intel_arc_a770() -> RawAdapter {
        RawAdapter {
            vendor_id: 0x8086,
            device_id: 0x56A0,
            name: "Intel(R) Arc(TM) A770 Graphics".to_owned(),
            dedicated_video_memory: 16 * GIB,
            shared_system_memory: 16 * GIB,
            is_software: false,
            driver_version_raw: Some(0x0020_0000_0064_0000),
            dx12_feature_level_raw: Some(0xc200),
            raytracing_tier_raw: Some(11),
        }
    }

    fn intel_iris_xe() -> RawAdapter {
        RawAdapter {
            vendor_id: 0x8086,
            device_id: 0x9A49,
            name: "Intel(R) Iris(R) Xe Graphics".to_owned(),
            dedicated_video_memory: 0,
            shared_system_memory: 8 * GIB,
            is_software: false,
            driver_version_raw: Some(0x0020_0000_0064_0000),
            dx12_feature_level_raw: Some(0xc100),
            raytracing_tier_raw: Some(0),
        }
    }

    fn warp_adapter() -> RawAdapter {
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
        }
    }

    fn amd_rx7900xtx() -> RawAdapter {
        RawAdapter {
            vendor_id: 0x1002,
            device_id: 0x744C,
            name: "AMD Radeon RX 7900 XTX".to_owned(),
            dedicated_video_memory: 24 * GIB,
            shared_system_memory: 16 * GIB,
            is_software: false,
            driver_version_raw: Some(0x0020_0000_0001_8000),
            dx12_feature_level_raw: Some(0xc200),
            raytracing_tier_raw: Some(11),
        }
    }

    fn amd_rx9070xt() -> RawAdapter {
        RawAdapter {
            vendor_id: 0x1002,
            device_id: 0x7550,
            name: "AMD Radeon RX 9070 XT".to_owned(),
            dedicated_video_memory: 16 * GIB,
            shared_system_memory: 16 * GIB,
            is_software: false,
            driver_version_raw: Some(0x0020_0000_0001_8000),
            dx12_feature_level_raw: Some(0xc200),
            raytracing_tier_raw: Some(11),
        }
    }

    #[test]
    fn amd_adapter_is_rdna2_with_runtime_facts() {
        let info = classify_adapter(&amd_rx6800xt());
        assert_eq!(info.identity.class.vendor, Vendor::Amd);
        assert_eq!(info.identity.class.architecture, Architecture::Rdna2);
        assert_eq!(
            info.identity.class.confidence,
            DetectionConfidence::Confirmed
        );
        assert_eq!(info.vram_bytes, 16 * GIB);
        assert_eq!(info.dx12_feature_level, Dx12FeatureLevel::Level12_2);
        assert_eq!(info.ray_tracing_runtime, RayTracingRuntime::Tier1_1);
        assert!(info.ray_tracing_runtime.is_available());
        assert_eq!(info.detection_status, DetectionStatus::Detected);
        assert_eq!(info.driver_version.as_deref(), Some("32.0.1.32768"));
        // Hardware says ray tracing is a fact; runtime tier confirms it apart.
        assert!(info.identity.capabilities.ray_tracing.claims_support());
    }

    #[test]
    fn amd_rdna3_is_name_tentative_not_id_confirmed() {
        let info = classify_adapter(&amd_rx7900xtx());
        assert_eq!(info.identity.class.vendor, Vendor::Amd);
        assert_eq!(info.identity.class.architecture, Architecture::Rdna3);
        // RDNA 3 has no verified id range in the runtime, so it is name-based.
        assert_eq!(
            info.identity.class.confidence,
            DetectionConfidence::Tentative
        );
        assert!(info.identity.capabilities.ray_tracing.claims_support());
        assert_eq!(info.detection_status, DetectionStatus::Detected);
    }

    #[test]
    fn amd_rdna4_is_id_confirmed() {
        let info = classify_adapter(&amd_rx9070xt());
        assert_eq!(info.identity.class.vendor, Vendor::Amd);
        assert_eq!(info.identity.class.architecture, Architecture::Rdna4);
        assert_eq!(
            info.identity.class.confidence,
            DetectionConfidence::Confirmed
        );
        assert_eq!(info.detection_status, DetectionStatus::Detected);
    }

    #[test]
    fn nvidia_adapter_keeps_dlss_fg_runtime_gated() {
        let info = classify_adapter(&nvidia_rtx4070());
        assert_eq!(info.identity.class.vendor, Vendor::Nvidia);
        assert_eq!(info.identity.class.architecture, Architecture::Ada);
        // Phase 4.2 never upgrades DLSS FG from a name; this layer must not
        // either. Ada stays NeedsRuntimeCheck.
        assert!(
            !info
                .identity
                .capabilities
                .dlss_frame_generation
                .claims_support()
        );
        assert!(matches!(
            info.identity.capabilities.dlss_frame_generation,
            Support::NeedsRuntimeCheck(_)
        ));
        assert_eq!(info.ray_tracing_runtime, RayTracingRuntime::Tier1_1);
        assert_eq!(info.detection_status, DetectionStatus::Detected);
    }

    #[test]
    fn intel_arc_is_confirmed_discrete() {
        let info = classify_adapter(&intel_arc_a770());
        assert_eq!(info.identity.class.vendor, Vendor::Intel);
        assert_eq!(info.identity.class.architecture, Architecture::XeHpg);
        assert_eq!(
            info.identity.class.confidence,
            DetectionConfidence::Confirmed
        );
        assert!(info.ray_tracing_runtime.is_available());
        assert_eq!(info.detection_status, DetectionStatus::Detected);
    }

    #[test]
    fn integrated_gpu_has_no_runtime_ray_tracing() {
        let info = classify_adapter(&intel_iris_xe());
        assert_eq!(info.identity.class.vendor, Vendor::Intel);
        assert_eq!(info.identity.class.architecture, Architecture::XeLp);
        // Integrated: zero dedicated VRAM, but memory still available as shared.
        // A zero dedicated figure must never be read as zero total memory.
        assert_eq!(info.vram_bytes, 0);
        assert_eq!(info.shared_memory_bytes, 8 * GIB);
        assert_eq!(info.total_memory_bytes(), 8 * GIB);
        assert_eq!(info.dx12_feature_level, Dx12FeatureLevel::Level12_1);
        assert_eq!(info.ray_tracing_runtime, RayTracingRuntime::NotSupported);
        assert!(!info.ray_tracing_runtime.is_available());
        // Integrated Xe-LP: hardware ray tracing is Unsupported too.
        assert!(!info.identity.capabilities.ray_tracing.claims_support());
        assert_eq!(info.detection_status, DetectionStatus::Detected);
    }

    #[test]
    fn software_adapter_is_not_a_real_gpu() {
        let info = classify_adapter(&warp_adapter());
        assert_eq!(info.detection_status, DetectionStatus::SoftwareAdapter);
        assert!(!info.is_real_gpu());
    }

    #[test]
    fn warp_reporting_uma_is_still_a_cpu_adapter() {
        // Seen on a Windows CI runner: WARP answers D3D12's UMA query with
        // true, which made it look like an integrated GPU.
        let extras = AdapterExtras {
            gpu_kind: GpuKind::Integrated,
            source: DetectionSource::Dxgi,
            ..AdapterExtras::reported(&warp_adapter())
        };
        let info = classify_adapter_with(&warp_adapter(), extras);
        assert_eq!(info.gpu_kind, GpuKind::Cpu);
        assert_eq!(info.detection_status, DetectionStatus::SoftwareAdapter);
    }

    #[test]
    fn software_adapter_by_flag_only_is_also_excluded() {
        let mut raw = amd_rx6800xt();
        raw.is_software = true;
        let info = classify_adapter(&raw);
        assert_eq!(info.detection_status, DetectionStatus::SoftwareAdapter);
        assert!(!info.is_real_gpu());
    }

    #[test]
    fn missing_driver_version_is_reported_as_a_gap() {
        let mut raw = amd_rx6800xt();
        raw.driver_version_raw = None;
        let info = classify_adapter(&raw);
        assert_eq!(info.driver_version, None);
        assert_eq!(info.detection_status, DetectionStatus::DetectedWithGaps);
        // The GPU is still detected and classified.
        assert_eq!(info.identity.class.architecture, Architecture::Rdna2);
    }

    #[test]
    fn missing_feature_data_is_reported_as_a_gap() {
        let mut raw = nvidia_rtx4070();
        raw.dx12_feature_level_raw = None;
        raw.raytracing_tier_raw = None;
        let info = classify_adapter(&raw);
        assert_eq!(info.dx12_feature_level, Dx12FeatureLevel::Unknown);
        assert_eq!(info.ray_tracing_runtime, RayTracingRuntime::Unknown);
        assert_eq!(info.detection_status, DetectionStatus::DetectedWithGaps);
    }

    #[test]
    fn unknown_gpu_stays_unknown_and_safe() {
        let raw = RawAdapter {
            vendor_id: 0x1234,
            device_id: 0x5678,
            name: "Totally Unknown Accelerator 9000".to_owned(),
            dedicated_video_memory: 4 * GIB,
            shared_system_memory: 8 * GIB,
            is_software: false,
            driver_version_raw: Some(0x0001_0000_0000_0000),
            dx12_feature_level_raw: Some(0xc000),
            raytracing_tier_raw: Some(0),
        };
        let info = classify_adapter(&raw);
        assert_eq!(info.identity.class.vendor, Vendor::Unknown);
        assert_eq!(info.identity.class.architecture, Architecture::Unknown);
        assert_eq!(info.identity.class.confidence, DetectionConfidence::Unknown);
        assert_eq!(info.ray_tracing_runtime, RayTracingRuntime::NotSupported);
        assert_eq!(info.detection_status, DetectionStatus::Detected);
    }

    #[test]
    fn multiple_gpus_are_all_classified_and_software_is_dropped() {
        let adapters = vec![
            amd_rx6800xt(),
            nvidia_rtx4070(),
            intel_arc_a770(),
            warp_adapter(),
        ];
        let all = classify_all(&adapters);
        assert_eq!(all.len(), 4);

        let real = real_gpus(all);
        assert_eq!(real.len(), 3);
        assert!(real.iter().all(GpuDeviceInfo::is_real_gpu));
        let vendors: Vec<Vendor> = real.iter().map(|g| g.identity.class.vendor).collect();
        assert_eq!(vendors, vec![Vendor::Amd, Vendor::Nvidia, Vendor::Intel]);
    }

    #[test]
    fn driver_version_decode_is_the_four_packed_words() {
        assert_eq!(format_driver_version(0x0020_0000_0001_8000), "32.0.1.32768");
        assert_eq!(format_driver_version(0), "0.0.0.0");
        assert_eq!(
            format_driver_version(0xFFFF_FFFF_FFFF_FFFF),
            "65535.65535.65535.65535"
        );
    }

    #[test]
    fn feature_level_12_floor_is_recognised() {
        assert!(Dx12FeatureLevel::Level12_0.is_dx12());
        assert!(Dx12FeatureLevel::Level12_2.is_dx12());
        assert!(!Dx12FeatureLevel::Level11_0.is_dx12());
        assert!(!Dx12FeatureLevel::Level11_1.is_dx12());
        assert!(!Dx12FeatureLevel::Unknown.is_dx12());
    }
}

#[cfg(all(test, feature = "serde"))]
mod serde_tests {
    use super::*;
    use crate::{GpuIdentity, Support};

    const GIB: u64 = 1024 * 1024 * 1024;

    fn sample_info() -> GpuDeviceInfo {
        classify_adapter(&RawAdapter {
            vendor_id: 0x1002,
            device_id: 0x73BF,
            name: "AMD Radeon RX 6800 XT".to_owned(),
            dedicated_video_memory: 16 * GIB,
            shared_system_memory: 16 * GIB,
            is_software: false,
            driver_version_raw: Some(0x0020_0000_0001_8000),
            dx12_feature_level_raw: Some(0xc200),
            raytracing_tier_raw: Some(11),
        })
    }

    #[test]
    fn gpu_device_info_round_trips() {
        let info = sample_info();
        let json = serde_json::to_string(&info).unwrap();
        let back: GpuDeviceInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(info, back);
    }

    #[test]
    fn gpu_identity_round_trips() {
        let id = GpuIdentity::classify(0x10de, 0x2786, "NVIDIA GeForce RTX 4070");
        let json = serde_json::to_string(&id).unwrap();
        let back: GpuIdentity = serde_json::from_str(&json).unwrap();
        assert_eq!(id, back);
    }

    #[test]
    fn support_variants_round_trip_including_reasons() {
        for s in [
            Support::Supported,
            Support::unsupported("no hardware ray tracing"),
            Support::needs_runtime("confirmed at runtime"),
            Support::Unknown,
        ] {
            let json = serde_json::to_string(&s).unwrap();
            let back: Support = serde_json::from_str(&json).unwrap();
            assert_eq!(s, back);
        }
    }

    #[test]
    fn json_field_names_are_camel_case() {
        let json = serde_json::to_value(sample_info()).unwrap();
        assert!(json.get("vramBytes").is_some());
        assert!(json.get("sharedMemoryBytes").is_some());
        assert!(json.get("driverVersion").is_some());
        assert!(json.get("dx12FeatureLevel").is_some());
        assert!(json.get("rayTracingRuntime").is_some());
        assert!(json.get("detectionStatus").is_some());
        assert_eq!(json["identity"]["modelName"], "AMD Radeon RX 6800 XT");
        assert_eq!(json["identity"]["class"]["vendor"], "amd");
    }
}
