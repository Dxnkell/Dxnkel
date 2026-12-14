# Dxnkel

Dxnkel is a fork of [VODKA](https://github.com/skuza-oss/vodka) by skuza, a Windows x64
compatibility layer that runs an Xbox Series title from a copy you supply. This fork starts
from VODKA v0.7.1 (`0585b40`).

**This repository contains no game files, game code, game assets, saves, caches or proprietary
SDK binaries.** Supply your own copy of the title. Dxnkel is not affiliated with the game's
developer or publisher, nor with the VODKA project.

## Changes in this fork

- **90 and 120 FPS frame-rate caps (experimental).** VODKA's frame pacing handles any interval,
  but the cap only offered 20, 30, 40 and 60. The title setting, the Windows launcher and the
  Linux launcher now also offer 90 and 120. The console title was built for 60 FPS or less, so
  check physics, scripted sequences and minigames at the higher rates.

### Reaching 120 FPS on screen

Raising the cap does not make rendering faster. On most GPUs the practical route to 120 FPS on
screen is a lower base rate with DLSS Frame Generation (RTX 20/30 through the bundled
MFG-Unlocker):

| Base cap | Frame generation | On screen |
| ---: | ---: | ---: |
| 60 | 2x | 120 |
| 40 | 3x | 120 |
| 30 | 4x | 120 |

```ini
frame_rate = 40
upscaler = dlss
upscaler_mode = quality
frame_generator = dlss
frame_generation = 3x
reflex = on
```

A higher base rate gives lower latency and fewer artifacts. For 60, 90 and 120 FPS profiles per
GPU vendor (NVIDIA, AMD Radeon, Intel Arc) and the checks to run at higher rates, see
[docs/fps-profiles.md](docs/fps-profiles.md).

## Benchmark recording

Set `LARP_BENCH_CSV` to a file path before starting the game to record what the F9 panel measures,
whether the panel is shown or not:

```powershell
$env:LARP_BENCH_CSV = 'C:\bench\native-60.csv'
.\dxnkel.exe run 'F:\Games\Xbox Series Title\game_scarlett_master.exe' --execute --console series-s
```

`native-60.csv` gets one row a second: rendered (real) and presented frame rates and the generated
rate between them, frame time, the card's busy share by the layer's count, CPU use, card memory and
the frame generator. `native-60.frames.csv` gets every rendered frame's time. Summarize and compare
runs, leaving out a warm-up:

```bash
python -B scripts/bench_summary.py native-60.csv fg-2x.csv native-120.csv --skip 15
```

Input latency is not recorded; measure it with NVIDIA FrameView (the layer sends Reflex markers) or
a high-speed camera. The variable does not invalidate the pipeline cache.

## Settings

`crates/larp-game/src/settings.rs` is the one definition of every setting: its key, choices,
environment variable and default. The runtime applies it, the Windows launcher's backend lists it,
and `crates/dxnkel-config` generates the launchers' copies from it. After adding or changing a
setting, run:

```bash
cargo run -p dxnkel-config -- generate   # writes launcher/src/generated/settings-schema.ts and the block in linux/launcher.py
cargo run -p dxnkel-config -- validate path/to/settings.ini   # lists lines the runtime would ignore
```

`cargo test -p dxnkel-config` fails while a generated copy is out of date.

## Setup, building and troubleshooting

The upstream documentation applies unchanged: see [docs/VODKA-README.md](docs/VODKA-README.md),
the [Linux guide](linux/README.md) and the [changelog](CHANGELOG.md).

## License

Dxnkel is licensed under **GPL-3.0-or-later**, the same as VODKA. See [LICENSE](LICENSE) and
[NOTICE](NOTICE). Every binary release must be published with the complete corresponding source
for that build.
