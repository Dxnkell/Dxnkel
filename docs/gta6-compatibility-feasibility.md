# GTA 6 Xbox → Windows compatibility: feasibility matrix and roadmap

_Last reviewed: 2026-12-15. This is an engineering feasibility audit grounded in
the current source tree. No GTA 6 target build exists in this environment, so
every "does the title actually run" cell is **Requires physical testing** and no
compatibility with GTA 6 is claimed._

> **Scope.** DXNKEL is the compatibility platform; GTA 6 is a target
> application. Improving the launcher or the release pipeline is **not** GTA 6
> compatibility. This document audits which platform layers exist, which are
> partial, and which are missing or blocked — it does not assert that any
> specific title boots.
>
> **Legality and security.** DXNKEL runs a legally obtained title's own
> executable. It does not bypass DRM, authentication or platform security: the
> console license is the game's own and is answered as an offline console would
> (`crates/larp-hle/src/modules/xstore.rs`, `xuser.rs`). Original game files are
> never redistributed. GPL and third-party notices are preserved.

## 1. Architecture: how an Xbox title runs

Evidence from the source tree:

- **CPU / machine code.** Xbox Series X|S executables are x86-64 PE32+ images
  built for a Zen 2 CPU (`crates/larp-pe/src/lib.rs`, `crates/larp-loader/src/lib.rs`).
  They run **natively**, with no instruction translation. Special instructions
  are handled at the host (`crates/larp-loader/src/console_insn.rs`: `rdpru` →
  `QueryPerformanceCounter`).
- **Image loading.** `larp-loader` maps a lightly patched copy (marked as a DLL,
  entry point / import directory removed, TLS callbacks detached) so the Windows
  loader relocates it and registers unwind tables, then resolves imports itself
  (`prepare.rs`, `relocate.rs`, `resolve.rs`, `tls.rs`).
- **System API surface (HLE).** `larp-hle` implements the console API. Each
  imported DLL is classed as: a Windows API set shared with PC (host
  pass-through, overridden where console behaviour differs), a console-only
  system DLL (implemented in `modules/`), or anything else (an
  unimplemented-import stub). Resolution order: local implementation → host (if
  `HostPolicy` allows) → `Missing`.
- **Graphics.** `d3d12_xs.dll` is implemented by `modules/d3d12x.rs` on top of
  the full D3D12 translation layer in `crates/larp-gpu`; texture layout
  (`xg_xs.dll`) by `modules/xg.rs`; shaders by `crates/larp-shader`.

## 2. Compatibility matrix

Legend: **Supported** (implemented and used) · **Partial** (implemented for the
known surface; unknown imports stub out) · **Missing** · **Blocked** ·
**Requires physical testing** (needs a real GTA 6 build + hardware).

| Area | Layer / evidence | Status |
|---|---|---|
| Executable / binary format (PE32+) | `larp-pe` (read-only parser), `larp-loader/prepare.rs` | **Supported** |
| CPU architecture & instructions | Zen 2 x86-64, native; `console_insn.rs` for special insns | **Supported** |
| Image relocation, TLS, unwind | `larp-loader/relocate.rs`, `tls.rs`, `stacks.rs` | **Supported** |
| Import resolution | `larp-loader/resolve.rs`, `larp-hle` resolution order | **Supported** (unknown imports → `Missing` stub) |
| OS API dependencies (shared Win API sets) | `larp-hle/modules/kernel.rs`, host pass-through | **Partial** |
| Console-only system APIs | `larp-hle/modules/*` (xgameruntime, xmem, xg, xasync, …) | **Partial** (per-DLL; see §3) |
| Graphics API translation (D3D12) | `modules/d3d12x.rs` + `crates/larp-gpu` | **Partial** |
| D3D12 feature requirements (FL12_0, SM 6.6, enhanced barriers) | `host.rs checked_device` | **Supported** (device gate); title use **Requires physical testing** |
| Shader model / translation (Wave64) | `crates/larp-shader/src/emit/lower.rs` | **Partial** |
| GPU resource semantics / texture layout | `modules/xg.rs`, `larp-gpu` | **Partial** |
| Memory layout & allocation | `modules/xmem.rs` | **Partial** |
| Synchronization semantics | `larp-gpu` fences (`fence.rs`, `queue.rs`), `modules/waits.rs`, `kernel.rs` | **Supported** |
| Filesystem behaviour (virtual drives) | `modules/files.rs`, `storage.rs`, `xpackage.rs` | **Supported** |
| Audio (decode, HAL, DSP, MF) | `modules/apu.rs`, `audio.rs`, `dsp.rs`, `media.rs` | **Partial** |
| Input devices / controllers | `modules/gameinput.rs` | **Supported** |
| Windowing & presentation | `modules/display.rs` + `larp-gpu` swap chain | **Supported** |
| Threading & scheduling / affinity | `larp-loader/threads.rs`, `modules/placement.rs` | **Supported** |
| Required runtime libraries | `xgameruntime.rs`, `xgame.rs`, `xuser.rs`, `xsystem.rs`, `xpackage.rs` | **Partial** |
| DirectStorage | `modules/dstorage.rs` (`XCRDAPI.dll`) | **Partial** |
| Networking | `modules/net.rs`, `xnetworking.rs` (offline: loopback only) | **Partial** (offline by design) |
| Save data | `modules/xgamesave.rs`, `storage.rs` | **Partial** |
| License / DRM (offline console answer) | `modules/xstore.rs`, `xuser.rs` — no bypass | **Supported** (as offline console; not a crack) |
| **GTA 6 title actually boots and renders** | no target build present | **Requires physical testing** |
| GTA 6 specific imports / behaviours | unknown until the build is parsed | **Blocked** (needs the build) |

## 3. The real blocker

Every platform layer above is generic to Xbox Series titles. **What is unknown
is GTA 6's specific import set and runtime behaviour**, which can only be learned
by parsing the real executable with `larp-pe` and running it. Concretely:

1. Unknown console imports GTA 6 uses that no `modules/*` implements yet →
   `Missing` stubs → the title fails at resolve or at first call.
2. Shader constructs GTA 6 emits that `larp-shader` does not yet lower.
3. D3D12 usage patterns (`d3d12_xs.dll` paths) not yet covered by `d3d12x.rs`.
4. Memory/texture-layout assumptions beyond what `xmem`/`xg` model.

None of these can be enumerated without the build. This is why GTA 6
compatibility is **Blocked / Requires physical testing**, independent of how
complete the platform looks.

## 4. Incremental roadmap (smallest meaningful milestone first)

Each milestone is gated on having a real, legally obtained build; none claims the
game runs.

1. **M0 — Static parse.** Run `larp-pe` over the target build: list every
   imported DLL and symbol; diff against implemented `modules/*`. Output: a
   concrete `Missing`-import report. _(Needs the build; no hardware.)_
2. **M1 — Load without execution.** `larp-loader prepare()` + map the image;
   confirm relocation, TLS, unwind register cleanly. _(Needs the build.)_
3. **M2 — Reach first frame.** Resolve imports; stub/implement the smallest set
   of `Missing` console APIs to get past init to the first `d3d12_xs` device
   creation. _(Needs the build + GPU.)_
4. **M3 — Render a frame.** Cover the D3D12/shader paths the title's first frame
   needs; capture it. _(Needs the build + GPU.)_
5. **M4 — Playable scene, correct timing.** Frame pacing, input, audio, saves
   over a short play session; compare behaviour against the console. _(Needs the
   build + GPU + long-session validation.)_

Prioritise M0 — it is the only step that needs neither hardware nor rendering and
turns "unknown" into a concrete, enumerable work list.

## 5. What this audit does not do

- It does not claim GTA 6, or any specific title, runs. No title was tested.
- It records no FPS, latency or performance numbers (none were measured).
- It adds no capability the runtime does not already have; it documents the
  existing platform against the compatibility requirements.
