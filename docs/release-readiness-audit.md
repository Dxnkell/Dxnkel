# DXNKEL — Windows EXE, Installer & Release Readiness Audit

A release-readiness audit of `Dxnkell/dxnkel`, run from a **Linux** environment.
What can be verified here (code, build/installer/CI/updater config, Linux-runnable
tests, security statics, licenses) is verified with real evidence. What requires
**Windows + a GPU** (EXE build, installer build, EXE startup, install/uninstall,
GPU/Frame-Gen/benchmark/stability/live-UX tests) is marked **NOT RUN** — never
faked. No binaries, installers, checksums or benchmark numbers are invented.

- **Date:** 2026-12-15 · **Version:** `0.7.2-dxnkel.1` (tauri.conf.json ⇄ CHANGELOG.md, consistent).
- **Environment:** Linux container. The Windows shell, D3D12 layer and GPU
  telemetry only build/run on Windows+GPU (the `check`/`release` CI, or the user's PC).

## 1. Repository audit — PASS

Audited: source (apps/larp, crates/*, launcher, backend), frontend, launcher,
runtime, GPU modules, Discord OAuth + membership, UX/design system, build system,
tests, CI/CD, installer config, updater, licenses, security.

- Release pipeline is **real, not a stub**: `.github/workflows/release.yml`
  (runs on `windows-2025`, installs NSIS, locates DXC, runs
  `scripts/build-release.ps1 -WithLinux`, verifies four artifacts exist, then
  publishes a GitHub release on a `v*` tag).
- `scripts/build-release.ps1` compiles a fresh build-ID into both executables and
  **refuses** a stale or foreign build, a dirty checkout, or a version that
  disagrees with CHANGELOG.md — production-grade anti-footgun tooling.
- `scripts/dxnkel-setup.nsi` is a complete NSIS installer: user-level
  (`RequestExecutionLevel user`, installs to `$LOCALAPPDATA` — **no admin**),
  MUI wizard, Start-menu/Desktop shortcuts, uninstaller, finish-page run.
- No dead critical modules found; no hardcoded secrets (see §7).

## 2. Windows Release build — NOT RUN

`release.yml` + `build-release.ps1` target `x86_64-pc-windows-msvc` and require
MSVC, NSIS and DXC on a Windows runner. This Linux environment cannot produce a
Windows Release build. The pipeline is configured and auditable; it executes only
on a `v*` tag (or `workflow_dispatch`) on Windows CI, or on the user's PC.

## 3. EXE generation — NOT RUN
`dxnkel.exe` and `dxnkel-launcher.exe` are built by `build-release.ps1` on
Windows. **Not produced here.** No EXE, size, SHA-256 or dependency list is
fabricated.

## 4. Installer — NOT RUN
`DXNKEL-Setup.exe` is produced from `dxnkel-setup.nsi` by NSIS on Windows. Script
audited (real install/uninstall sections); **not built here.**

## 5. Clean installation / 6. EXE startup / 14. Stability — NOT RUN
Install, uninstall, upgrade-over-install, first/again startup, crash/freeze/leak
and ≥60-min soak all require a running Windows build. **Not run here.**

## 7. Security — PASS (static) · dynamic NOT RUN

| Check | Result |
|---|---|
| Secrets / API keys in source | **PASS** — none; `DISCORD_CLIENT_SECRET` read from env (backend only), never in the launcher/EXE |
| OAuth design | **PASS** — loopback + PKCE; membership verified server-side |
| Installer privilege | **PASS** — user-level, no admin elevation requested |
| Transport | **PASS** — HTTPS; updater only accepts `vX.Y.Z-dxnkel.N` from this fork |
| Dynamic scan / fuzzing / DLL-hijack runtime test | **NOT RUN** — needs the built app |

## 8. Linux-runnable tests — PASS (real output this session)

| Suite | Command | Result |
|---|---|---|
| Launcher frontend build | `pnpm run build` (tsc + vite) | **PASS** — clean |
| Launcher frontend tests | `pnpm run test` | **PASS — 145/145** |
| Backend typecheck | `tsc --noEmit` | **PASS** — exit 0 |
| Backend tests | `node --test` | **PASS — 36/36** |
| GPU identity crate | `cargo test -p dxnkel-gpu-identity --features serde` | **PASS — 62** (58 + 1 golden + 3 fixtures) |

Platform crates (larp-gpu, larp-shader, larp-loader, …) are Windows/D3D code and
do not compile on Linux by design — they are gated to the Windows `check` CI,
which was green this session.

## 9. UX/UI — PARTIAL
Build + unit tests PASS (above); the design system, 6 themes and the new
Dashboard are code-verified. Live checks — DPI 100/125/150/200%, screen-reader
pass, per-theme WCAG 2.2 AA contrast measurement, window-resize, reduced-motion in
the running shell — are **NOT RUN** (need the Windows app). No non-functional
button was introduced.

## 10. GPU / 11–13 NVIDIA·AMD·Intel / 14 Frame Gen / 15 Benchmark — NOT RUN (live)
Vendor support is encoded in the honest capability registry (`dxnkel-gpu-identity`)
and surfaced in the Technologies tab; statuses stay `Integrated / Not benchmarked
/ Unsupported` etc. **No live FPS, Frame-Gen, latency or benchmark number is
produced** — all require Windows + a physical GPU + the game + vendor SDK DLLs.

## 12. Discord OAuth & membership — PARTIAL
Backend logic tested (36/36). A full live login → callback → token → membership →
logout round-trip needs a configured DXNKEL server, client secret and a real
Discord account: **NOT RUN here.**

## 16. License & free-forever — PASS
No Pro/Premium/paid-license/payment/paywall code or UI. GPL-3.0-or-later fork;
third-party SDKs are bring-your-own-DLL (not bundled).

## 17. GitHub Actions — PASS (config) 
`check.yml` (Windows), `linux.yml`, `backend.yml`, `release.yml` present; the
first three were green on this session's merges. `release.yml` is configured and
fires only on a `v*` tag — **not triggered** (no tag; none will be created
without your authorization).

## 18. Deliverable files
Produced here: **FULL-TEST-REPORT** (this document → PDF).
**Not produced** (require Windows build, so not fabricated): `DXNKEL.exe`,
`DXNKEL-Setup.exe`, `SHA256SUMS.txt`, `BENCHMARK-REPORT.pdf`,
`HARDWARE-COMPATIBILITY` live numbers.

## 20. Final report

| Area | Result |
|---|---|
| Repository audit | **PASS** |
| Windows Release build | **NOT RUN** |
| EXE generation | **NOT RUN** |
| Installer | **NOT RUN** |
| Clean installation | **NOT RUN** |
| EXE startup | **NOT RUN** |
| UX/UI | **PARTIAL** (build+unit PASS; live NOT RUN) |
| GPU detection | **NOT RUN** (live) |
| NVIDIA | **NOT RUN** (live) |
| AMD | **NOT RUN** (live) |
| Intel | **NOT RUN** (live) |
| Frame Generation | **NOT RUN** |
| Benchmark | **NOT RUN** |
| Discord OAuth | **PARTIAL** (backend tests PASS; live NOT RUN) |
| Server membership | **PARTIAL** (code+tests; live NOT RUN) |
| Security | **PASS** (static); dynamic NOT RUN |
| Stability | **NOT RUN** |
| GitHub Actions | **PASS** (config; check/linux/backend green) |
| Release readiness | **NOT READY FOR RELEASE** |

## Verdict: NOT READY FOR RELEASE

The strict release criteria require a built Windows Release EXE, a built installer,
the EXE opened on real Windows, verified install/uninstall, and critical features
passing real tests. In this Linux environment those are all **NOT RUN**. The
release *infrastructure* is present, audited and sound, and every Linux-runnable
test passes — but readiness can only be proven by running the Windows `release`
path on Windows+GPU. Until then: **NOT READY FOR RELEASE.** No tag, release or
merge will be created without your explicit authorization.
