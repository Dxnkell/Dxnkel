//! Linux GPU detection (DXNKEL Phase 4.5).
//!
//! Reads `/sys/class/drm/card*/device` for every display controller: PCI
//! vendor / device / bus ids, the kernel driver, amdgpu's memory counters and,
//! when present, a marketing name from amdgpu's `product_name` or the system
//! `pci.ids` database (no `lspci` needed). Vulkan, when available, completes
//! each entry (driver info, device type, ray tracing extensions, memory heaps
//! and budget) but never replaces the sysfs facts; a GPU reported by both is
//! matched by PCI bus id (or, failing that, by an unambiguous vendor/device
//! pair) and shown once.
//!
//! Everything here is plain `std::fs` against a caller-chosen root directory,
//! so it compiles on every platform and is tested with fixture trees. Only
//! [`detect`] reads the real `/` and only on Linux.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::{
    AdapterExtras, DetectionSource, GpuDeviceInfo, GpuKind, GpuMemory, MemorySource, RawAdapter,
    VulkanInfo, classify_adapter_with,
};

/// Kernel drivers that drive a framebuffer, an emulated or a paravirtual
/// display rather than a real GPU. Their cards are reported as software
/// adapters, never as GPUs.
const VIRTUAL_DRIVERS: &[&str] = &[
    "bochs",
    "bochs-drm",
    "cirrus",
    "cirrus-qemu",
    "efidrm",
    "hyperv_drm",
    "qxl",
    "simple-framebuffer",
    "simpledrm",
    "udl",
    "vboxvideo",
    "vesadrm",
    "virtio_gpu",
    "virtio-pci",
    "vkms",
    "vmwgfx",
];

/// Where `pci.ids` lives on common distributions, relative to the root.
const PCI_IDS_PATHS: &[&str] = &[
    "usr/share/hwdata/pci.ids",
    "usr/share/misc/pci.ids",
    "usr/share/pci.ids",
];

/// Raw facts read from one `/sys/class/drm/cardN`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrmCard {
    pub card: String,
    pub vendor_id: u16,
    pub device_id: u16,
    pub pci_class: Option<u32>,
    pub pci_bus_id: Option<String>,
    pub driver: Option<String>,
    pub driver_version: Option<String>,
    /// amdgpu `product_name` (from the board FRU), if present and non-empty.
    pub product_name: Option<String>,
    /// `pci.ids` name, already prefixed with the vendor brand.
    pub pci_ids_name: Option<String>,
    /// amdgpu `mem_info_vram_total` / `_used` and `mem_info_gtt_total`.
    pub vram_total: Option<u64>,
    pub vram_used: Option<u64>,
    pub gtt_total: Option<u64>,
}

/// A card that was found but not reported, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedCard {
    pub card: String,
    pub reason: &'static str,
}

/// The result of scanning `/sys/class/drm`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SysfsScan {
    /// Whether `/sys/class/drm` exists at all.
    pub drm_present: bool,
    pub cards: Vec<DrmCard>,
    pub skipped: Vec<SkippedCard>,
}

/// Whether Vulkan could be queried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VulkanStatus {
    /// The loader answered; this many physical devices were reported.
    Available(usize),
    /// No loader / no driver / instance creation failed: the reason.
    Unavailable(String),
    /// This build has no Vulkan support (`vulkan` feature off).
    NotBuilt,
}

/// The complete Linux detection result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxDetection {
    /// Every adapter, software ones included (see
    /// [`real_gpus`](super::real_gpus)).
    pub adapters: Vec<GpuDeviceInfo>,
    pub drm_present: bool,
    pub vulkan: VulkanStatus,
    /// Human-readable notes (skipped cards, Vulkan devices merged twice, …).
    pub notes: Vec<String>,
}

/// Scan `<root>/sys/class/drm` for display controllers.
#[must_use]
pub fn scan_sysfs(root: &Path) -> SysfsScan {
    let drm = root.join("sys/class/drm");
    let Ok(entries) = fs::read_dir(&drm) else {
        return SysfsScan::default();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| is_card_name(n))
        .collect();
    // card2 before card10.
    names.sort_by_key(|n| n[4..].parse::<u32>().unwrap_or(u32::MAX));

    let pci_ids = load_pci_ids(root);
    let mut scan = SysfsScan {
        drm_present: true,
        ..SysfsScan::default()
    };
    for card in names {
        let device = drm.join(&card).join("device");
        match read_card(root, &card, &device, pci_ids.as_ref()) {
            Ok(Some(info)) => scan.cards.push(info),
            Ok(None) => {}
            Err(reason) => scan.skipped.push(SkippedCard { card, reason }),
        }
    }
    scan
}

/// `card0`, `card12` — but not `card0-DP-1` (a connector) or `renderD128`.
fn is_card_name(name: &str) -> bool {
    name.strip_prefix("card")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// `Ok(None)`: not a display controller (silently ignored).
fn read_card(
    root: &Path,
    card: &str,
    device: &Path,
    pci_ids: Option<&PciIds>,
) -> Result<Option<DrmCard>, &'static str> {
    if !device.is_dir() {
        return Err("no device directory");
    }
    let uevent = read_uevent(&device.join("uevent"));
    // A platform framebuffer (simpledrm, efifb) has no PCI identity.
    let (Some(vendor_id), Some(device_id)) = (
        read_hex(&device.join("vendor")).and_then(|v| u16::try_from(v).ok()),
        read_hex(&device.join("device")).and_then(|v| u16::try_from(v).ok()),
    ) else {
        return Err("no PCI vendor/device id");
    };
    let pci_class = read_hex(&device.join("class")).and_then(|v| u32::try_from(v).ok());
    if pci_class.is_some_and(|c| c >> 16 != 0x03) {
        return Ok(None);
    }
    let driver = uevent.get("DRIVER").cloned();
    let driver_version = driver.as_deref().and_then(|d| driver_version(root, d));
    let product_name = read_trimmed(&device.join("product_name")).filter(|n| !n.is_empty());
    let pci_ids_name = pci_ids.and_then(|db| db.name(vendor_id, device_id));
    Ok(Some(DrmCard {
        card: card.to_owned(),
        vendor_id,
        device_id,
        pci_class,
        pci_bus_id: uevent.get("PCI_SLOT_NAME").map(|s| s.to_ascii_lowercase()),
        driver,
        driver_version,
        product_name,
        pci_ids_name,
        vram_total: read_u64(&device.join("mem_info_vram_total")),
        vram_used: read_u64(&device.join("mem_info_vram_used")),
        gtt_total: read_u64(&device.join("mem_info_gtt_total")),
    }))
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

fn read_hex(path: &Path) -> Option<u64> {
    let s = read_trimmed(path)?;
    u64::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

fn read_u64(path: &Path) -> Option<u64> {
    read_trimmed(path)?.parse().ok()
}

fn read_uevent(path: &Path) -> HashMap<String, String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

/// Kernel module version: `/sys/module/<driver>/version` (out-of-tree drivers
/// such as `nvidia`), or NVIDIA's `/proc/driver/nvidia/version`. In-tree
/// drivers (amdgpu, i915, xe) have none; their userspace version comes from
/// Vulkan instead.
fn driver_version(root: &Path, driver: &str) -> Option<String> {
    if let Some(v) = read_trimmed(&root.join("sys/module").join(driver).join("version"))
        && !v.is_empty()
    {
        return Some(v);
    }
    if driver == "nvidia" {
        let text = fs::read_to_string(root.join("proc/driver/nvidia/version")).ok()?;
        // "NVRM version: NVIDIA UNIX x86_64 Kernel Module  550.54.14  Thu ..."
        let line = text.lines().find(|l| l.starts_with("NVRM version"))?;
        return line
            .split_whitespace()
            .find(|t| t.contains('.') && t.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
            .map(str::to_owned);
    }
    None
}

/// A parsed `pci.ids` subset: vendor names and device names.
#[derive(Debug, Default)]
struct PciIds {
    vendors: HashMap<u16, String>,
    devices: HashMap<(u16, u16), String>,
}

impl PciIds {
    fn name(&self, vendor: u16, device: u16) -> Option<String> {
        let dev = self.devices.get(&(vendor, device))?;
        let brand = match vendor {
            0x1002 => "AMD",
            0x10de => "NVIDIA",
            0x8086 => "Intel",
            _ => self.vendors.get(&vendor).map_or("", String::as_str),
        };
        Some(if brand.is_empty() {
            dev.clone()
        } else {
            format!("{brand} {dev}")
        })
    }
}

fn load_pci_ids(root: &Path) -> Option<PciIds> {
    let text = PCI_IDS_PATHS
        .iter()
        .find_map(|p| fs::read(root.join(p)).ok())?;
    Some(parse_pci_ids(&String::from_utf8_lossy(&text)))
}

/// Parse the vendor and device lines of a `pci.ids` file (subsystems and the
/// class section are skipped).
fn parse_pci_ids(text: &str) -> PciIds {
    let mut db = PciIds::default();
    let mut vendor: Option<u16> = None;
    for raw in text.lines() {
        let line = raw.trim_end();
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if line.starts_with('C') && line.as_bytes().get(1) == Some(&b' ') {
            break; // class section
        }
        if let Some(rest) = line.strip_prefix('\t') {
            if rest.starts_with('\t') {
                continue; // subsystem line
            }
            if let (Some(v), Some((id, name))) = (vendor, split_id(rest)) {
                db.devices.insert((v, id), name.to_owned());
            }
        } else if let Some((id, name)) = split_id(line) {
            vendor = Some(id);
            db.vendors.insert(id, name.to_owned());
        } else {
            vendor = None;
        }
    }
    db
}

fn split_id(line: &str) -> Option<(u16, &str)> {
    let (id, name) = line.split_once(char::is_whitespace)?;
    if id.len() != 4 {
        return None;
    }
    Some((u16::from_str_radix(id, 16).ok()?, name.trim()))
}

/// Merge sysfs cards with Vulkan devices into adapters. Pure.
///
/// - Vulkan devices are first de-duplicated (same device UUID, or same PCI
///   bus id, means the same GPU seen by two drivers).
/// - Each card takes the Vulkan device on its PCI bus, or else the only one
///   with its vendor/device pair when that pairing is unambiguous.
/// - Vulkan devices that match no card are reported from Vulkan alone; CPU
///   implementations (llvmpipe, lavapipe) become software adapters.
#[must_use]
pub fn merge(scan: &SysfsScan, vulkan: &[VulkanInfo], status: VulkanStatus) -> LinuxDetection {
    let mut notes: Vec<String> = scan
        .skipped
        .iter()
        .map(|s| format!("{}: skipped ({})", s.card, s.reason))
        .collect();

    let mut vk: Vec<VulkanInfo> = Vec::new();
    for dev in vulkan {
        let dup = vk.iter().any(|seen| {
            same_some(&seen.device_uuid, &dev.device_uuid)
                || same_some(&seen.pci_bus_id, &dev.pci_bus_id)
        });
        if dup {
            notes.push(format!(
                "Vulkan device \"{}\" is the same GPU as an earlier entry; shown once",
                dev.device_name
            ));
        } else {
            vk.push(dev.clone());
        }
    }

    let mut used = vec![false; vk.len()];
    let mut adapters = Vec::new();
    for card in &scan.cards {
        let by_bus = card
            .pci_bus_id
            .as_ref()
            .and_then(|bus| vk.iter().position(|v| v.pci_bus_id.as_ref() == Some(bus)));
        let by_ids = || {
            let ids = |v: &VulkanInfo| {
                v.vendor_id == u32::from(card.vendor_id) && v.device_id == u32::from(card.device_id)
            };
            let cards_with_pair = scan
                .cards
                .iter()
                .filter(|c| (c.vendor_id, c.device_id) == (card.vendor_id, card.device_id))
                .count();
            let candidates: Vec<usize> = (0..vk.len())
                .filter(|&i| !used[i] && vk[i].pci_bus_id.is_none() && ids(&vk[i]))
                .collect();
            (cards_with_pair == 1 && candidates.len() == 1).then(|| candidates[0])
        };
        let matched = by_bus.or_else(by_ids);
        if let Some(i) = matched {
            used[i] = true;
        }
        adapters.push(card_adapter(card, matched.map(|i| &vk[i])));
    }
    for (i, dev) in vk.iter().enumerate() {
        if used[i] {
            continue;
        }
        // A Vulkan device with the same vendor/device pair as a sysfs card is
        // that hardware, even when it cannot be told which card it is (two
        // identical GPUs without PCI bus info). Never show it a second time.
        let same_hw = scan.cards.iter().any(|c| {
            u32::from(c.vendor_id) == dev.vendor_id && u32::from(c.device_id) == dev.device_id
        });
        if same_hw {
            notes.push(format!(
                "Vulkan device \"{}\" could not be matched to one card unambiguously; its details were not attached",
                dev.device_name
            ));
        } else {
            adapters.push(vulkan_only_adapter(dev));
        }
    }

    LinuxDetection {
        adapters,
        drm_present: scan.drm_present,
        vulkan: status,
        notes,
    }
}

fn same_some(a: &Option<String>, b: &Option<String>) -> bool {
    matches!((a, b), (Some(x), Some(y)) if x == y)
}

fn card_adapter(card: &DrmCard, vk: Option<&VulkanInfo>) -> GpuDeviceInfo {
    let is_virtual = card
        .driver
        .as_deref()
        .is_some_and(|d| VIRTUAL_DRIVERS.contains(&d));
    let name = vk
        .map(|v| v.device_name.clone())
        .or_else(|| card.product_name.clone())
        .or_else(|| card.pci_ids_name.clone())
        .unwrap_or_else(|| format!("PCI {:04x}:{:04x}", card.vendor_id, card.device_id));
    let gpu_kind = if is_virtual {
        GpuKind::Virtual
    } else {
        vk.map_or(GpuKind::Unknown, |v| v.device_kind)
    };
    let memory = card_memory(card, vk, gpu_kind);
    let raw = RawAdapter {
        vendor_id: card.vendor_id,
        device_id: card.device_id,
        name,
        dedicated_video_memory: memory.dedicated_vram_bytes.unwrap_or(0),
        shared_system_memory: memory.shared_system_memory_bytes.unwrap_or(0),
        is_software: is_virtual || gpu_kind == GpuKind::Cpu,
        driver_version_raw: None,
        dx12_feature_level_raw: None,
        raytracing_tier_raw: None,
    };
    let extras = AdapterExtras {
        pci_bus_id: card.pci_bus_id.clone(),
        adapter_luid: None,
        driver_name: card.driver.clone(),
        gpu_kind,
        memory,
        vulkan: vk.cloned(),
        source: DetectionSource::LinuxSysfs,
        // The kernel module version (NVIDIA) matches its userspace driver;
        // in-tree drivers have none, so Vulkan's driver info is used.
        driver_version_text: card
            .driver_version
            .clone()
            .or_else(|| vk.and_then(|v| v.driver_info.clone())),
    };
    classify_adapter_with(&raw, extras)
}

/// Memory for a sysfs card: amdgpu counters when present, otherwise Vulkan's
/// heaps. On an integrated GPU a Vulkan device-local heap is system memory, so
/// it is reported as shared memory, never as VRAM.
fn card_memory(card: &DrmCard, vk: Option<&VulkanInfo>, kind: GpuKind) -> GpuMemory {
    if card.vram_total.is_some() || card.gtt_total.is_some() {
        return GpuMemory {
            dedicated_vram_bytes: card.vram_total,
            shared_system_memory_bytes: card.gtt_total,
            budget_bytes: vk.and_then(|v| v.device_local_budget_bytes),
            used_bytes: card.vram_used,
            source: MemorySource::Sysfs,
        };
    }
    vk.map_or_else(GpuMemory::default, |v| vulkan_memory(v, kind))
}

fn vulkan_memory(v: &VulkanInfo, kind: GpuKind) -> GpuMemory {
    match kind {
        GpuKind::Discrete => GpuMemory {
            dedicated_vram_bytes: v.largest_device_local_heap_bytes,
            shared_system_memory_bytes: v.largest_host_heap_bytes,
            budget_bytes: v.device_local_budget_bytes,
            used_bytes: v.device_local_usage_bytes,
            source: MemorySource::Vulkan,
        },
        // Integrated / unknown: the heaps are (or may be) system memory.
        _ => GpuMemory {
            dedicated_vram_bytes: None,
            shared_system_memory_bytes: v
                .largest_host_heap_bytes
                .max(v.largest_device_local_heap_bytes),
            budget_bytes: None,
            used_bytes: None,
            source: MemorySource::Vulkan,
        },
    }
}

fn vulkan_only_adapter(v: &VulkanInfo) -> GpuDeviceInfo {
    let raw = RawAdapter {
        vendor_id: u16::try_from(v.vendor_id).unwrap_or(0),
        device_id: u16::try_from(v.device_id).unwrap_or(0),
        name: v.device_name.clone(),
        dedicated_video_memory: 0,
        shared_system_memory: 0,
        is_software: matches!(v.device_kind, GpuKind::Cpu | GpuKind::Virtual),
        driver_version_raw: None,
        dx12_feature_level_raw: None,
        raytracing_tier_raw: None,
    };
    let memory = vulkan_memory(v, v.device_kind);
    let mut raw = raw;
    raw.dedicated_video_memory = memory.dedicated_vram_bytes.unwrap_or(0);
    raw.shared_system_memory = memory.shared_system_memory_bytes.unwrap_or(0);
    let extras = AdapterExtras {
        pci_bus_id: v.pci_bus_id.clone(),
        adapter_luid: None,
        driver_name: v.driver_name.clone(),
        gpu_kind: v.device_kind,
        memory,
        vulkan: Some(v.clone()),
        source: DetectionSource::Vulkan,
        driver_version_text: v.driver_info.clone(),
    };
    classify_adapter_with(&raw, extras)
}

/// Detect against `root` with the given Vulkan result. Pure apart from the
/// sysfs reads under `root`.
#[must_use]
pub fn detect_at(root: &Path, vulkan: Result<Vec<VulkanInfo>, VulkanStatus>) -> LinuxDetection {
    let scan = scan_sysfs(root);
    match vulkan {
        Ok(devices) => {
            let n = devices.len();
            merge(&scan, &devices, VulkanStatus::Available(n))
        }
        Err(status) => merge(&scan, &[], status),
    }
}

/// Detect the GPUs of this machine: `/sys/class/drm` plus Vulkan when the
/// `vulkan` feature is built in.
#[cfg(target_os = "linux")]
#[must_use]
pub fn detect() -> LinuxDetection {
    detect_at(Path::new("/"), super::vulkan_probe())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::detect::{DetectionStatus, real_gpus};
    use crate::{Architecture, Vendor};

    const GIB: u64 = 1024 * 1024 * 1024;

    fn amd_card(card: &str, bus: &str) -> DrmCard {
        DrmCard {
            card: card.to_owned(),
            vendor_id: 0x1002,
            device_id: 0x73bf,
            pci_class: Some(0x030000),
            pci_bus_id: Some(bus.to_owned()),
            driver: Some("amdgpu".to_owned()),
            vram_total: Some(16 * GIB),
            gtt_total: Some(8 * GIB),
            ..DrmCard::default()
        }
    }

    fn radv(bus: Option<&str>, uuid: &str, driver: &str) -> VulkanInfo {
        VulkanInfo {
            api_version: "1.3.289".to_owned(),
            device_name: "AMD Radeon RX 6800 XT (RADV NAVI21)".to_owned(),
            vendor_id: 0x1002,
            device_id: 0x73bf,
            device_uuid: Some(uuid.to_owned()),
            pci_bus_id: bus.map(str::to_owned),
            driver_name: Some(driver.to_owned()),
            driver_info: Some("Mesa 24.2.8".to_owned()),
            device_kind: GpuKind::Discrete,
            ray_tracing_pipeline: true,
            acceleration_structure: true,
            ray_query: true,
            largest_device_local_heap_bytes: Some(16 * GIB),
            largest_host_heap_bytes: Some(32 * GIB),
            device_local_budget_bytes: Some(15 * GIB),
            device_local_usage_bytes: Some(GIB),
        }
    }

    fn scan(cards: Vec<DrmCard>) -> SysfsScan {
        SysfsScan {
            drm_present: true,
            cards,
            skipped: Vec::new(),
        }
    }

    #[test]
    fn vulkan_completes_a_card_without_replacing_sysfs_memory() {
        let det = merge(
            &scan(vec![amd_card("card0", "0000:03:00.0")]),
            &[radv(Some("0000:03:00.0"), "aa", "radv")],
            VulkanStatus::Available(1),
        );
        assert_eq!(det.adapters.len(), 1);
        let g = &det.adapters[0];
        // Vulkan name, driver info and device type complete the card...
        assert_eq!(g.identity.model_name, "AMD Radeon RX 6800 XT (RADV NAVI21)");
        assert_eq!(g.driver_version.as_deref(), Some("Mesa 24.2.8"));
        assert_eq!(g.gpu_kind, GpuKind::Discrete);
        assert_eq!(g.detection_status, DetectionStatus::Detected);
        // ...but sysfs memory stays authoritative; Vulkan only adds the budget.
        assert_eq!(g.memory.source, MemorySource::Sysfs);
        assert_eq!(g.memory.dedicated_vram_bytes, Some(16 * GIB));
        assert_eq!(g.memory.shared_system_memory_bytes, Some(8 * GIB));
        assert_eq!(g.memory.budget_bytes, Some(15 * GIB));
        assert_eq!(g.driver_name.as_deref(), Some("amdgpu"));
        assert_eq!(g.source, DetectionSource::LinuxSysfs);
    }

    #[test]
    fn same_gpu_seen_by_two_vulkan_drivers_is_shown_once() {
        // RADV and AMDVLK both expose the card: same PCI bus, different UUIDs.
        let det = merge(
            &scan(vec![amd_card("card0", "0000:03:00.0")]),
            &[
                radv(Some("0000:03:00.0"), "aa", "radv"),
                radv(Some("0000:03:00.0"), "bb", "AMD open-source driver"),
                // And an exact UUID duplicate.
                radv(Some("0000:03:00.0"), "aa", "radv"),
            ],
            VulkanStatus::Available(3),
        );
        assert_eq!(real_gpus(det.adapters.clone()).len(), 1);
        assert_eq!(
            det.notes
                .iter()
                .filter(|n| n.contains("shown once"))
                .count(),
            2
        );
    }

    #[test]
    fn vulkan_without_bus_info_matches_an_unambiguous_card() {
        let det = merge(
            &scan(vec![amd_card("card0", "0000:03:00.0")]),
            &[radv(None, "aa", "radv")],
            VulkanStatus::Available(1),
        );
        assert_eq!(det.adapters.len(), 1);
        assert!(det.adapters[0].vulkan.is_some());
    }

    #[test]
    fn two_identical_cards_without_bus_info_are_not_duplicated() {
        let det = merge(
            &scan(vec![
                amd_card("card0", "0000:03:00.0"),
                amd_card("card1", "0000:0c:00.0"),
            ]),
            &[radv(None, "aa", "radv"), radv(None, "bb", "radv")],
            VulkanStatus::Available(2),
        );
        // Two GPUs, not four; neither guessed a Vulkan partner.
        assert_eq!(det.adapters.len(), 2);
        assert!(det.adapters.iter().all(|g| g.vulkan.is_none()));
        assert_eq!(
            det.notes
                .iter()
                .filter(|n| n.contains("unambiguously"))
                .count(),
            2
        );
    }

    #[test]
    fn vulkan_only_discrete_gpu_takes_memory_from_its_heaps() {
        let mut nv = radv(Some("0000:01:00.0"), "cc", "NVIDIA");
        nv.device_name = "NVIDIA GeForce RTX 4070".to_owned();
        nv.vendor_id = 0x10de;
        nv.device_id = 0x2786;
        nv.driver_info = Some("550.54.14".to_owned());
        let det = merge(&SysfsScan::default(), &[nv], VulkanStatus::Available(1));
        assert_eq!(det.adapters.len(), 1);
        let g = &det.adapters[0];
        assert_eq!(g.source, DetectionSource::Vulkan);
        assert_eq!(g.identity.class.vendor, Vendor::Nvidia);
        assert_eq!(g.identity.class.architecture, Architecture::Ada);
        assert_eq!(g.memory.source, MemorySource::Vulkan);
        assert_eq!(g.memory.dedicated_vram_bytes, Some(16 * GIB));
        assert_eq!(g.memory.used_bytes, Some(GIB));
    }

    #[test]
    fn integrated_device_local_heap_is_never_reported_as_vram() {
        let mut igpu = radv(Some("0000:00:02.0"), "dd", "Intel open-source Mesa driver");
        igpu.vendor_id = 0x8086;
        igpu.device_id = 0x7d55;
        igpu.device_name = "Intel(R) Arc(tm) Graphics (MTL)".to_owned();
        igpu.device_kind = GpuKind::Integrated;
        igpu.largest_device_local_heap_bytes = Some(24 * GIB);
        igpu.largest_host_heap_bytes = None;
        let det = merge(&SysfsScan::default(), &[igpu], VulkanStatus::Available(1));
        let g = &det.adapters[0];
        assert_eq!(g.memory.dedicated_vram_bytes, None);
        assert_eq!(g.memory.shared_system_memory_bytes, Some(24 * GIB));
        assert_eq!(g.vram_bytes, 0);
        assert_eq!(g.identity.class.architecture, Architecture::XeLpg);
    }

    #[test]
    fn llvmpipe_is_a_software_adapter() {
        let mut cpu = radv(None, "ee", "llvmpipe");
        cpu.device_name = "llvmpipe (LLVM 20.1.2, 256 bits)".to_owned();
        cpu.vendor_id = 0x10005;
        cpu.device_id = 0;
        cpu.device_kind = GpuKind::Cpu;
        let det = merge(&SysfsScan::default(), &[cpu], VulkanStatus::Available(1));
        assert_eq!(det.adapters.len(), 1);
        assert_eq!(
            det.adapters[0].detection_status,
            DetectionStatus::SoftwareAdapter
        );
        assert!(real_gpus(det.adapters).is_empty());
    }

    #[test]
    fn card_without_vulkan_is_detected_with_gaps() {
        let det = merge(
            &scan(vec![amd_card("card0", "0000:03:00.0")]),
            &[],
            VulkanStatus::Unavailable("no loader".to_owned()),
        );
        assert_eq!(
            det.adapters[0].detection_status,
            DetectionStatus::DetectedWithGaps
        );
        assert_eq!(det.adapters[0].driver_version, None);
    }

    #[test]
    fn card_names_exclude_connectors_and_render_nodes() {
        assert!(is_card_name("card0"));
        assert!(is_card_name("card12"));
        assert!(!is_card_name("card0-DP-1"));
        assert!(!is_card_name("renderD128"));
        assert!(!is_card_name("card"));
        assert!(!is_card_name("version"));
    }

    #[test]
    fn pci_ids_parser_reads_vendors_and_devices_only() {
        let db = parse_pci_ids(
            "# comment\n1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t73bf  Navi 21 [Radeon RX 6800/6800 XT / 6900 XT]\n\t\t1002 0e3a  Radeon RX 6900 XT\n10de  NVIDIA Corporation\n\t2786  AD104 [GeForce RTX 4070]\nC 03  Display controller\n\t00  VGA compatible controller\n",
        );
        assert_eq!(
            db.name(0x1002, 0x73bf).as_deref(),
            Some("AMD Navi 21 [Radeon RX 6800/6800 XT / 6900 XT]")
        );
        assert_eq!(
            db.name(0x10de, 0x2786).as_deref(),
            Some("NVIDIA AD104 [GeForce RTX 4070]")
        );
        assert_eq!(db.name(0x1002, 0x0e3a), None);
    }

    #[test]
    fn nvidia_proc_version_is_parsed() {
        let dir = std::env::temp_dir().join(format!("dxnkel-nvproc-{}", std::process::id()));
        let p = dir.join("proc/driver/nvidia");
        fs::create_dir_all(&p).unwrap();
        fs::write(
            p.join("version"),
            "NVRM version: NVIDIA UNIX x86_64 Kernel Module  550.54.14  Thu Feb 22 01:44:30 UTC 2024\nGCC version:  gcc version 12.2.0\n",
        )
        .unwrap();
        assert_eq!(driver_version(&dir, "nvidia").as_deref(), Some("550.54.14"));
        assert_eq!(driver_version(&dir, "amdgpu"), None);
        fs::remove_dir_all(&dir).ok();
    }
}
