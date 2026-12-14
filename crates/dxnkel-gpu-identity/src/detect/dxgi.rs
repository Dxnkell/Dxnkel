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

use super::{GpuDeviceInfo, RawAdapter, classify_adapter, real_gpus};

use windows::Win32::Graphics::Direct3D::{
    D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_12_0,
    D3D_FEATURE_LEVEL_12_1, D3D_FEATURE_LEVEL_12_2,
};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_FEATURE_D3D12_OPTIONS5, D3D12_FEATURE_DATA_D3D12_OPTIONS5,
    D3D12_FEATURE_DATA_FEATURE_LEVELS, D3D12_FEATURE_FEATURE_LEVELS, D3D12CreateDevice,
    ID3D12Device,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
    IDXGIAdapter1, IDXGIDevice, IDXGIFactory4,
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

    let mut out = Vec::new();
    let mut index = 0u32;
    loop {
        // SAFETY: EnumAdapters1 takes the next adapter index on a live factory.
        // Out-of-range indices return DXGI_ERROR_NOT_FOUND as Err, which ends
        // the loop; any adapter returned is owned by `adapter`.
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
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

        out.push(classify_adapter(&raw_from_desc(&adapter, &desc)));
    }

    Ok(out)
}

/// Enumerate only the real GPUs, dropping software rasterisers.
pub fn detect_real_gpus() -> windows::core::Result<Vec<GpuDeviceInfo>> {
    Ok(real_gpus(detect_adapters()?))
}

/// Build a [`RawAdapter`] from a live adapter and its descriptor, reading the
/// driver version, feature level and ray tracing tier best-effort (missing
/// facts become `None`). Dedicated and shared memory are copied separately.
fn raw_from_desc(adapter: &IDXGIAdapter1, desc: &DXGI_ADAPTER_DESC1) -> RawAdapter {
    let is_software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;

    // SAFETY: CheckInterfaceSupport queries the user-mode driver version of a
    // valid adapter for a well-known interface GUID (IDXGIDevice). It only
    // reads; a failure (e.g. a software adapter) maps to None.
    let driver_version_raw = unsafe { adapter.CheckInterfaceSupport(&IDXGIDevice::IID) }
        .ok()
        .map(|v| v as u64);

    let (dx12_feature_level_raw, raytracing_tier_raw) = probe_device(adapter);

    RawAdapter {
        vendor_id: desc.VendorId as u16,
        device_id: desc.DeviceId as u16,
        name: name_from_desc(&desc.Description),
        dedicated_video_memory: desc.DedicatedVideoMemory as u64,
        shared_system_memory: desc.SharedSystemMemory as u64,
        is_software,
        driver_version_raw,
        dx12_feature_level_raw,
        raytracing_tier_raw,
    }
}

/// Create a single throwaway Direct3D 12 device on the adapter to read its
/// highest feature level and ray tracing tier through `CheckFeatureSupport`.
/// Returns `(None, None)` when no device can be created (for example a
/// feature-level-11 or software adapter). No GPU resources are allocated and
/// the device is dropped on return.
fn probe_device(adapter: &IDXGIAdapter1) -> (Option<u32>, Option<u32>) {
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: D3D12CreateDevice is passed a valid adapter, a valid minimum
    // feature level and an out-pointer to a None Option it fills with an owned
    // device. On failure `device` stays None and we return early.
    if unsafe { D3D12CreateDevice(adapter, D3D_FEATURE_LEVEL_11_0, &mut device) }.is_err() {
        return (None, None);
    }
    let Some(device) = device else {
        return (None, None);
    };

    let feature_level = highest_feature_level(&device);
    let raytracing_tier = raytracing_tier(&device);
    (feature_level, raytracing_tier)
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
