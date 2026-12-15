//! Windows DXGI / Direct3D 12 adapter enumeration (DXNKEL Phase 4.3).
//!
//! The only module in this crate that uses `unsafe`: it is an FFI boundary to
//! DXGI and Direct3D 12 and cannot avoid it. Everything it reads is turned into
//! a plain [`RawAdapter`](super::RawAdapter) and handed to the pure
//! [`classify_adapter`](super::classify_adapter), so the mapping logic stays
//! testable off Windows.
//!
//! It does not touch the runtime's own adapter selection in `larp-gpu`'s
//! `host.rs`; it is a separate, read-only enumeration for the identity engine.
//! For each adapter it creates at most one throwaway `ID3D12Device` to read the
//! feature level and ray tracing tier through `CheckFeatureSupport`, and never
//! allocates command queues, swap chains or GPU resources. The device is
//! released as soon as the two feature queries return.

#![allow(unsafe_code)]

use super::{
    AdapterExtras, DetectionSource, GpuDeviceInfo, GpuKind, GpuMemory, MemorySource, RawAdapter,
    classify_adapter_with, real_gpus,
};

use windows::Win32::Graphics::Direct3D::{
    D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_12_0,
    D3D_FEATURE_LEVEL_12_1, D3D_FEATURE_LEVEL_12_2,
};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_FEATURE_ARCHITECTURE, D3D12_FEATURE_D3D12_OPTIONS5, D3D12_FEATURE_DATA_ARCHITECTURE,
    D3D12_FEATURE_DATA_D3D12_OPTIONS5, D3D12_FEATURE_DATA_FEATURE_LEVELS,
    D3D12_FEATURE_FEATURE_LEVELS, D3D12CreateDevice, ID3D12Device,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
    DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter1, IDXGIAdapter3, IDXGIDevice, IDXGIFactory4,
    IDXGIFactory6,
};
use windows::core::Interface;

/// The Direct3D feature levels we probe, highest first.
const PROBED_LEVELS: [D3D_FEATURE_LEVEL; 5] = [
    D3D_FEATURE_LEVEL_12_2,
    D3D_FEATURE_LEVEL_12_1,
    D3D_FEATURE_LEVEL_12_0,
    D3D_FEATURE_LEVEL_11_1,
    D3D_FEATURE_LEVEL_11_0,
];

/// Enumerate every DXGI adapter and classify each one. Software adapters are
/// included but tagged
/// [`DetectionStatus::SoftwareAdapter`](super::DetectionStatus); use
/// [`detect_real_gpus`] to drop them.
pub fn detect_adapters() -> windows::core::Result<Vec<GpuDeviceInfo>> {
    // SAFETY: CreateDXGIFactory2 is a plain DXGI factory constructor with no
    // preconditions; it returns a ref-counted IDXGIFactory4 that `factory`
    // owns and drops. The error is propagated.
    let factory: IDXGIFactory4 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)) }?;

    // List adapters in Windows' high-performance order when it is available,
    // the order larp-gpu's host.rs tries them in; older DXGI (and some Wine
    // versions) only offer EnumAdapters1, in display order.
    let preferred = factory.cast::<IDXGIFactory6>().ok();
    let mut out = Vec::new();
    let mut index = 0u32;
    loop {
        // SAFETY: both calls take the next adapter index on a live factory.
        // Out-of-range indices return DXGI_ERROR_NOT_FOUND as Err, which ends
        // the loop; any adapter returned is owned by `adapter`.
        let next = match &preferred {
            Some(f) => unsafe {
                f.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                    index,
                    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                )
            },
            None => unsafe { factory.EnumAdapters1(index) },
        };
        let adapter = match next {
            Ok(adapter) => adapter,
            Err(_) => break,
        };
        index += 1;

        // SAFETY: `adapter` is a valid IDXGIAdapter1 from EnumAdapters1;
        // GetDesc1 only reads and returns an owned descriptor. On error the
        // adapter is skipped.
        let desc = match unsafe { adapter.GetDesc1() } {
            Ok(desc) => desc,
            Err(_) => continue,
        };

        let (raw, extras) = raw_from_desc(&adapter, &desc);
        out.push(classify_adapter_with(&raw, extras));
    }

    Ok(out)
}

/// Enumerate only the real GPUs, dropping software rasterisers.
pub fn detect_real_gpus() -> windows::core::Result<Vec<GpuDeviceInfo>> {
    Ok(real_gpus(detect_adapters()?))
}

/// Build a [`RawAdapter`] and its platform extras from a live adapter and its
/// descriptor, reading the driver version, feature level, ray tracing tier,
/// UMA flag and memory budget best-effort (missing facts become `None`).
/// Dedicated and shared memory are copied separately.
fn raw_from_desc(
    adapter: &IDXGIAdapter1,
    desc: &DXGI_ADAPTER_DESC1,
) -> (RawAdapter, AdapterExtras) {
    let is_software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;

    // SAFETY: CheckInterfaceSupport queries the user-mode driver version of a
    // valid adapter for a well-known interface GUID (IDXGIDevice). It only
    // reads; a failure (e.g. a software adapter) maps to None.
    let driver_version_raw = unsafe { adapter.CheckInterfaceSupport(&IDXGIDevice::IID) }
        .ok()
        .map(|v| v as u64);

    let probe = probe_device(adapter);
    let gpu_kind = match probe.uma {
        _ if is_software => GpuKind::Cpu,
        Some(true) => GpuKind::Integrated,
        Some(false) => GpuKind::Discrete,
        None => GpuKind::Unknown,
    };
    // On a UMA (integrated) adapter the "local" segment is system memory, so
    // its budget is not a VRAM budget: report budget and usage only for a
    // non-UMA GPU.
    let local = (probe.uma == Some(false))
        .then(|| local_memory_info(adapter))
        .flatten();

    let dedicated = desc.DedicatedVideoMemory as u64;
    let shared = desc.SharedSystemMemory as u64;
    let raw = RawAdapter {
        vendor_id: desc.VendorId as u16,
        device_id: desc.DeviceId as u16,
        name: name_from_desc(&desc.Description),
        dedicated_video_memory: dedicated,
        shared_system_memory: shared,
        is_software,
        driver_version_raw,
        dx12_feature_level_raw: probe.feature_level,
        raytracing_tier_raw: probe.raytracing_tier,
    };
    let extras = AdapterExtras {
        gpu_kind,
        memory: GpuMemory {
            dedicated_vram_bytes: Some(dedicated),
            shared_system_memory_bytes: Some(shared),
            budget_bytes: local.map(|m| m.Budget),
            used_bytes: local.map(|m| m.CurrentUsage),
            source: MemorySource::Dxgi,
        },
        source: DetectionSource::Dxgi,
        // Same form as larp-gpu's `runtime adapter:` line (host.rs).
        adapter_luid: Some(format!(
            "{:08x}:{:08x}",
            desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart
        )),
        ..AdapterExtras::default()
    };
    (raw, extras)
}

/// `IDXGIAdapter3::QueryVideoMemoryInfo` for the local segment group: the OS
/// budget and this process's current usage. `None` before Windows 10 or on
/// failure.
fn local_memory_info(adapter: &IDXGIAdapter1) -> Option<DXGI_QUERY_VIDEO_MEMORY_INFO> {
    let adapter3: IDXGIAdapter3 = adapter.cast().ok()?;
    let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    // SAFETY: `adapter3` is a valid interface obtained by QueryInterface;
    // node 0 always exists, and `info` is a correctly sized, stack-owned
    // struct the call only writes. Errors map to None.
    unsafe { adapter3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info) }.ok()?;
    Some(info)
}

/// What a throwaway Direct3D 12 device reported.
#[derive(Default)]
struct Probe {
    feature_level: Option<u32>,
    raytracing_tier: Option<u32>,
    uma: Option<bool>,
}

/// Create a single throwaway Direct3D 12 device on the adapter to read its
/// highest feature level, ray tracing tier and UMA flag through
/// `CheckFeatureSupport`. Everything is `None` when no device can be created
/// (for example a feature-level-11 or software adapter). No GPU resources are
/// allocated and the device is dropped on return.
fn probe_device(adapter: &IDXGIAdapter1) -> Probe {
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: D3D12CreateDevice is passed a valid adapter, a valid minimum
    // feature level and an out-pointer to a None Option it fills with an owned
    // device. On failure `device` stays None and we return early.
    if unsafe { D3D12CreateDevice(adapter, D3D_FEATURE_LEVEL_11_0, &mut device) }.is_err() {
        return Probe::default();
    }
    let Some(device) = device else {
        return Probe::default();
    };
    Probe {
        feature_level: highest_feature_level(&device),
        raytracing_tier: raytracing_tier(&device),
        uma: uma(&device),
    }
}

/// Query whether node 0 is a UMA (integrated) adapter.
fn uma(device: &ID3D12Device) -> Option<bool> {
    let mut data = D3D12_FEATURE_DATA_ARCHITECTURE {
        NodeIndex: 0,
        ..Default::default()
    };
    // SAFETY: CheckFeatureSupport reads D3D12_FEATURE_ARCHITECTURE for node 0
    // into `data`; pointer and byte size match the struct exactly.
    let ok = unsafe {
        device.CheckFeatureSupport(
            D3D12_FEATURE_ARCHITECTURE,
            std::ptr::from_mut(&mut data).cast(),
            size_of::<D3D12_FEATURE_DATA_ARCHITECTURE>() as u32,
        )
    }
    .is_ok();
    ok.then_some(data.UMA.as_bool())
}

/// Query the device for the highest supported feature level.
fn highest_feature_level(device: &ID3D12Device) -> Option<u32> {
    let mut data = D3D12_FEATURE_DATA_FEATURE_LEVELS {
        NumFeatureLevels: PROBED_LEVELS.len() as u32,
        pFeatureLevelsRequested: PROBED_LEVELS.as_ptr(),
        MaxSupportedFeatureLevel: D3D_FEATURE_LEVEL_11_0,
    };
    // SAFETY: CheckFeatureSupport reads the device's support for
    // D3D12_FEATURE_FEATURE_LEVELS into `data`. The pointer and byte size match
    // the struct exactly; `pFeatureLevelsRequested` points to the static
    // PROBED_LEVELS array, which outlives the call.
    let ok = unsafe {
        device.CheckFeatureSupport(
            D3D12_FEATURE_FEATURE_LEVELS,
            std::ptr::from_mut(&mut data).cast(),
            size_of::<D3D12_FEATURE_DATA_FEATURE_LEVELS>() as u32,
        )
    }
    .is_ok();
    ok.then_some(data.MaxSupportedFeatureLevel.0 as u32)
}

/// Query the device for its Direct3D 12 ray tracing tier.
fn raytracing_tier(device: &ID3D12Device) -> Option<u32> {
    let mut data = D3D12_FEATURE_DATA_D3D12_OPTIONS5::default();
    // SAFETY: CheckFeatureSupport reads D3D12_FEATURE_D3D12_OPTIONS5 into
    // `data`; the pointer and byte size match the struct exactly and it is
    // only written by the call.
    let ok = unsafe {
        device.CheckFeatureSupport(
            D3D12_FEATURE_D3D12_OPTIONS5,
            std::ptr::from_mut(&mut data).cast(),
            size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS5>() as u32,
        )
    }
    .is_ok();
    ok.then_some(data.RaytracingTier.0 as u32)
}

/// Decode a UTF-16 adapter description (NUL-terminated) into a `String`.
fn name_from_desc(description: &[u16]) -> String {
    let end = description
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(description.len());
    String::from_utf16_lossy(&description[..end])
        .trim()
        .to_owned()
}
