"""Summarize DXNKEL benchmark recordings (LARP_BENCH_CSV).

    python -B scripts/bench_summary.py run-a.csv [run-b.csv ...] [--skip 15] [--until 135] [--json out.json]

Each run is the per-second file the runtime wrote and the `.frames.csv` beside it.
Rendered (real) and presented frame rates are kept apart: generated = presented - real.
The lows come from the per-frame times: "1% low" is the frame rate at the 99th
percentile frame time, "0.1% low" at the 99.9th. Input latency is not recorded by the
runtime and is not reported here.

Every column of the recording has a known source (SOURCES). A column the runtime left
empty is listed under "unmeasured" rather than filled in, and the metrics the runtime
does not record at all (NOT_RECORDED) are named in the output.
"""

import argparse
import csv
import json
import math
from pathlib import Path
import sys


# Where each per-second column comes from (larp-gpu/src/bench.rs).
SOURCES = {
    "real_fps": "frames the game rendered (its own presents)",
    "presented_fps": "frames shown, generated ones included",
    "generated_fps": "presented minus rendered",
    "gpu_busy_est_pct": "the layer's estimate: time nothing of its own was queued (not a driver counter)",
    "cpu_process_pct": "OS process times",
    "cpu_system_pct": "OS system times",
    "vram_used_mb": "DXGI QueryVideoMemoryInfo, local segment usage",
    "vram_budget_mb": "DXGI QueryVideoMemoryInfo, local segment budget",
    "shared_used_mb": "DXGI QueryVideoMemoryInfo, non-local (shared) segment usage",
    "ram_process_mb": "OS process memory",
    "ram_available_mb": "OS available physical memory",
}

# Asked for in benchmarks but not recorded by the runtime; never estimated here.
NOT_RECORDED = (
    "input latency (use NVIDIA FrameView or a high-speed camera)",
    "GPU temperature",
    "GPU power draw",
    "CPU frame time (the frame time is presentation-to-presentation)",
    "shader compilation time per frame",
)


def frames_path(seconds):
    seconds = Path(seconds)
    return seconds.with_name(seconds.stem + ".frames.csv")


def percentile(values, p):
    """Linear-interpolated percentile of sorted `values` (p in 0..100)."""
    if not values:
        return None
    k = (len(values) - 1) * p / 100.0
    lo, hi = math.floor(k), math.ceil(k)
    return values[lo] + (values[hi] - values[lo]) * (k - lo)


def floats(rows, key):
    out = []
    for row in rows:
        value = row.get(key, "")
        if value not in ("", None):
            out.append(float(value))
    return out


def mean(values):
    return sum(values) / len(values) if values else None


def summarize(seconds, skip=0.0, until=None):
    seconds = Path(seconds)
    with open(seconds, newline="", encoding="utf-8") as f:
        rows = [r for r in csv.DictReader(f)
                if float(r["elapsed_s"]) >= skip and (until is None or float(r["elapsed_s"]) <= until)]
    with open(frames_path(seconds), newline="", encoding="utf-8") as f:
        frames = [float(r["frame_ms"]) for r in csv.DictReader(f)
                  if float(r["elapsed_ms"]) >= skip * 1000 and (until is None or float(r["elapsed_ms"]) <= until * 1000)]
    if not rows or not frames:
        raise ValueError(f"{seconds}: no rows between {skip} s and {until if until is not None else 'the end'}")
    times = sorted(frames)
    total_ms = sum(frames)
    p95, p99, p999 = percentile(times, 95), percentile(times, 99), percentile(times, 99.9)
    real = len(frames) * 1000.0 / total_ms
    presented = mean(floats(rows, "presented_fps"))
    generators = sorted({(r["fg_generator"], int(r["fg_multiplier"])) for r in rows})
    vram_used = floats(rows, "vram_used_mb")
    vram_budget = floats(rows, "vram_budget_mb")
    ram_process = floats(rows, "ram_process_mb")
    ram_available = floats(rows, "ram_available_mb")
    shared_used = floats(rows, "shared_used_mb")
    unmeasured = sorted(k for k in SOURCES if not floats(rows, k))
    return {
        "run": seconds.name,
        "seconds": len(rows),
        "frames": len(frames),
        "real_fps": real,
        "presented_fps": presented,
        "generated_fps": max(0.0, presented - mean(floats(rows, "real_fps"))) if presented is not None else None,
        "frame_ms_avg": total_ms / len(frames),
        "frame_ms_p50": percentile(times, 50),
        "frame_ms_p95": p95,
        "frame_ms_p99": p99,
        "frame_ms_p99_9": p999,
        "frame_ms_max": times[-1],
        "low_1pct_fps": 1000.0 / p99,
        "low_0_1pct_fps": 1000.0 / p999,
        "gpu_busy_est_pct": mean(floats(rows, "gpu_busy_est_pct")),
        "cpu_process_pct": mean(floats(rows, "cpu_process_pct")),
        "cpu_process_pct_max": max(floats(rows, "cpu_process_pct"), default=None),
        "cpu_system_pct": mean(floats(rows, "cpu_system_pct")),
        "vram_used_mb_max": max(vram_used, default=None),
        "vram_budget_mb_min": min(vram_budget, default=None),
        "ram_process_mb_max": max(ram_process, default=None),
        "ram_available_mb_min": min(ram_available, default=None),
        "shared_used_mb_max": max(shared_used, default=None),
        "unmeasured": unmeasured,
        "frame_generation": ", ".join(g if g == "off" else f"{g} {m}x" for g, m in generators),
    }


LABELS = [
    ("seconds", "Seconds measured", "{:.0f}"),
    ("frames", "Rendered frames", "{:.0f}"),
    ("real_fps", "Real (rendered) FPS", "{:.1f}"),
    ("presented_fps", "Presented FPS", "{:.1f}"),
    ("generated_fps", "Generated FPS", "{:.1f}"),
    ("frame_ms_avg", "Frame time avg (ms)", "{:.2f}"),
    ("frame_ms_p50", "Frame time p50 (ms)", "{:.2f}"),
    ("frame_ms_p95", "Frame time p95 (ms)", "{:.2f}"),
    ("frame_ms_p99", "Frame time p99 (ms)", "{:.2f}"),
    ("frame_ms_p99_9", "Frame time p99.9 (ms)", "{:.2f}"),
    ("frame_ms_max", "Frame time max (ms)", "{:.2f}"),
    ("low_1pct_fps", "1% low (FPS)", "{:.1f}"),
    ("low_0_1pct_fps", "0.1% low (FPS)", "{:.1f}"),
    ("gpu_busy_est_pct", "GPU busy, layer's estimate (%)", "{:.1f}"),
    ("cpu_process_pct", "CPU, game process avg (%)", "{:.1f}"),
    ("cpu_process_pct_max", "CPU, game process max (%)", "{:.1f}"),
    ("cpu_system_pct", "CPU, whole system avg (%)", "{:.1f}"),
    ("vram_used_mb_max", "VRAM used max (MB)", "{:.0f}"),
    ("vram_budget_mb_min", "VRAM budget min (MB)", "{:.0f}"),
    ("ram_process_mb_max", "RAM, game process max (MB)", "{:.0f}"),
    ("ram_available_mb_min", "RAM, system free min (MB)", "{:.0f}"),
    ("shared_used_mb_max", "Shared GPU memory used max (MB)", "{:.0f}"),
    ("frame_generation", "Frame generation", "{}"),
]


def table(summaries):
    def cell(s, key, fmt):
        v = s.get(key)
        return "-" if v is None or v == "" else fmt.format(v)
    width = max(len(label) for _, label, _ in LABELS)
    cols = [max(len(s["run"]), *(len(cell(s, k, f)) for k, _, f in LABELS)) for s in summaries]
    lines = [" " * width + "  " + "  ".join(s["run"].rjust(c) for s, c in zip(summaries, cols))]
    for key, label, fmt in LABELS:
        lines.append(label.ljust(width) + "  " + "  ".join(cell(s, key, fmt).rjust(c) for s, c in zip(summaries, cols)))
    lines.append("Input latency: not recorded (use NVIDIA FrameView or a high-speed camera).")
    lines.append("Not recorded by the runtime: " + "; ".join(NOT_RECORDED[1:]) + ".")
    for s in summaries:
        if s.get("unmeasured"):
            lines.append(f"{s['run']}: empty in this recording: {', '.join(s['unmeasured'])}")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("runs", nargs="+", help="per-second CSV files written by LARP_BENCH_CSV")
    parser.add_argument("--skip", type=float, default=0.0, help="seconds to leave out at the start (warm-up)")
    parser.add_argument("--until", type=float, help="last second to include")
    parser.add_argument("--json", type=Path, help="also write the summaries as JSON")
    args = parser.parse_args(argv)
    try:
        summaries = [summarize(run, args.skip, args.until) for run in args.runs]
    except (OSError, ValueError, KeyError) as e:
        print(f"bench_summary: {e}", file=sys.stderr)
        return 1
    print(table(summaries))
    if args.json:
        args.json.write_text(json.dumps(summaries, indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
