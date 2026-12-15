//! Vulkan physical-device query (DXNKEL Phase 4.5, `vulkan` feature).
//!
//! Loads the system Vulkan loader at run time (`ash`'s `loaded` mode, i.e.
//! `dlopen`), creates one instance without any device, reads the properties of
//! every physical device and destroys the instance again. No logical device,
//! queue or GPU memory is ever created. If there is no loader or no driver the
//! probe returns an error and detection carries on without Vulkan.
//!
//! This is an FFI boundary, so it is one of the two modules in the crate that
//! may use `unsafe`; every block carries a `SAFETY` justification.

#![allow(unsafe_code)]

use std::ffi::CStr;

use ash::vk;

use super::{GpuKind, VulkanInfo};

/// Owns the instance and destroys it on every exit path.
struct InstanceGuard(ash::Instance);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // SAFETY: the instance was created by `create_instance`, no child
        // objects (devices, surfaces) were created from it, and it is
        // destroyed exactly once, here.
        unsafe { self.0.destroy_instance(None) };
    }
}

fn version_text(v: u32) -> String {
    format!(
        "{}.{}.{}",
        vk::api_version_major(v),
        vk::api_version_minor(v),
        vk::api_version_patch(v)
    )
}

fn c_text(s: Result<&CStr, std::ffi::FromBytesUntilNulError>) -> Option<String> {
    s.ok()
        .map(|c| c.to_string_lossy().trim().to_owned())
        .filter(|t| !t.is_empty())
}

fn kind(t: vk::PhysicalDeviceType) -> GpuKind {
    match t {
        vk::PhysicalDeviceType::INTEGRATED_GPU => GpuKind::Integrated,
        vk::PhysicalDeviceType::DISCRETE_GPU => GpuKind::Discrete,
        vk::PhysicalDeviceType::VIRTUAL_GPU => GpuKind::Virtual,
        vk::PhysicalDeviceType::CPU => GpuKind::Cpu,
        _ => GpuKind::Unknown,
    }
}

/// Query every Vulkan physical device. `Err` carries a human-readable reason
/// (no loader, no driver, instance creation failed).
pub fn probe() -> Result<Vec<VulkanInfo>, String> {
    // SAFETY: `Entry::load` dlopens the platform Vulkan loader and resolves
    // its entry points. A missing library is reported as an error; the
    // returned `Entry` keeps the library loaded for as long as it lives,
    // which covers every call below.
    let entry =
        unsafe { ash::Entry::load() }.map_err(|e| format!("Vulkan loader not found: {e}"))?;

    // SAFETY: a plain global query on a loaded entry; `Ok(None)` means 1.0.
    let instance_version = unsafe { entry.try_enumerate_instance_version() }
        .ok()
        .flatten()
        .unwrap_or(vk::API_VERSION_1_0);
    // Properties2 / memory budget chains need Vulkan 1.1.
    let requested = if instance_version >= vk::API_VERSION_1_1 {
        vk::API_VERSION_1_1
    } else {
        vk::API_VERSION_1_0
    };
    let app = vk::ApplicationInfo::default()
        .application_name(c"dxnkel-gpu-identity")
        .api_version(requested);
    let create = vk::InstanceCreateInfo::default().application_info(&app);
    // SAFETY: `create` and `app` are valid, fully initialised and outlive the
    // call; no layers or extensions are requested. The instance is owned by
    // the guard below.
    let instance = unsafe { entry.create_instance(&create, None) }
        .map_err(|e| format!("Vulkan instance creation failed: {e}"))?;
    let instance = InstanceGuard(instance);
    let inst = &instance.0;

    // SAFETY: enumerating physical devices on a live instance.
    let devices = unsafe { inst.enumerate_physical_devices() }
        .map_err(|e| format!("Vulkan device enumeration failed: {e}"))?;

    let mut out = Vec::with_capacity(devices.len());
    for pd in devices {
        // SAFETY: `pd` came from this instance, which is still alive.
        let props = unsafe { inst.get_physical_device_properties(pd) };
        // SAFETY: as above; a failure just means "no extensions known".
        let exts = unsafe { inst.enumerate_device_extension_properties(pd) }.unwrap_or_default();
        let has = |name: &CStr| exts.iter().any(|e| e.extension_name_as_c_str() == Ok(name));
        let chained = requested >= vk::API_VERSION_1_1 && props.api_version >= vk::API_VERSION_1_1;

        let mut id = vk::PhysicalDeviceIDProperties::default();
        let mut driver = vk::PhysicalDeviceDriverProperties::default();
        let mut pci = vk::PhysicalDevicePCIBusInfoPropertiesEXT::default();
        let has_driver =
            props.api_version >= vk::API_VERSION_1_2 || has(ash::khr::driver_properties::NAME);
        let has_pci = has(ash::ext::pci_bus_info::NAME);
        if chained {
            let mut p2 = vk::PhysicalDeviceProperties2::default().push_next(&mut id);
            if has_driver {
                p2 = p2.push_next(&mut driver);
            }
            if has_pci {
                p2 = p2.push_next(&mut pci);
            }
            // SAFETY: every struct in the `p_next` chain is a valid
            // PhysicalDeviceProperties2 extension and outlives the call; the
            // driver struct is only chained when the device advertises it.
            unsafe { inst.get_physical_device_properties2(pd, &mut p2) };
        }

        let has_budget = chained && has(ash::ext::memory_budget::NAME);
        let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let memory = if chained {
            let mut m2 = vk::PhysicalDeviceMemoryProperties2::default();
            if has_budget {
                m2 = m2.push_next(&mut budget);
            }
            // SAFETY: the budget struct is only chained when
            // VK_EXT_memory_budget is advertised, and outlives the call.
            unsafe { inst.get_physical_device_memory_properties2(pd, &mut m2) };
            m2.memory_properties
        } else {
            // SAFETY: plain 1.0 query on a valid physical device.
            unsafe { inst.get_physical_device_memory_properties(pd) }
        };

        let heaps = &memory.memory_heaps[..memory.memory_heap_count as usize];
        let device_local = |h: &vk::MemoryHeap| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL);
        let largest_local = heaps
            .iter()
            .enumerate()
            .filter(|(_, h)| device_local(h))
            .max_by_key(|(_, h)| h.size);
        let largest_host = heaps
            .iter()
            .filter(|h| !device_local(h))
            .map(|h| h.size)
            .max();

        out.push(VulkanInfo {
            api_version: version_text(props.api_version),
            device_name: c_text(props.device_name_as_c_str()).unwrap_or_default(),
            vendor_id: props.vendor_id,
            device_id: props.device_id,
            device_uuid: chained
                .then(|| id.device_uuid.iter().map(|b| format!("{b:02x}")).collect()),
            pci_bus_id: (chained && has_pci).then(|| {
                let p = &pci;
                format!(
                    "{:04x}:{:02x}:{:02x}.{:x}",
                    p.pci_domain, p.pci_bus, p.pci_device, p.pci_function
                )
            }),
            driver_name: (chained && has_driver)
                .then(|| c_text(driver.driver_name_as_c_str()))
                .flatten(),
            driver_info: (chained && has_driver)
                .then(|| c_text(driver.driver_info_as_c_str()))
                .flatten(),
            device_kind: kind(props.device_type),
            ray_tracing_pipeline: has(ash::khr::ray_tracing_pipeline::NAME),
            acceleration_structure: has(ash::khr::acceleration_structure::NAME),
            ray_query: has(ash::khr::ray_query::NAME),
            largest_device_local_heap_bytes: largest_local.map(|(_, h)| h.size),
            largest_host_heap_bytes: largest_host,
            device_local_budget_bytes: largest_local
                .filter(|_| has_budget)
                .map(|(i, _)| budget.heap_budget[i]),
            device_local_usage_bytes: largest_local
                .filter(|_| has_budget)
                .map(|(i, _)| budget.heap_usage[i]),
        });
    }
    Ok(out)
}
