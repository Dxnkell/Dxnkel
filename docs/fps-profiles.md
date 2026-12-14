# FPS profiles: 60, 90 and 120

These profiles only combine existing settings. Copy one block into `settings.ini` (or set the
matching `LARP_*` variables) and restart the game. The keys and values come from
`crates/larp-game/src/settings.rs`.

## What limits the frame rate

| Limit | Where | Can it change? |
| --- | --- | --- |
| Frame-rate cap (`frame_rate`) | Title field `video.frameRateLimit` (`0x660`), written by the layer | Yes: 20, 30, 40, 60, and experimental 90 and 120 |
| The title's frame interval request | `set_interval` in `crates/larp-gpu/src/frame.rs` | Above 60, the title's 60 Hz request is replaced by the cap. Longer requests (30 FPS scenes) are kept |
| VSync (`LARP_VSYNC=1`) | `present_params` in `crates/larp-gpu/src/host.rs` | Off by default. When on, the rate stops at the display's refresh rate |
| The title's game clock | Inside the title: its least time step follows the cap | Not changed by the layer. Behaviour above 60 is untested |
| GPU and CPU time | Everything else | Only by lowering the work: upscaler mode, ray tracing, preset |

`frame_rate` caps **rendered** frames. Frame generation adds frames on top. In the F9 panel the
large number is the rendered rate and the green number in brackets is the presented rate with
frame generation.

## Profiles

A display of 120 Hz or more is needed for 90 and 120. With a variable refresh display (G-SYNC,
FreeSync) leave VSync off. With a fixed 60 Hz display, VSync holds the rate at 60.

### 60 FPS: stable

Every GPU. Native rendering, no frame generation.

```ini
frame_rate = 60
upscaler = dlss          ; fsr on AMD, xess on Intel Arc
upscaler_mode = quality
frame_generation = off
reflex = on              ; NVIDIA only
```

### 90 FPS: high (experimental)

Needs a GPU that renders above 60 on its own. Check the game's behaviour (see below).

```ini
frame_rate = 90
upscaler = dlss          ; fsr on AMD, xess on Intel Arc
upscaler_mode = balanced
frame_generation = off
reflex = on              ; NVIDIA only
```

### 120 FPS on screen with frame generation (recommended route to 120)

The game renders at 60 and frame generation doubles it. Cap stays at 60, so the game's own clock
runs as tested.

| GPU | Frame generator | Notes |
| --- | --- | --- |
| NVIDIA RTX 40/50 | `dlss` | Native DLSS Frame Generation |
| NVIDIA RTX 20/30 | `dlss` | Through MFG-Unlocker (install under Runtimes) |
| AMD Radeon RDNA 2/3/4 | `fsr` | AMD FidelityFX SDK 2.4.0 (install FSR under Runtimes) |
| Intel Arc | `xess` | Install Intel XeSS under Runtimes |

```ini
frame_rate = 60
upscaler = dlss          ; fsr on AMD, xess on Intel Arc
upscaler_mode = quality
frame_generator = dlss   ; fsr on AMD, xess on Intel Arc
frame_generation = 2x
reflex = on              ; NVIDIA only
```

On slower GPUs, `frame_rate = 40` with `frame_generation = 3x`, or `30` with `4x`, also reaches
120 on screen with DLSS. Latency and artifacts grow as the base rate drops. Check which
multipliers your frame generator offers in the launcher.

### 120 FPS rendered (experimental)

Only on hardware that renders above 100 FPS without frame generation.

```ini
frame_rate = 120
upscaler = dlss          ; fsr on AMD, xess on Intel Arc
upscaler_mode = performance
frame_generation = off
reflex = on              ; NVIDIA only
```

## Checks after enabling 90 or 120

The console title was built for 60 FPS or less. Before relying on 90 or 120, compare against 60
on the same save:

- Log: `frame interval: asked by the title` shows about 11.1 ms (90) or 8.3 ms (120).
- F9: rendered rate, frame time and 1% low over 60 seconds in the same spot.
- Game speed: a timed in-game action (a clock, a walk between two points) takes the same real
  time at 60 and 120.
- Physics: driving, ragdolls, falling objects and vehicle handling.
- Animation: cutscenes, lip sync and NPC movement.
- Minigames and timed prompts.
- Image: no new flicker, ghosting or missing effects.

If any of these differs from 60, use the frame generation route instead.
