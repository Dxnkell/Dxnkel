# DXNKEL handoff — Phase 4.5 → 5

Resume point for a new session. Read this first, then check `git status`,
the open pull requests and the latest CI runs before doing anything.

_Last updated: 2026-12-15 (Phase 4.5, PR open)._

## Approved plan (one continuous task)

1. Phase 4.5 — Linux GPU detection — **in review (PR open)**
2. Phase 4.6 — launcher GPU panel (Tauri + Tk, 13 languages) — not started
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

## Next steps

1. Wait for the Phase 4.5 PR CI (Windows + Linux); fix failures; merge.
2. Phase 4.6 on `claude/launcher-gpu-panel` from the new `main`:
   - Tauri: GPU cards from `gpu_identity` (13 locale catalogs in
     `launcher/src/locales/*.ts` + English base), `node --test` tests,
     `pnpm run build`.
   - Tk (`linux/launcher.py`): Python sysfs reader using the same fixtures in
     `crates/dxnkel-gpu-identity/tests/fixtures/linux/*/expected.json`, plus a
     Python port of the classifier kept in lockstep by a golden file generated
     from the Rust crate.
3. Phase 4.7 known classification bugs to fix (found during 4.5):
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
