# DXNKEL GPU compatibility matrix (Phase 4.7)

This document separates three things that are easy to confuse:

1. **Mechanism** — what the code requires before a feature runs (hardware,
   driver, SDK or DLL, runtime query). Taken from the source, with file
   references.
2. **Identification** — whether DXNKEL recognises the GPU and reports the right
   architecture and support state. Tested with simulated inputs.
3. **Real behaviour** — whether the feature actually works on a physical GPU.
   **No physical GPU has been tested for this document.**

Status labels: **PASSED** (test ran and passed), **FAILED**, **NOT RUN**,
**HARDWARE REQUIRED** (needs a physical GPU), **BLOCKED** (dependency missing).
A green CI run proves identification and build health only; it is never a
hardware validation.

_Last reviewed: 2026-12-15, `main` after Phase 4.6 plus the Phase 4.7 branch._

## 1. How features are gated (mechanism, from the source)

| Feature | Hardware | Driver / OS | SDK / runtime | Where |
|---|---|---|---|---|
| FSR upscaling | Any D3D12 GPU; FSR 4 only where AMD's runtime offers it, else FSR 3.1 | — | `amd_fidelityfx_loader_dx12.dll` + effect DLLs in `LARP_FSR_PATH` (Runtimes tab) | `larp-gpu/src/fsr.rs`, `ffx.rs` |
| FSR frame generation | Any D3D12 GPU | — | Same AMD runtime; generates **one** frame per rendered frame (2×) | `fsrfg.rs` |
| DLSS upscaling / RR | NVIDIA RTX | NVIDIA driver | `nvngx_dlss*.dll` (signed, not bundled) | `dlss.rs` |
| DLSS frame generation | GeForce RTX 40 / 50 | NVIDIA driver | Streamline (`sl.interposer.dll`); multiplier capped by Streamline's `numFramesToGenerateMax` | `dlssfg.rs`, `streamline.rs` |
| DLSS Multi Frame Generation (3×/4×) | GeForce RTX 50 | NVIDIA driver | Streamline must report a maximum above 1; MFG-Unlocker is opt-in, off by default, never bundled | `streamline.rs`, launcher `runtimePlan.ts` |
| DLSS Neural Rendering | RTX 50 | NVIDIA driver | Signed `nvngx_dlssnr.dll`, off by default | `dlss/nr` |
| Reflex | NVIDIA | NVIDIA driver | Streamline Reflex; refused mode → no sleep, no markers | `reflex.rs` |
| XeSS upscaling | Any D3D12 GPU with shader model 6.4 (XMX on Arc, DP4a elsewhere) | Intel or other driver | `libxess.dll`; the SDK refuses unsupported devices/drivers at once | `xess.rs` |
| XeSS frame generation | Any D3D12 GPU; Intel caps non-Intel GPUs | — | `libxess_fg.dll` + `libxell.dll` in `LARP_XESS_PATH`; `LARP_XESS_FG=2..4`, clamped to what the card offers | `xefg.rs` |
| Ray tracing | DXR **tier 1.1** (inline ray queries); below 1.1 it stays off with a warning | D3D12 driver (vkd3d-proton on Linux) | — | `rt.rs:250–270` |
| Shader cache | Vendor-agnostic | — | Content-addressed, keyed by translator and rules; an unreadable entry is translated again | `shader_cache.rs` |
| Vulkan (Linux) | Vulkan driver required by vkd3d-proton / DXVK | Mesa / NVIDIA / Intel Linux driver | vkd3d-proton translates D3D12; its own requirements apply | `linux/README.md` |

The **GPU panel** (Phase 4.6) never shows a runtime-gated feature as
"Supported": DLSS FG/MFG/NR and XeSS FG are at best "Needs runtime check",
because only the runtime query above decides.

## 2. Identification (simulated) — PASSED

Sources: `crates/dxnkel-gpu-identity` (Rust, Windows + Linux CI) and the Linux
launcher's Python port (Linux CI), held in lockstep.

| Check | Inputs | Status |
|---|---|---|
| Golden classification table | 54 adapter names/ids across AMD, NVIDIA, Intel, unknown, WARP | PASSED (Rust and Python) |
| AMD RDNA 2 / RDNA 4 by verified device id | runtime's own id ranges | PASSED |
| AMD RDNA 3 by name only (no verified id range) | "RX 7xxx", "Navi 3x" | PASSED, confidence *tentative* |
| NVIDIA generation by name | GeForce numbers, chip codenames, Quadro RTX, RTX A, RTX PRO / Ada | PASSED, confidence *tentative* |
| Intel by verified device id | 125 ids from the kernel's `pciids.h` | PASSED |
| Linux sysfs fixtures | 12 trees (incl. multi-GPU, no driver, no DRM, software adapters) | PASSED (Rust and Python) |
| Vulkan merge | duplicates, bus-less match, identical cards, iGPU heap, llvmpipe | PASSED |
| Panel vs Play tab DLSS tier | every golden NVIDIA case | PASSED |
| Real Vulkan code path | Mesa lavapipe (CPU), sandbox | PASSED (reported as software adapter) |

## 3. Per-vendor matrices (real hardware)

Every "Result" cell below is **NOT RUN — REAL HARDWARE REQUIRED**: no physical GPU
was available. The other columns state what the code requires.

### AMD

| Feature | Hardware | Driver | SDK / runtime | RDNA 2 | RDNA 3 | RDNA 4 |
|---|---|---|---|---|---|---|
| Upscaling (FSR) | any D3D12 | Adrenalin / Mesa | AMD FidelityFX DLLs | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED (FSR 4 expected only here) |
| Frame generation (FSR, 2×) | any D3D12 | as above | as above | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |
| Ray tracing | DXR 1.1 | as above | — | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |
| Vulkan (Linux) | RADV / AMDVLK | Mesa | vkd3d-proton | HARDWARE REQUIRED (community report: RX 6700 XT played with GE-Proton on v0.7.0, see `linux/README.md`) | HARDWARE REQUIRED | HARDWARE REQUIRED |
| Shader cache | — | — | translator cache | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |

### NVIDIA

| Feature | GTX 16 | RTX 20 | RTX 30 | RTX 40 | RTX 50 |
|---|---|---|---|---|---|
| DLSS upscaling | not available (no tensor cores) | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |
| DLSS frame generation | unsupported (identified) | unsupported (identified) | unsupported (identified) | HARDWARE REQUIRED (2×) | HARDWARE REQUIRED |
| DLSS MFG 3× / 4× | unsupported | unsupported | unsupported | unsupported (Play tab caps at 2×) | HARDWARE REQUIRED — **not claimed to work** until Streamline reports it on a real RTX 50 |
| Reflex | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |
| Ray tracing | no hardware RT (identified) | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |
| Vulkan (Linux) | HARDWARE REQUIRED (community gameplay report on NVIDIA with GE-Proton, `linux/README.md`) | ← | ← | ← | ← |

"Unsupported (identified)" means DXNKEL correctly refuses to offer the option;
it does not mean the refusal was observed on a real card.

### Intel

| Feature | Xe-LP (UHD / Iris Xe) | Xe-LPG (Meteor / Arrow Lake) | Xe-HPG (Arc A) | Xe2 (Arc B, Lunar Lake) |
|---|---|---|---|---|
| XeSS upscaling | HARDWARE REQUIRED (DP4a path) | HARDWARE REQUIRED | HARDWARE REQUIRED (XMX) | HARDWARE REQUIRED (XMX) |
| XeSS frame generation + XeLL | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED (up to 4×) | HARDWARE REQUIRED (up to 4×) |
| Ray tracing | no hardware RT (identified) | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |
| Vulkan (Linux, ANV) | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |
| Shader cache | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED | HARDWARE REQUIRED |

## 4. Issues found in Phase 4.7

| # | Severity | Issue | Status |
|---|---|---|---|
| 1 | High | "Quadro RTX 5000" classified as Blackwell (and "Quadro RTX 4000" as Ada): the GPU panel offered DLSS MFG while the Play tab offered no frame generation. | **Fixed** (name rules + panel/Play consistency test) |
| 2 | Medium | GeForce GTX 10xx / MX and pre-RTX Quadro: panel said "needs runtime check" for DLSS FG; the Play tab correctly said unavailable. | **Fixed** |
| 3 | Medium | "Radeon HD 7700" (GCN, 2012) classified as RDNA 3 and given hardware ray tracing. | **Fixed** |
| 4 | Low | "UHD Graphics 630" (Gen9.5) named Xe-LP. | **Fixed** |
| 5 | Low | DXR tier 1.0 shown as plain "DXR 1.0" although the runtime needs tier 1.1. | **Fixed** (panel wording, 13 languages) |
| 6 | Low | Identity crate listed adapters in display order, not the runtime's high-performance order. | **Fixed** |
| 7 | Low | `dxnkel-gpu-probe --all` ran the Linux detector on Windows (Phase 4.5 Windows CI probe output was therefore invalid). | **Fixed in Phase 4.6** |
| 8 | Low | Multi-GPU: the launcher's `hardware_info` takes the first high-performance adapter, while `host.rs` additionally requires a usable D3D12 device (shader model 6.6) and prefers a discrete GPU. If the first adapter fails those checks, the Play tab's frame-generation options describe a different GPU than the one the runtime uses. | **Mitigated (Phase 5.1)** — the runtime now logs the adapter it selected and why; both launchers show it beside the detected list and warn on a mismatch (`docs/runtime-gpu-selection.md`). The selection itself is unchanged. |
| 9 | Info | Linux NVIDIA without Vulkan: no VRAM figure (the proprietary driver exposes none in sysfs). | By design — shown as "Unavailable" |
| 10 | Info | Linux launcher without the native probe does not query Vulkan. | By design — stated in the report notes |

Not investigated here because they need real hardware or long sessions:
shader-cache corruption under driver updates, VRAM overcommit, memory leaks in
long sessions, frame pacing. They are part of the procedure below and of
Phase 5.

## 5. Real-hardware procedure

Run on each physical GPU; record the GPU, driver version, OS and DXNKEL
commit. Never mark a cell PASSED without its log.

1. **Identification**
   - Windows: `dxnkel-gpu-probe --all` (build with
     `cargo build --release -p dxnkel-gpu-identity --features cli`), and the
     launcher's GPU tab.
   - Linux: `dxnkel-gpu-probe --all` and `vulkaninfo --summary`; the Tk GPU tab.
   - Check vendor, architecture, dedicated vs shared memory, driver version,
     DXR tier (Windows) or Vulkan RT extensions (Linux).
2. **Runtime gates** — start the game once per feature and read
   `launcher.log`:
   - ray tracing: `host ray tracing: the device's ray-tracing tier`;
   - DLSS FG / MFG: Streamline status and the multiplier it allows;
   - FSR: `FSR` version line (4 or 3.1);
   - XeSS: `XeSS:` lines; XeSS FG clamping message;
   - Reflex: no "Streamline refused the mode".
3. **Stability** — a 30-minute session per feature combination with the
   performance overlay; note crashes (`GPU failure (0x887A0005/6/7)`).
4. **Performance** — use the Phase 5 A/B benchmark procedure; report rendered
   FPS and generated output separately.

Result rows from such runs replace the "HARDWARE REQUIRED" cells above,
one GPU at a time.
