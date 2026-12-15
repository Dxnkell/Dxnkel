# DXNKEL

**DXNKEL is an experimental Windows x64 compatibility layer and gaming runtime.** It aims to run a compatible Xbox Series title on Windows using a game copy supplied by the user.

DXNKEL develops runtime, GPU, frame-pacing, launcher, hardware-detection, and performance-monitoring capabilities on top of a GPL-3.0 upstream codebase (full upstream credit in [NOTICE](https://github.com/Dxnkell/Dxnkel/blob/main/NOTICE)).

The project focuses on measurable performance, hardware compatibility, low-latency rendering, and support for modern GPU technologies from NVIDIA, AMD, and Intel.

> **Important:** DXNKEL is experimental software. Compatibility, performance, and individual GPU technology integrations depend on the actual runtime, game, hardware, drivers, and available SDKs. A feature appearing in the launcher or technology registry does not necessarily mean it has been fully integrated or verified.

**This repository does not contain game files, game code, game assets, saves, caches, or proprietary SDK binaries.** You must supply your own legally obtained game copy.

DXNKEL is not affiliated with the game's developer or publisher, Microsoft, NVIDIA, AMD, or Intel.

---

## Project goals

- Improve Xbox Series title compatibility on Windows x64.
- Develop configurable frame pacing and experimental high-refresh-rate profiles.
- Improve CPU/GPU synchronization and runtime efficiency.
- Provide hardware-aware NVIDIA, AMD Radeon, and Intel Arc capabilities.
- Evaluate modern upscaling, frame-generation, and latency-reduction technologies.
- Provide reproducible benchmark recording and performance diagnostics.
- Offer a unified desktop launcher and runtime configuration system.
- Keep the project completely free.

## Changes and DXNKEL features

### 1. Experimental 90 and 120 FPS caps

DXNKEL extends the available frame-rate cap options beyond the original 20, 30, 40, and 60 FPS choices.

The runtime and launcher configuration include experimental 90 and 120 FPS targets.

Higher frame rates do not automatically make the game render faster. The original title may have simulation, physics, scripted-event, and timing assumptions designed around 60 FPS or lower.

Higher-rate profiles must therefore be validated against actual gameplay behavior.

### 2. Frame generation and high-refresh-rate output

DXNKEL investigates supported frame-generation paths to increase displayed frame rates.

The intended architecture distinguishes:

- Real rendered frames.
- Generated frames.
- Presented frames.
- Game simulation rate.
- Display refresh rate.

Illustrative 120 Hz output targets:

| Base rendered rate | Generation multiplier | Target presentation |
|---:|---:|---:|
| 60 FPS | 2x | 120 FPS |
| 40 FPS | 3x | 120 FPS |
| 30 FPS | 4x | 120 FPS |

These are theoretical output targets, not guaranteed performance results.

Actual results depend on GPU support, frame-generation implementation, driver compatibility, game behavior, and display configuration.

Generated frames are not equivalent to additional unique game-rendered frames. Higher base rendering rates generally provide better responsiveness and can reduce interpolation artifacts.

### 3. NVIDIA technology

DXNKEL evaluates NVIDIA technologies where official SDKs, hardware support, licensing, and runtime architecture permit integration.

Technologies under evaluation include:

- NVIDIA DLSS Super Resolution.
- DLSS Frame Generation.
- DLSS Multi Frame Generation, where supported.
- NVIDIA Reflex.
- NVIDIA Streamline.
- NVIDIA RTX neural graphics technologies.
- RTX Neural Shaders.
- RTX Neural Texture Compression.
- RTX Neural Materials.
- RTX Mega Geometry.
- NVIDIA Nsight profiling tools.

The availability of a technology in this list does not imply that every feature is implemented.

Each technology must be independently evaluated for its SDK availability, hardware requirements, integration requirements, and runtime compatibility.

### 4. AMD Radeon technology

DXNKEL also evaluates AMD GPU technologies, including:

- AMD FidelityFX Super Resolution.
- FSR Frame Generation.
- AMD Fluid Motion Frames.
- Radeon GPU architecture optimizations.
- FidelityFX Ray Tracing and denoising technologies.
- AMD GPUOpen development tools.
- Radeon GPU Profiler.
- Relevant Vulkan and DirectX capabilities.

Driver-level AMD Fluid Motion Frames and application-integrated FSR Frame Generation are different technologies and must not be treated as interchangeable.

### 5. Intel Arc technology

Intel GPU support is evaluated through a separate hardware and capability layer.

Relevant technologies include:

- Intel XeSS.
- Supported XeSS frame-generation capabilities.
- Intel Arc GPU features.
- Intel graphics APIs and profiling tools.
- Architecture-specific shader and GPU optimizations.

Unsupported features must remain unavailable rather than being exposed as working options.

### 6. Unified GPU capability registry

DXNKEL maintains a hardware and technology capability system intended to identify:

- GPU manufacturer and model.
- GPU architecture.
- VRAM capacity.
- Driver version.
- Supported graphics APIs.
- Upscaling capabilities.
- Frame-generation capabilities.
- Ray-tracing support.
- Available hardware acceleration features.

The registry distinguishes technology availability from actual runtime integration and benchmark verification.

Technology statuses:

- `INTEGRATED AND VERIFIED`
- `INTEGRATED, NOT BENCHMARKED`
- `PARTIALLY IMPLEMENTED`
- `AVAILABLE, NOT INTEGRATED`
- `RESEARCH REQUIRED`
- `UNSUPPORTED`
- `NOT PUBLICLY AVAILABLE`

### 7. Runtime performance and synchronization

DXNKEL includes runtime work focused on:

- GPU identity and device synchronization.
- GPU selection and LUID mapping.
- Frame timing and pacing.
- GPU queue and synchronization behavior.
- Shader and pipeline handling.
- Resource management.
- CPU/GPU workload coordination.
- Runtime telemetry.

Optimizations must preserve rendering correctness and be validated against a measurable baseline.

### 8. Benchmark recording

DXNKEL provides benchmark recording through the runtime.

Set `LARP_BENCH_CSV` before launching the game:

```powershell
$env:LARP_BENCH_CSV = 'C:\bench\native-60.csv'
.\dxnkel.exe run 'F:\Games\Xbox Series Title\game_scarlett_master.exe' --execute --console series-s
```

The benchmark recorder can produce:

- Real rendered frame rate.
- Presented frame rate.
- Generated frame rate.
- Frame time.
- GPU busy share reported by the runtime.
- CPU usage.
- GPU memory usage, where available.
- Frame-generator information.

A separate `.frames.csv` file records individual rendered-frame timing.

Summarize and compare benchmark runs while excluding warm-up:

```powershell
python -B scripts/bench_summary.py native-60.csv fg-2x.csv native-120.csv --skip 15
```

Input latency is not directly recorded by this CSV pipeline. Where supported, use NVIDIA FrameView and Reflex markers or an appropriate external measurement method.

Benchmark results must distinguish real rendered frames from generated and presented frames.

Do not interpret synthetic results as proof of real-game performance.

### 9. Centralized settings system

`crates/larp-game/src/settings.rs` is the authoritative definition of runtime settings, including:

- Setting keys.
- Available choices.
- Environment variables.
- Default values.

The runtime and launcher configuration are generated from this central definition.

After changing a setting, regenerate the launcher schemas:

```bash
cargo run -p dxnkel-config -- generate
```

Validate an existing configuration:

```bash
cargo run -p dxnkel-config -- validate path/to/settings.ini
```

Run the configuration tests:

```bash
cargo test -p dxnkel-config
```

Generated files must remain synchronized with the authoritative settings definition.

---

## Launcher

DXNKEL includes Windows and Linux launcher development.

The launcher is designed to provide:

- Runtime configuration.
- GPU and hardware information.
- Performance settings.
- Technology availability.
- Benchmark access.
- Account and authentication functionality.
- Language and theme preferences.
- Update and diagnostic workflows.

A visible launcher option must not be considered functional unless the corresponding runtime or backend implementation exists.

## Account and free access

DXNKEL is intended to remain completely free.

There are no paid Pro features, subscriptions, paid licenses, or payment walls.

Where protected account access is enabled, the authentication model requires:

1. Discord OAuth2 authentication.
2. Verification of membership in the official DXNKEL Discord server.

Authentication and server membership are separate checks. Membership must be verified by the backend, not trusted from a launcher-side setting.

Production deployment requires correctly configured Discord application credentials, server ID, backend URL, and official invite URL.

## Build and validation

Build and test the project using the documented upstream instructions and DXNKEL-specific scripts.

Relevant project areas include:

- Rust runtime crates.
- Windows launcher.
- Linux launcher.
- Backend services.
- GPU technology registry.
- Benchmark tooling.
- CI workflows.
- Installer and release scripts.

A successful unit test or CI build does not prove that the game runs correctly.

A Windows executable must be built and tested in a genuine Windows environment or Windows CI.

Real GPU performance requires compatible physical hardware and reproducible measurements.

## Current verification status

DXNKEL development reports distinguish implemented functionality from unverified functionality.

| Area | Verification requirement |
|---|---|
| Runtime | Source inspection and automated tests |
| Launcher | Build, startup, and functional UI tests |
| GPU detection | Real hardware validation |
| NVIDIA technologies | SDK and runtime integration tests |
| AMD technologies | SDK and runtime integration tests |
| Intel technologies | Hardware and API validation |
| Frame generation | Real rendered/presented frame measurements |
| Performance | Repeatable A/B benchmarks |
| Windows distribution | Windows EXE and installer tests |
| Discord access | OAuth and server-membership end-to-end tests |
| GTA 6 compatibility | Actual game execution and gameplay validation |

**GTA 6 compatibility and real-world performance must not be considered verified without corresponding tests on the actual game and supported hardware.**

For the latest verified status, consult the project's engineering reports and CI results.

## Documentation

- [Upstream credits & third-party licenses (NOTICE)](https://github.com/Dxnkell/Dxnkel/blob/main/NOTICE)
- [FPS profiles](https://github.com/Dxnkell/Dxnkel/blob/main/docs/fps-profiles.md)
- [Linux launcher guide](https://github.com/Dxnkell/Dxnkel/blob/main/linux/README.md)
- [Changelog](https://github.com/Dxnkell/Dxnkel/blob/main/CHANGELOG.md)

## Official technology resources

**NVIDIA**
- [NVIDIA Developer](https://developer.nvidia.com/)
- [NVIDIA Streamline](https://developer.nvidia.com/streamline)
- [NVIDIA RTX](https://developer.nvidia.com/rtx)
- [NVIDIA GitHub](https://github.com/NVIDIA)

**AMD**
- [AMD GPUOpen](https://gpuopen.com/)
- [AMD Developer](https://www.amd.com/en/developer.html)
- [AMD GPUOpen GitHub](https://github.com/GPUOpen-Effects)

**Intel**
- [Intel Developer](https://www.intel.com/content/www/us/en/developer/overview.html)
- [Intel GitHub](https://github.com/intel)

## License and attribution

DXNKEL is licensed under **GPL-3.0-or-later**.

See:

- [LICENSE](https://github.com/Dxnkell/Dxnkel/blob/main/LICENSE)
- [NOTICE](https://github.com/Dxnkell/Dxnkel/blob/main/NOTICE)

DXNKEL is a GPL-3.0 project built on upstream free software. Upstream attribution and applicable third-party licenses are preserved in [NOTICE](https://github.com/Dxnkell/Dxnkel/blob/main/NOTICE), [LICENSE](https://github.com/Dxnkell/Dxnkel/blob/main/LICENSE), and `docs/`.

Every binary release must be accompanied by the complete corresponding source code required by the GPL-3.0-or-later license.

DXNKEL does not include proprietary game content or proprietary SDK binaries.

---

**DXNKEL — Free, experimental, hardware-aware gaming compatibility and performance runtime.**
