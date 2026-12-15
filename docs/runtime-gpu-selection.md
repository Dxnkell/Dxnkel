# Which GPU the runtime really uses (Phase 5.1)

This document answers one question from the source: when DXNKEL starts, which
graphics adapter does its runtime use, and how can the launchers know it?

_Last reviewed: 2026-12-15 against `main` @ 03a9159 plus the
`claude/runtime-gpu-sync` branch._

## 1. How the runtime selects its adapter (proof from the code)

`crates/larp-gpu/src/host.rs`:

| Step | Code | What it does |
|---|---|---|
| 1. Order | `select_device` | Enumerates adapters with `IDXGIFactory6::EnumAdapterByGpuPreference(DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)`. Without `IDXGIFactory6` (older DXGI, some Wine versions) it uses `EnumAdapters1` and sorts by `DedicatedVideoMemory`, largest first. |
| 2. Filter | `hardware_adapter` | Drops adapters with `DXGI_ADAPTER_FLAG_SOFTWARE` and WARP (`1414:008c`), even when WARP lacks the flag. |
| 3. Check | `checked_device` | Creates a D3D12 device at feature level 12.0 and requires shader model 6.6 and enhanced barriers. An adapter that fails is skipped with a warning (`host device: skipping unsupported adapter`). NVIDIA's Streamline/MFG-Unlocker/profile preparation runs before its device is created. |
| 4. Prefer | `prefer_discrete` | Takes the first adapter that passed and is **not** UMA (discrete); takes the first UMA (integrated) adapter only if no discrete one passed. Unit-tested (`hybrid_adapter_selection_prefers_discrete_and_preserves_dxgi_order`). |
| 5. Log | after `select_device` | `host device: selected hardware adapter` with name, vendor, device, VRAM. |

There is no setting or environment variable that chooses the adapter; the
order is Windows' (which the user can change per application in Windows
graphics settings) filtered and checked as above.

## 2. Why the launcher could describe a different GPU

The Windows launcher's `hardware_info` (used by the Play tab, e.g. for the
DLSS frame generation options) takes the first non-software adapter in the
same high-performance order, but:

- it does not create a D3D12 device, so it does not skip adapters that fail
  feature level 12.0, shader model 6.6 or enhanced barriers;
- it does not prefer a discrete adapter over an earlier integrated one;
- it does not recognise WARP by its ids when the software flag is missing;
- without `IDXGIFactory6` it keeps display order instead of sorting by VRAM.

So on a multi-GPU system the Play tab and the runtime can disagree. Until now
the launcher had no way to see the runtime's choice.

## 3. The minimal change

`host.rs` logs **one more line** right after the existing one. No line of the
selection code changed; the UMA flag comes from a read-only feature query on
the already selected device:

```
runtime adapter: vendor=0x10de device=0x2786 luid=00000000:0000d1f3 vram_mib=12288
  shared_mib=16384 uma=false reason=discrete driver=32.15.6102.6102 name=NVIDIA GeForce RTX 4070
```

| Field | Source |
|---|---|
| `vendor`, `device` | `DXGI_ADAPTER_DESC1` PCI ids |
| `luid` | `DXGI_ADAPTER_DESC1::AdapterLuid` as `HighPart:LowPart`, hex |
| `vram_mib`, `shared_mib` | dedicated video memory and shared system memory, kept apart |
| `uma`, `reason` | `D3D12_FEATURE_ARCHITECTURE1::UMA` of the selected device: `discrete` = first discrete adapter that passed; `integrated-fallback` = no discrete adapter passed |
| `driver` | user-mode driver version (`CheckInterfaceSupport`), or `unknown` |
| `name` | adapter description (last, may contain spaces) |

A unit test in `host.rs` (`runtime_adapter_line_is_machine_readable`) pins the
format; the TypeScript and Python parsers are tested against that literal.
Rollback: revert the single commit; nothing reads the line except the
launchers' GPU panels.

The identity crate now also reports each detected DXGI adapter's LUID in the
same form (`adapterLuid`).

## 4. Matching the runtime adapter to a detected one

1. **Same adapter LUID** → that adapter (exact; LUIDs are unique per boot).
2. Otherwise the detected adapters with the **same PCI vendor and device id**:
   - without a LUID (Linux sysfs): one → match; several → *ambiguous*;
   - all with another LUID (Windows): the detected list predates a reboot or
     driver reset → *stale*, refresh the list.
3. No PCI match → *none*.

The name is never used to match. Under Wine/Proton the runtime sees DXVK's
DXGI adapter, whose vendor or device id can differ from the hardware's, so a
Linux mismatch is reported but not over-interpreted.

## 5. What the launchers show

- **Runtime selected GPU**: Unknown until the runtime logs its line; then the
  fields above, the reason and the match result.
- **Detected GPUs**: the existing cards; the one the game uses is marked.
- **Warning**: when the GPU the Play tab describes (`hardware_info`) is not the
  one the runtime used.

## 6. Tests

Simulated (PASSED locally; CI pending at the time of writing): AMD iGPU +
NVIDIA dGPU, Intel iGPU + AMD dGPU, Intel iGPU + NVIDIA dGPU, AMD + NVIDIA,
single GPU, integrated fallback, identical cards, Linux PCI matching, changed
adapter list (stale), software adapter, unknown runtime, launcher/runtime
disagreement, and the exact host.rs line.

Real hardware: **NOT RUN — REAL HARDWARE REQUIRED**. To verify on a machine:
start the game, check `launcher.log` for the `runtime adapter:` line, and
compare it with the GPU panel's detected list and with Windows' per-app
graphics preference.

## 7. Not changed

The adapter selection itself (a change would be a separate, opt-in step),
GPU backends, frame generation, the FPS engine and `hardware_info`.
