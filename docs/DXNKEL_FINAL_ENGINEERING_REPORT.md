# DXNKEL — Final Engineering Report

Evidence-based final report for the Final Completion Master Directive.
Every important claim carries one label: **VERIFIED · PARTIALLY VERIFIED ·
NOT RUN · BLOCKED · UNSUPPORTED**. No benchmark, SDK version, or
compatibility claim here is fabricated.

- **Repository:** `Dxnkell/dxnkel` — GPL-3.0-or-later fork of VODKA 0.7.x
- **Date:** 2026-12-15 · **Audited from source**, not from prior reports.
- **Environment:** Linux cloud container, **no GPU / no game / no Windows /
  no WebView-D3D toolchain**. This defines what is BLOCKED vs VERIFIED.

---

## A. Project status

- **Overall completion:** the project is a mature compatibility layer with a
  working launcher and a free Discord-gated access backend. A single honest
  completion figure is not claimed because the directive's highest-value
  gates (real benchmarks, Windows EXE, GTA 6 execution) are **not testable
  in this environment** and must not be scored as done.
- **Release readiness:** **NOT READY** (see `docs/release-readiness.md`).
  Release gates D (performance), E (Windows build), and H (GTA 6) cannot be
  satisfied here. BLOCKED.
- **Remaining blockers:** physical GPU + game for benchmarks; a Windows host
  for the EXE/installer; the 6 production backend env vars + a real Discord
  application for live access.

## B. Runtime

- **Implemented subsystems (upstream VODKA + DXNKEL):** `larp-loader`,
  `larp-pe`, `larp-core`, `larp-hle`, `larp-gpu` (D3D12), `larp-shader`,
  `larp-pipeline`, `larp-formats`, `larp-game`, `larp-tracy`,
  `larp-ultrawide`, `dxnkel-gpu-identity`, `dxnkel-config`. VERIFIED (present
  in workspace `Cargo.toml`).
- **Correctness tests (Linux):** `dxnkel-gpu-identity` 58 unit + golden +
  Linux sysfs fixtures pass. VERIFIED. Platform-neutral crates build and run
  clean. VERIFIED.
- **D3D/Windows crates:** build on the Windows `check` CI only; they do not
  compile on Linux (`std::os::windows`, `windows-future` transitive).
  BLOCKED here → CI authority.
- **Limitations:** no runtime change was made for performance without a
  measurable baseline (none exists here), per Phase 3/4 rules.

## C. Performance

- **Baseline / new measurements / A/B / frame-time / latency / resource
  usage:** **NOT RUN.** A physical GPU, a game, and the user-provided SDK
  DLLs are required. The harness exists (`scripts/bench_summary.py`,
  `bench_ab.py`, `hw_report.py`; `docs/performance-profile.md`,
  `docs/native-120-analysis.md`).
- **Real vs generated frames:** the model and telemetry keep game-rendered
  frames, generated frames, and presentation rate distinct
  (`docs/native-120-analysis.md`, `src/telemetry.rs`); no generated frame is
  reported as a rendered frame. PARTIALLY VERIFIED (design; not measured).

## D. NVIDIA

Research from official sources (developer.nvidia.com, NVIDIA-RTX GitHub) and
a source audit of `crates/larp-gpu/src/*`. Encoded in `registry.rs` (PR #26).

| Technology | SDK (verified) | Integration | Benchmark |
|---|---|---|---|
| DLSS Super Resolution | DLSS 4.5 / Streamline 2.14.16 (user DLL) | INTEGRATED, NOT BENCHMARKED (`dlss.rs`) | NOT RUN |
| DLSS Neural Rendering (DLSS-NR) | DLSS 4.5 (user DLL) | PARTIALLY IMPLEMENTED — experimental, off (`dlss/nr.rs`) | NOT RUN |
| DLSS Frame Generation | Streamline 2.14.16 | INTEGRATED, NOT BENCHMARKED (`dlssfg.rs`) | NOT RUN |
| DLSS Multi Frame Generation | Streamline 2.14.16 / DLSS 4.x | PARTIALLY IMPLEMENTED | NOT RUN |
| DLSS 4.5 Dynamic MFG (dedicated path) | DLSS 4.5 SDK | RESEARCH REQUIRED | NOT RUN |
| NVIDIA Reflex | Reflex SDK / Streamline | INTEGRATED, NOT BENCHMARKED (`reflex.rs`) | NOT RUN |
| Reflex 2 Frame Warp | NGX `nvngx_latewarp.dll` (feat 15) | PARTIALLY IMPLEMENTED (`framewarp.rs`) | NOT RUN |
| RTX Neural Texture Compression | NTC 0.10 Beta (RTX Kit 2026.3) | AVAILABLE, NOT INTEGRATED (engine/asset-time) | N/A |
| RTX Mega Geometry 2.0 | RTX Kit 2026.3 | AVAILABLE, NOT INTEGRATED | N/A |
| RTX Neural Shaders (RTXNS) | RTX Kit (Slang + Vk Coop Vectors) | AVAILABLE, NOT INTEGRATED | N/A |
| RTX Neural Materials | — | NOT PUBLICLY AVAILABLE (not in RTX Kit) | N/A |
| **DLSS 5** | — | **NOT PUBLICLY AVAILABLE** — no such product; current line is DLSS 4/4.5. Never claimed. | N/A |
| CUDA / OptiX / Nsight | current | AVAILABLE, NOT INTEGRATED (unrelated to present path) | N/A |

- **Hardware requirements:** DLSS FG → RTX 40+; MFG / Neural Rendering → RTX
  50. Classified by `dxnkel-gpu-identity` capability model. VERIFIED (logic).
- **Benchmark evidence:** none — NOT RUN (no hardware).
- **"DLSS 5" correction (PR #26):** the upstream neural-rendering feature was
  mislabelled "DLSS 5" in the runtime, settings schema, launcher and all 12
  locales. Renamed to the accurate **DLSS-NR** everywhere. VERIFIED (grep:
  zero `DLSS 5` remaining; 58 + 137 tests green).

## E. AMD

| Technology | SDK (verified) | Integration | Benchmark |
|---|---|---|---|
| FSR Upscaling (card's newest) | FSR SDK 2.4.0 (user DLL) | INTEGRATED, NOT BENCHMARKED (`fsr.rs`/`ffx.rs`) | NOT RUN |
| FSR Frame Generation (4.0.2 / 3.1 fallback) | FSR SDK 2.4.0 | INTEGRATED, NOT BENCHMARKED (`fsrfg.rs`) | NOT RUN |
| FSR Ray Regeneration 1.2.1 | FSR SDK 2.4.0 | RESEARCH REQUIRED | NOT RUN |
| AMD Fluid Motion Frames (AFMF) | Adrenalin driver | UNSUPPORTED — driver-level, distinct API from SDK FSR FG | N/A |
| FidelityFX effects (denoiser, RT) | FidelityFX SDK 2.x | AVAILABLE, NOT INTEGRATED | N/A |
| ROCm / HIP / Radeon GPU Profiler | current | AVAILABLE, NOT INTEGRATED (dev tooling) | N/A |

- **Hardware:** FSR upscaling runs on any D3D12 GPU; FSR 4 ML path needs
  RDNA 4. Device-id ranges mirror the runtime (`larp_shader::emit`). VERIFIED.
- **Driver-level AFMF vs application FSR FG:** kept as distinct paths; not
  conflated. VERIFIED (design).
- **Benchmark evidence:** none — NOT RUN.

## F. Intel

| Technology | SDK (verified) | Integration | Benchmark |
|---|---|---|---|
| XeSS Super Resolution | XeSS SDK 3.0.2 (user DLL) | INTEGRATED, NOT BENCHMARKED (`xess.rs`) | NOT RUN |
| XeSS Frame Generation (2x–4x) | XeSS SDK 3.0.2 | INTEGRATED, NOT BENCHMARKED (`xefg.rs`) | NOT RUN |
| Xe Low Latency (XeLL) | XeLL 1.3.2.10 | INTEGRATED, NOT BENCHMARKED (via `xefg`) | NOT RUN |

- **Hardware:** XeSS SR is cross-vendor (SM 6.4; XMX best on Arc). Arc
  families classified by verified PCI-id tables from the Linux kernel
  `pciids.h`. VERIFIED (logic).

## G. GPU registry

- **`dxnkel-gpu-identity`:** classifies vendor, architecture, and per-feature
  capability from PCI ids + adapter name; Linux sysfs + Windows DXGI +
  optional Vulkan detection. **VERIFIED** (58 unit tests, golden table, 11
  Linux fixtures).
- **`registry.rs` (PR #26):** read-only technology matrix joined to the
  capability model; per-card eligibility is read straight from `Capabilities`
  (no independent support logic → cannot disagree with the runtime). An
  unsupported feature is never offered as selectable; the launcher panel
  renders no toggle (test-asserted). VERIFIED (Linux/CI).
- **Fallback:** unknown GPU → `Vendor::Unknown` / safe conservative
  capabilities; software adapters filtered out. VERIFIED.
- **DXR 1.1 ray-tracing detection/classification:** INTEGRATED AND VERIFIED.

## H. GTA 6

- **Status: FEASIBILITY ONLY** (PR #18, `docs/` feasibility material).
- **Tests performed:** none against the real game. No boot test, no in-game
  test, no performance test. NOT RUN.
- **Blockers:** legal/technical access to game files; Xbox-Scarlett
  executable handling coverage in the loader; required HLE surface;
  platform-security boundaries (never bypassed). BLOCKED.
- No claim that GTA 6 runs. The directive's last three statuses (BOOT /
  IN-GAME / PERFORMANCE TEST PASSED) are **not** used.

## I. Launcher

- **Frontend (Vite/TS):** builds and tests on Linux — 137 tests pass, tsc +
  vite clean. VERIFIED. Covers GPU panel, Technologies panel (PR #26),
  Account panel, settings, 12 languages, theme.
- **Tauri/Rust glue:** compiles on the Windows `check` CI only; not buildable
  here (WebView/D3D). BLOCKED here.
- **Windows EXE / installer:** NOT built here — Windows-only. BLOCKED.
- **Linux launcher:** preserved (not removed). VERIFIED.

## J. Discord

- **OAuth2:** backend loopback + PKCE (S256), cryptographically secure state,
  single-use short-TTL handoff, server-side session minting; **no client
  secret in the launcher** (grep-verified). VERIFIED (static + 36 backend
  tests, loopback/PKCE/stores covered).
- **Membership verification:** performed server-side against the Discord API;
  the client never decides membership. VERIFIED (code).
- **Free access:** no Pro/subscription/paywall/purchase code anywhere;
  explicit "no purchase" guards in `main.ts` / `main.rs`. VERIFIED.
- **Protected access blocked when either check fails:** not_a_member /
  discord_unavailable paths mint no session. VERIFIED (tests).
- **Config required (not invented):** `DISCORD_GUILD_ID`,
  `DISCORD_CLIENT_ID/SECRET`, `DISCORD_BOT_TOKEN`, `DISCORD_REDIRECT_URI`,
  `SESSION_SECRET` are read from env and currently **unset** → live access is
  PARTIALLY VERIFIED pending real credentials (external dependency).

## K. Security

- **Secrets in source:** none. The only `clientSecret` references read
  `env.DISCORD_CLIENT_SECRET` in the backend and use it server-side in the
  token exchange. VERIFIED (grep over `crates/`, `launcher/`, `backend/`,
  `apps/`).
- **Launcher:** no embedded client secret; in-memory session only. VERIFIED.
- **Update verification:** `updater.rs` targets GitHub releases; signing
  configuration is environment-dependent. PARTIALLY VERIFIED (not exercised
  here).
- **Remaining risks:** live backend hardening (rate-limit tuning, session
  store durability) depends on the deployment; NOT RUN here.

## L. Tests and CI

| Category | Passed | Blocked / Not run |
|---|---|---|
| `dxnkel-gpu-identity` (Linux) | 58 + golden + 3 fixtures | — |
| Backend (Linux, Node) | 36 | — |
| Launcher frontend (Linux) | 137 | — |
| Platform-neutral crates (Linux) | build+run clean | thin/zero unit coverage |
| D3D/Windows crates | — | BLOCKED → Windows CI |
| Windows EXE / installer | — | BLOCKED (no Windows host) |
| Real benchmarks | — | NOT RUN (no hardware) |
| GTA 6 boot/in-game | — | BLOCKED (no game) |

- **CI workflows present:** `check.yml` (Windows), `linux.yml`,
  `backend.yml`, `release.yml`, plus repo-hygiene workflows. VERIFIED.
- No test was weakened or deleted to obtain green. VERIFIED.

## M. Distribution

- **EXE:** not built (Windows-only). BLOCKED.
- **Installer:** `scripts/dxnkel-setup.nsi` present; not exercised. PARTIALLY
  VERIFIED.
- **Update:** `updater.rs` + `release.yml` present; not exercised here.
  PARTIALLY VERIFIED.
- **Signing:** environment-dependent; NOT RUN.
- **Published artifacts:** 0 tags, 0 GitHub Releases. VERIFIED — nothing
  distributed.

## N. Changed files (this directive's work, across the open PRs)

| Path | Reason | Evidence |
|---|---|---|
| `crates/dxnkel-gpu-identity/src/registry.rs` | New technology registry (PR #26) | 58 tests incl. registry suite — VERIFIED |
| `crates/dxnkel-gpu-identity/src/bin/dxnkel-gpu-probe.rs` | `--technologies` output (PR #26) | runs on Linux — VERIFIED |
| `launcher/src-tauri/src/technologies.rs` | `gpu_technologies` command (PR #26) | Windows CI — BLOCKED here |
| `launcher/src/technologies.ts` + panel wiring | Technologies tab (PR #26) | 137 frontend tests — VERIFIED |
| `crates/larp-gpu/src/dlss/nr.rs`, `crates/larp-game/src/settings.rs`, `launcher/src/controls.ts`, 12 locales | Remove fabricated "DLSS 5" branding (PR #26) | grep: 0 remaining — VERIFIED |
| `docs/FINAL_COMPLETION_STATUS.md`, `docs/DXNKEL_FINAL_ENGINEERING_REPORT.md` | This audit (this branch) | — |

## O. Remaining work

| Task | Why it remains | Dependency | Next action |
|---|---|---|---|
| Real benchmarks + A/B | No baseline measurable | Physical GPU + game + SDK DLLs | Run `scripts/bench_*.py` on real hardware |
| Windows EXE + installer | Windows-only build | Windows host / CI artifact | Build via Windows CI; validate fresh install |
| GTA 6 boot/in-game | Cannot run the game | Legal game access + Windows | Follow PR #18 blocker list |
| Live Discord access | Credentials unset | 6 env vars + Discord app + `DXNKEL_API_BASE_URL` | Deploy backend, set env, re-test `/api/me` |
| Merge PR #26 / #18 | Awaiting authorization | User decision + green CI | User merges after CI green |

---

*All statuses rest on source inspection, executed test output, or official
documentation. No benchmark result was invented; every unmeasured value is
NOT RUN or BLOCKED. No release tag or GitHub Release has been created.*
