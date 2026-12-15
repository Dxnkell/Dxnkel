# DXNKEL handoff — Phase 4.5 → 5

Resume point for a new session. Read this first, then check `git status`,
the open pull requests and the latest CI runs before doing anything.

_Last updated: 2026-12-15 (Phase 4.6, PR open)._

## Approved plan (one continuous task)

1. Phase 4.5 — Linux GPU detection — **merged (#11, 10253dc)**
2. Phase 4.6 — launcher GPU panel (Tauri + Tk, 13 languages) — **in review (PR open)**
3. Phase 4.7 — AMD / NVIDIA / Intel compatibility validation — not started
4. Phase 5 — GPU optimization engine and benchmark — not started

Rules in force: one branch and one PR per phase; separate commits; merge only
when **both** Windows and Linux CI are green; never report simulated tests as
real-hardware tests (`NOT RUN — HARDWARE REQUIRED`); never claim unmeasured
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

## Next steps

1. Wait for the Phase 4.6 PR CI (Windows + Linux); fix failures; merge.
2. Phase 4.7 known classification bugs to fix (found during 4.5):
   - "Quadro RTX 4000/5000" match `RTX 40`/`RTX 50` and become Ada/Blackwell.
   - Bare "7700/7600" match "Radeon HD 7700" (GCN) as RDNA 3.
4. Phase 5: profiling report first; benchmark recorder (p95/p99, 0.1% low,
   per-metric source/availability); A/B tooling; settings in `dxnkel-config`
   default off. No runtime optimization without a measurement.

## Useful commands

```bash
cargo test -p dxnkel-gpu-identity --features cli
cargo clippy --target x86_64-pc-windows-msvc -p dxnkel-gpu-identity --features cli --all-targets
cargo run -p dxnkel-gpu-identity --features cli --bin dxnkel-gpu-probe -- --all
cargo run -p dxnkel-gpu-identity --features cli --bin dxnkel-gpu-probe -- --root crates/dxnkel-gpu-identity/tests/fixtures/linux/multi-gpu
```
