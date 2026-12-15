# Real-hardware validation, A/B benchmarks and optimizations (stages 2–4)

_Last reviewed: 2026-12-15._

## Environment check (this development environment)

| Check | Result |
|---|---|
| `/sys/class/drm`, `/dev/dri` | absent |
| `dxnkel-gpu-probe --all` | `noHardwareFound`; only Vulkan device is Mesa lavapipe (CPU) |
| `scripts/hw_report.py` | `physical_gpu_present: false` |
| Game files | none |

**No physical GPU and no game are available**, so every real-hardware cell
below is `NOT RUN — REAL HARDWARE REQUIRED`, the A/B stage is `BLOCKED`
(no runs), and no optimization was applied (stage 4 requires accepted A/B
results). Simulated and CI results are reported separately and are not
hardware validation.

## Recording the test environment

On each test machine, before a run:

```bash
python -B scripts/hw_report.py --probe path/to/dxnkel-gpu-probe --log path/to/launcher.log \
    --resolution 2560x1440 --refresh-hz 144 --game-build <build> --out env.json \
    --bench-meta a1.meta.json --change base --upscaler "fsr quality" --ray-tracing off \
    --fps-cap off --frame-generation off --scene "city loop" --duration-s 135 --shader-cache warm
```

It records the DXNKEL commit, OS, CPU, RAM, every detected GPU (model, PCI
ids, architecture, dedicated VRAM, shared memory, driver), the adapter the
runtime selected (`runtime adapter:` line, start the game once first) and
how it matches the detected list. Display mode, game build and scene come from
the arguments; anything missing is null with its reason. The `.meta.json`
holds the conditions `scripts/bench_ab.py` requires to be equal across runs.

## Stage 2 — per-vendor results

Legend: PASSED / FAILED / NOT RUN / HARDWARE REQUIRED / BLOCKED.
"Identification" was tested with simulated inputs (PASSED, see
`docs/gpu-compatibility.md` §2); everything else needs the card.

### AMD

| Feature | RDNA 2 | RDNA 3 | RDNA 4 |
|---|---|---|---|
| GPU identification (simulated) | PASSED | PASSED (name-based, tentative) | PASSED |
| Runtime GPU match (`runtime adapter:` ↔ detected) | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED |
| D3D12 (FL 12.0, SM 6.6, enhanced barriers) | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED |
| Vulkan (Linux) | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED |
| FSR upscaling / FSR FG (SDK) | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED |
| Ray tracing (DXR 1.1) | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED |
| Shader cache, VRAM, memory stability | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED |
| Frame pacing, long session | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED |

### NVIDIA

| Feature | GTX 16 | RTX 20 | RTX 30 | RTX 40 | RTX 50 |
|---|---|---|---|---|---|
| GPU identification (simulated) | PASSED | PASSED | PASSED | PASSED | PASSED |
| Runtime GPU match | NOT RUN — REAL HARDWARE REQUIRED | ← | ← | ← | ← |
| D3D12 / Vulkan | NOT RUN — REAL HARDWARE REQUIRED | ← | ← | ← | ← |
| DLSS upscaling | n/a (no tensor cores) | NOT RUN — REAL HARDWARE REQUIRED | ← | ← | ← |
| DLSS FG (Streamline query) | not offered (identified) | not offered | not offered | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED |
| DLSS MFG 3× / 4× (Streamline query) | not offered | not offered | not offered | not offered | NOT RUN — REAL HARDWARE REQUIRED (not claimed) |
| Reflex, ray tracing, VRAM, shader cache, pacing, long session | NOT RUN — REAL HARDWARE REQUIRED | ← | ← | ← | ← |

### Intel

| Feature | Arc Xe-HPG | Arc Xe2 | Xe-LP / UHD / Iris Xe |
|---|---|---|---|
| GPU identification (simulated) | PASSED | PASSED | PASSED |
| Runtime GPU match | NOT RUN — REAL HARDWARE REQUIRED | ← | ← |
| D3D12 / Vulkan | NOT RUN — REAL HARDWARE REQUIRED | ← | ← |
| XeSS upscaling, XeSS FG + XeLL | NOT RUN — REAL HARDWARE REQUIRED | ← | ← |
| Ray tracing | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN — REAL HARDWARE REQUIRED | no hardware RT (identified) |
| Shader cache, VRAM, pacing | NOT RUN — REAL HARDWARE REQUIRED | ← | ← |

Procedure per card: `docs/gpu-compatibility.md` §5 plus the runtime GPU
check in `docs/runtime-gpu-selection.md` §6.

## Stage 3 — A/B benchmarks: BLOCKED

No runs exist. The tooling is ready: record A1, B1, A2, B2 with
`LARP_BENCH_CSV` (each with its `.meta.json` from `hw_report.py`), then
`python -B scripts/bench_ab.py --a a1.csv a2.csv --b b1.csv b2.csv --skip 15`.
It reports FPS, 1% / 0.1% lows (via `bench_summary.py`), p95/p99 frame time,
VRAM, RAM and the noise, and refuses mismatched conditions. CPU frame time,
GPU temperature/power and shader compilation time are not recorded by the
runtime and are listed as such, never estimated.

## Stage 4 — optimizations: none applied

By rule, an optimization needs an accepted A/B result. With none available,
no runtime change was made. Candidates and their switches are listed in
`docs/performance-profile.md` §4; upstream VODKA optimizations already in the
code are not re-applied.
