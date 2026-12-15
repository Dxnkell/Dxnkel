# DXNKEL handoff — Phase 4.5 → 5

Resume point for a new session. Read this first, then check `git status`,
the open pull requests and the latest CI runs before doing anything.

_Last updated: 2026-12-15 (Phases 4.5–5 merged; Runtime GPU Sync on `claude/runtime-gpu-sync`)._

## Approved plan (one continuous task)

1. Phase 4.5 — Linux GPU detection — **merged (#11, 10253dc)**
2. Phase 4.6 — launcher GPU panel (Tauri + Tk, 13 languages) — **merged (#12, 558d49c)**
3. Phase 4.7 — AMD / NVIDIA / Intel compatibility validation — **merged (#13, 1c2cf8a)**
4. Phase 5 — GPU optimization engine and benchmark — **merged (#14, 03a9159)** (verified on GitHub: state closed, merged true)

Rules in force: one branch and one PR per phase; separate commits; merge only
when **both** Windows and Linux CI are green; never report simulated tests as
real-hardware tests (`NOT RUN — REAL HARDWARE REQUIRED`); never claim unmeasured
FPS gains; do not touch original game files, DRM/licensing
(`larp-hle/src/modules/xstore.rs`), or bundle NVIDIA DLLs; do not mass-format
upstream crates (they are not rustfmt-clean upstream).

## Done

| Phase | PR | Merge commit |
|---|---|---|
| 4.2 model layer | #8 | da6ad99 |
| 4.3 Windows DXGI detection | #9 | 77b2da1 |
| 4.4 serde + `gpu_identity` Tauri command | #10 | 1b3d005 |
| 4.5 Linux GPU detection | #11 | 10253dc |
| 4.6 launcher GPU panel | #12 | 558d49c |
| 4.7 compatibility validation | #13 | 1c2cf8a |
| 5 benchmark tooling and profile | #14 | 03a9159 |

## Phase 4.5 (branch `claude/linux-gpu-detect`)

Commits:
- `8c66fe5` Intel device-id tables from the kernel (`pciids.h` @ 741be8d29b7e), new `XeLpg`
- `a542f87` memory / kind / source in `GpuDeviceInfo`; DXGI UMA flag + budget
- `9933ec2` `detect::linux` (sysfs DRM), `detect::vulkan` (ash, feature `vulkan`),
  shared `report` module, `dxnkel-gpu-probe` CLI (feature `cli`), 12 fixtures
- `a42b6cf` launcher `gpu_identity` re-exports the crate report
- `36be08c` CI: crate tests without features and with `cli`; probe run

Local results (Linux sandbox, no GPU): crate 38 unit + 3 fixture tests without
features, 42 + 3 with `cli`; clippy clean (Linux and `x86_64-pc-windows-msvc`);
crate rustfmt-clean. Real Vulkan path exercised with Mesa lavapipe: reported as
a software adapter, status `noHardwareFound`. Real GPUs: NOT RUN — HARDWARE
REQUIRED.

## Phase 4.6 (branch `claude/launcher-gpu-panel`)

Commits: `7e008ab` frame-time p95/p99 parsing; `798bdd5` 65 strings x 12
languages; `ca7b0ad` Tauri GPU tab (`src/gpuPanel.ts`); `7ea44e7` golden
classification table + probe `--all` fix (Phase 4.5's Windows CI probe output
came from the Linux detector: invalid evidence); `2e6a241` Tk GPU tab with a
Python port kept in lockstep with Rust.

Local results: frontend 102/102 (`pnpm run test`), `tsc` + `vite build`
clean; screenshots at 1400 px / 820 px / Arabic RTL without overflow; Linux
launcher 37/37 under xvfb (`/usr/bin/python3.12` here, the system Python with
Tk); crate tests + golden pass.

## Phase 4.7 (branch `claude/gpu-compatibility`)

Commits: `284927a` classification false-positive fixes (Quadro RTX, RTX A,
GTX/MX, Radeon HD 7700, UHD 630) in Rust and Python + golden (54 cases);
`5443a19` panel-vs-Play DLSS FG consistency test; `9d622b6` DXGI adapters in
high-performance order; `4726642` DXR 1.0 shown as insufficient (13
languages); `3481f90` `docs/gpu-compatibility.md`. One open issue: launcher
`hardware_info` vs `host.rs` adapter choice on multi-GPU (documented).

## Phase 5 (branch `claude/gpu-optimization`)

Commits: `8ad2182` `scripts/bench_ab.py` + bench summary additions (p95,
p99.9, shared memory, sources, unmeasured), Linux CI runs `test_bench_*.py`;
`ee0bbef` `docs/performance-profile.md`. No runtime optimization applied, no
FPS claim: everything performance-related is NOT RUN — REAL HARDWARE REQUIRED.

## Master task: Runtime GPU Sync → real 120 FPS (2026-12-15)

Order: 1 runtime GPU identity sync → 2 real-hardware validation → 3 A/B
benchmark → 4 measured optimizations → 5 native 120 FPS / frame generation.

### Stage 1 — Runtime GPU identity sync (branch `claude/runtime-gpu-sync`)

Commits: `5ae8cf4` host.rs logs `runtime adapter:` (LUID, driver, UMA, reason;
selection unchanged, unit-tested format); `e874300` crate `adapterLuid`;
`0933d59` 16 strings x 12 languages; `dce6402` Tauri "Runtime selected GPU"
section, LUID → unique-PCI matching, stale/ambiguous states, mismatch warning;
`4a1b962` Tk launcher equivalent; then docs (`docs/runtime-gpu-selection.md`).
Local: frontend 112/112, Linux launcher 41/41 under xvfb, crate tests, larp-gpu
`cargo check --tests` for `x86_64-pc-windows-msvc` (needs a temporary
`LARP_CHECK_ONLY` early return in `crates/larp-gpu/build.rs` and blake3
`features = ["pure"]` — never commit those two edits). The host.rs unit test
runs only on Windows CI.

**Merged:** PR #15 → `main` as `4ef49b4` after Windows CI (run 49530854218:
host.rs test ok, frontend 112, launcher 196) and Linux CI (run 49530854222:
Linux launcher 41) both passed. The first Windows run failed on CRLF checkout in
the host.rs lock tests; fixed in `b9d569f`.

### Stages 2–5 (branch `claude/gpu-hardware-validation`)

No physical GPU and no game files exist in this environment. Stage 2 real
tests, stage 3 A/B runs and stage 4 measured optimizations are **NOT RUN —
REAL HARDWARE REQUIRED / BLOCKED**; stage 5 can only be analysed from the code.
Do not apply optimizations without accepted A/B runs.

- `scripts/hw_report.py` records the test environment (GPU, PCI ID, driver,
  CPU, RAM, VRAM, display, game build, DXNKEL commit) as JSON for every hardware
  or A/B run; it reports `physical_gpu_present: false` here.
- `docs/hardware-validation.md`: per-vendor tables, every row
  `NOT RUN — REAL HARDWARE REQUIRED`; stage 3 BLOCKED; stage 4 nothing applied.
- `docs/native-120-analysis.md`: one simulation tick per rendered frame
  (`ingame_tick`), so 60 Hz simulation with 120 Hz rendering is not possible;
  native 120 is the experimental cap; frame generation is the recommended route.

## Next steps

1. Merge the stage 2–5 PR only with both CIs green.
2. On real hardware: run `scripts/hw_report.py`, then A1→B1→A2→B2 with
   `scripts/bench_ab.py`, and fill `docs/hardware-validation.md`.
3. On real hardware: `docs/gpu-compatibility.md` §5, `docs/performance-profile.md`
   §9, and the `runtime adapter:` line check in `docs/runtime-gpu-selection.md` §6.

## Useful commands

```bash
cargo test -p dxnkel-gpu-identity --features cli
cargo clippy --target x86_64-pc-windows-msvc -p dxnkel-gpu-identity --features cli --all-targets
cargo run -p dxnkel-gpu-identity --features cli --bin dxnkel-gpu-probe -- --all
cargo run -p dxnkel-gpu-identity --features cli --bin dxnkel-gpu-probe -- --root crates/dxnkel-gpu-identity/tests/fixtures/linux/multi-gpu
```
