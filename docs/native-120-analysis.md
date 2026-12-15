# Native 120 FPS and frame generation: architecture analysis (stage 5)

_Last reviewed: 2026-12-15. Analysis from the source only; nothing here was
measured. All test results are NOT RUN — REAL HARDWARE REQUIRED._

## 1. What the code shows

| Element | Evidence | Meaning |
|---|---|---|
| One simulation tick per frame | `crates/larp-game/src/hooks.rs:1184` `frame_game_state_ingame_tick_q`: "one frame of the game in play, on the title's update thread … reads the pads, the game updates, waits for the render thread and builds the frame's draws" | Each rendered frame is produced inside one update tick: simulation and render are 1:1. |
| Update / render threads | same hook: the update thread waits for the render thread; `frame_post_frame_token` is posted by the render thread at the start of each of its frames | The render thread cannot start a frame without the update thread's tick. |
| Frame pacing | `crates/larp-gpu/src/frame.rs`: a clock "ticking once per interval"; the title "is paced by a blocking wait for the flip before each present" | The frame (and therefore tick) rate is the interval the clock runs at. |
| Interval | `frame.rs` `effective_interval_us`: the title asks 16,667 µs; with `frame_rate` above 60 that request is replaced by the cap; longer requests (30 FPS scenes) are kept | A 120 cap makes the clock tick every 8,333 µs — 120 ticks per second. |
| Time source | `crates/larp-loader/src/console_insn.rs` (`rdpru` → host `QueryPerformanceCounter`); no time scaling in the layer | The title measures real host time. |
| Reflex | `crates/larp-gpu/src/reflex.rs`: the sleep and simulation markers stand around `ingame_tick` | Reflex already assumes one tick per frame. |
| Frame generation | `dlssfg.rs`, `fsrfg.rs`, `xefg.rs`: generated frames between the game's presents; the bench separates rendered and presented FPS | Extra frames exist only as generated frames. |

## 2. Conclusions

1. **60 Hz simulation with 120 FPS rendering is not possible in this
   architecture.** Every rendered frame is built inside a simulation tick, and
   the layer has no engine-side interpolation to render a frame without one.
   It is therefore not implemented, and must not be forced.
2. **Native 120 FPS exists only as the experimental `frame_rate = 120` cap**,
   which raises the simulation to 120 ticks per second too. Whether physics,
   animation, game speed and input stay correct at that tick rate is unknown
   (`docs/fps-profiles.md`: "behaviour above 60 is untested").
3. **120 on screen is reached safely by frame generation**: 60 rendered + 2×
   = 120 presented, always reported as "60 rendered / 120 presented".

## 3. Behaviour checklist for native 90/120 (real hardware)

Compare against 60 on the same save; any difference rejects native high FPS:

| Check | 60 FPS | 120 FPS | Status |
|---|---|---|---|
| Game speed (timed in-game action takes the same real time) | | | NOT RUN — REAL HARDWARE REQUIRED |
| Vehicle acceleration, braking distance, downhill roll | | | NOT RUN — REAL HARDWARE REQUIRED |
| Collisions, ragdolls, suspension | | | NOT RUN — REAL HARDWARE REQUIRED |
| Character and facial animation, lip sync | | | NOT RUN — REAL HARDWARE REQUIRED |
| Cutscenes, camera transitions | | | NOT RUN — REAL HARDWARE REQUIRED |
| Minigame and timed-prompt windows | | | NOT RUN — REAL HARDWARE REQUIRED |
| Input feel (FrameView or high-speed camera) | | | NOT RUN — REAL HARDWARE REQUIRED |

## 4. Frame generation test matrix

These are **targets, not results**. Record each with `LARP_BENCH_CSV`; report
rendered, generated and presented FPS apart.

| Scenario | Allowed only if | Native render FPS | Generated FPS | Displayed FPS | Frame time / 1% low | Latency | Artifacts | Status |
|---|---|---|---|---|---|---|---|---|
| 30 → 60 (2×) | any FG technology | | | | | external tool | screenshots | NOT RUN — REAL HARDWARE REQUIRED |
| 30 → 120 (4×) | Streamline reports 4× (RTX 50) or XeSS FG offers 4× | | | | | external tool | screenshots | NOT RUN — REAL HARDWARE REQUIRED |
| 60 → 120 (2×) | any FG technology | | | | | external tool | screenshots | NOT RUN — REAL HARDWARE REQUIRED |
| 60 → 240 (4×) | as 4× above, and a 240 Hz display | | | | | external tool | screenshots | NOT RUN — REAL HARDWARE REQUIRED |

Latency is not recorded by the runtime: use NVIDIA FrameView (with the Reflex
markers the layer sends) or a high-speed camera; never estimate it. FSR FG is
2× only; DLSS MFG 3×/4× is never reported as working without Streamline
allowing it on a real RTX 50.
