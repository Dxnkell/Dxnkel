# DXNKEL performance profile and optimization plan (Phase 5)

**No performance change in this document has been measured.** DXNKEL's
development environment has no GPU and no game files, so this phase delivers
the analysis, the measurement tools and the procedure; it applies **no runtime
optimization**. Every optimization below is a candidate until an A/B run on
real hardware accepts it (`scripts/bench_ab.py`). Upstream figures quoted from
the source (for example "+14.2% city 1% lows" for async compute) are upstream
VODKA claims, not DXNKEL results.

_Last reviewed: 2026-12-15._

## 1. What is already in the code (do not re-apply)

Upstream VODKA v0.7.2 and earlier already ship these, most of them on by
default and each switchable for A/B without a rebuild:

| Optimization | Default | Switch | Source |
|---|---|---|---|
| Shared texture upload arenas | on | `LARP_UPLOAD_ARENA_SHARED=0` | `larp-gpu/src/perf_flags.rs` |
| Grow upload heaps one at a time | on | `LARP_HEAP_GROW_ONE=0` | `perf_flags.rs` |
| Asynchronous residency of new read-only textures | on | `LARP_ASYNC_RESIDENT=0` | `perf_flags.rs`, `residency.rs` |
| Background upload-arena refill | on | `LARP_UPLOAD_ARENA_AHEAD=0` | `perf_flags.rs` |
| Bounded upload-heap reserve | on | `LARP_UPLOAD_HEAP_RETAIN=0` | `perf_flags.rs` |
| True async compute queue | on | `LARP_ASYNC_COMPUTE=0`, `LARP_ONE_QUEUE=1` | `queues.rs` |
| Submit ahead (title queue calls on a worker) | **off** | `LARP_SUBMIT_AHEAD=1` | `submitahead.rs` |
| Streaming-pressure mip dropping, far bands first | automatic | — | `cardmem.rs` (`adaptive_drop`) |
| Kept-mips cap | — | `LARP_KEPT_MIPS_MB` | `mips.rs` |
| Driver shader cache trim | adaptive | `LARP_DRIVER_CACHE_TRIM` | `drivercache.rs` |
| Barrier merging / coalescing | on | `LARP_BARRIER_MERGE`, `LARP_COALESCE_LIST_BARRIERS` | `barriers.rs` |
| Translated-shader disk cache | on | cache folder setting | `shader_cache.rs` |

Finding: `LARP_ADAPTIVE_MIP_LIMITS` is listed among the runtime-only variables
(`pipeline/manifest.rs`) but no code reads it; adaptive mip dropping follows
the streaming pressure on its own. It has no effect today.

## 2. Instruments available

| Instrument | What it gives | How |
|---|---|---|
| Benchmark recording | per second: rendered, presented and generated FPS, frame time, layer's GPU-busy estimate, CPU, VRAM used/budget, shared GPU memory, RAM; per frame: frame time | `LARP_BENCH_CSV=run.csv` (`bench.rs`) |
| Summary | p50/p95/p99/p99.9 frame time, 1% / 0.1% lows, peaks, empty columns, what is not recorded | `python -B scripts/bench_summary.py run.csv` |
| A/B verdict | noise from repeated runs, acceptance criteria, comparability checks | `python -B scripts/bench_ab.py --a a1 a2 --b b1 b2` |
| F9 panel | live rendered/presented FPS, frame time | in game |
| Present intervals | median, p95, p99 of the game's own present intervals every few seconds | `launcher.log` (`host.rs` `Meter::intervals_line`) |
| Tracy zones | CPU timeline of host, mips, shader cache, ray tracing, frame generation, Reflex | `larp-tracy`, `LARP_TRACY_FINE` |
| Memory / streaming logs | allocation and streaming-pressure lines | `LARP_MEM_LOG`, `LARP_LOG_STREAM_PRESSURE` |
| Fence waits | where the layer waits on the GPU | `LARP_LOG_FENCE_WAITS` |

Not recorded by the runtime (never estimated): input latency, GPU temperature,
GPU power, CPU frame time, shader compilation time per frame.

## 3. Module profile (static analysis)

Bottleneck classes: **CPU** (recording/submission on the CPU), **GPU** (work on
the card), **MEM** (VRAM / RAM pressure), **SHADER** (translation and pipeline
compilation), **PACE** (frame pacing / latency).

| Module | Role | Class | Instrumented | Candidate questions for A/B |
|---|---|---|---|---|
| `host.rs` | device, queues, present, meter | CPU, PACE | 28 zones, present intervals | Does `LARP_SUBMIT_AHEAD=1` lower CPU-bound frame time without p99 loss? |
| `draw.rs` | title draws → host draws | CPU | via host zones | Bundle runs (`LARP_BUNDLE_RUNS`) effect on CPU-bound scenes |
| `barriers.rs` | barrier groups, layer waits | GPU, CPU | — | Effect of merge/coalesce flags on GPU time per vendor |
| `heapfeed.rs` | title graphics heap feed | CPU, MEM | — | Coalescing (`LARP_HEAP_COALESCE`) vs upload volume |
| `mips.rs` | card-only streamed mips | MEM | 4 zones | `LARP_KEPT_MIPS_MB` on 8 GB vs 16 GB cards: VRAM vs pop-in |
| `residency.rs` | async paging | MEM | 1 zone | `LARP_ASYNC_RESIDENT` hitching during fast travel |
| `pager.rs` | streamed-memory allocator | MEM | — | Fragmentation over long sessions (needs a 60-min run) |
| `shader_cache.rs` | translated shaders on disk | SHADER | 3 zones | Cold vs warm start time; cache hit rate |
| `shader_replace.rs` | precompiled replacement shaders | GPU, SHADER | — | Vendor-specific replacements (NVIDIA OD shadow) |
| `rt.rs` | host ray-tracing structures | GPU, MEM | 2 zones | `LARP_RT_POSITIONS_MB` pool size; DXR 1.1 cost per vendor |
| `fsr.rs` / `fsrfg.rs` | FSR upscaling / FG (2×) | GPU, PACE | 2 / 0 zones | FSR 4 vs 3.1 cost on RDNA 4 |
| `dlssfg.rs` | DLSS / FSR frame generation and pacing | PACE | 6 zones | Pacing of generated frames (present-interval p99 with FG on) |
| `xess.rs` / `xefg.rs` | XeSS upscaling / FG | GPU, PACE | 1 / 0 zones | XeSS FG 2×–4× pacing on Arc |
| `reflex.rs` | Reflex sleep and markers | PACE | 1 zone | Latency needs an external tool (FrameView) |
| `overlay/perf.rs` | F9 panel | CPU | — | Overhead of the panel itself (bench with it off) |
| `bench.rs` | CSV recording | CPU | — | Off by default; one `OnceLock` read per frame when off |

## 4. Vendor-specific candidates (all unmeasured)

| Vendor | Candidate | Switch / knob | Watch | Status |
|---|---|---|---|---|
| AMD RDNA 2/3/4 | Async compute overlap | `LARP_ASYNC_COMPUTE=0` vs default | real FPS, p99 | NOT RUN — REAL HARDWARE REQUIRED |
| AMD RDNA 2/3/4 | Kept-mips cap on 8 GB / 16 GB cards | `LARP_KEPT_MIPS_MB` | vram_used_mb_max, p99 | NOT RUN — REAL HARDWARE REQUIRED |
| AMD RDNA 2/3/4 | Submit ahead | `LARP_SUBMIT_AHEAD=1` | CPU-bound real FPS, p99 | NOT RUN — REAL HARDWARE REQUIRED |
| AMD | Shader cache cold/warm | clear cache folder | start time, first-minute p99 | NOT RUN — REAL HARDWARE REQUIRED |
| NVIDIA | Reflex on/off | `reflex` setting | p99, latency (FrameView) | NOT RUN — REAL HARDWARE REQUIRED |
| NVIDIA RTX 40/50 | DLSS FG pacing | `frame_generation` | present-interval p99 | NOT RUN — REAL HARDWARE REQUIRED |
| Intel Arc | XeSS FG multiplier | `LARP_XESS_FG=2..4` | present-interval p99, artifacts | NOT RUN — REAL HARDWARE REQUIRED |
| All | Upload arena / residency flags | `perf_flags.rs` switches | hitching (p99.9), RAM | NOT RUN — REAL HARDWARE REQUIRED |

A change that helps one vendor and hurts another must be made conditional on
the vendor (or driver) and, if in doubt, off by default.

## 5. Memory on 16 GB systems

Record `ram_process_mb_max`, `ram_available_mb_min`, `vram_used_mb_max`,
`vram_budget_mb_min` and `shared_used_mb_max` for a 30-minute session. A
candidate is rejected by `bench_ab.py` if process RAM grows by more than 5% or
VRAM use exceeds the budget. Dedicated VRAM and shared memory stay separate in
every tool (bench columns, GPU panel, identity crate).

## 6. Frame generation

- Rendered (real) and presented FPS are separate columns; generated = presented
  − rendered. `bench_ab.py` refuses to compare runs with different frame
  generation and never counts generated frames as performance.
- Multipliers are only those the technology allows: DLSS by Streamline's
  maximum (2× on RTX 40, up to 4× on RTX 50, never claimed without a real RTX 50
  run), FSR 2×, XeSS 2×–4× within what the card offers.
- Visual artifacts of frame generation need screenshots/video review; not
  measurable from the CSV.

## 7. Native 120 FPS

The runtime already offers 90 and 120 as **experimental** frame-rate caps
(`docs/fps-profiles.md`): above 60, the title's 60 Hz interval request is
replaced by the cap (`frame.rs` `set_interval`), while the title's own game
clock and least time step are not changed by the layer. The console title was
built for 60 FPS or less; whether physics, animation, timed prompts and game
speed stay correct above 60 is **untested** and needs the behaviour checklist
in `docs/fps-profiles.md` on real hardware.

Decision for this phase: nothing is forced. The recommended route to 120 on
screen remains 60 rendered plus 2× frame generation, reported as "60 real /
120 presented", never as 120 FPS rendered.

## 8. Settings

The runtime's settings schema (`larp_game::settings`, exposed through
`dxnkel-config`) stays the single source of truth. No new setting was added in
this phase: the knobs above are runtime environment variables whose benefit is
unmeasured, and exposing them in the launchers would invite users to enable
untested options. A knob moves into the schema only after an accepted A/B run,
with its tested default, so the launcher and runtime cannot diverge.

## 9. A/B procedure

1. Same machine, driver, save, settings, resolution, upscaler, ray tracing,
   frame cap, scene and duration. Warm the shader cache first unless the cache
   itself is under test (then record cold runs separately).
2. Record `LARP_BENCH_CSV=a1.csv`, then the candidate `b1.csv`, then `a2.csv`,
   `b2.csv` (more pairs reduce noise). Write a `.meta.json` beside each run.
3. `python -B scripts/bench_ab.py --a a1.csv a2.csv --b b1.csv b2.csv --skip 15`.
4. Accept only "ACCEPTED"; check image quality, a long session and the other
   vendors by hand before changing a default.

## 10. Results

| Vendor | Real FPS | Frame generation | 1% low / p99 | VRAM / RAM |
|---|---|---|---|---|
| AMD | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN | NOT RUN | NOT RUN |
| NVIDIA | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN | NOT RUN | NOT RUN |
| Intel | NOT RUN — REAL HARDWARE REQUIRED | NOT RUN | NOT RUN | NOT RUN |

No FPS gain is claimed.
