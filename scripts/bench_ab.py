"""Compare a baseline (A) and a candidate (B) from interleaved DXNKEL benchmark runs.

    python -B scripts/bench_ab.py --a a1.csv a2.csv --b b1.csv b2.csv [--skip 15] [--until 135] [--json out.json]

Record with LARP_BENCH_CSV in the order A1, B1, A2, B2 (more pairs allowed), on the
same hardware, driver, save, settings, resolution, upscaler, ray tracing, frame cap,
scene and duration. Describe each run's conditions in an optional `<run>.meta.json`
beside it, for example:

    {"change": "LARP_ASYNC_COMPUTE=0", "gpu": "RX 6800 XT", "driver": "24.12.1",
     "resolution": "2560x1440", "upscaler": "fsr quality", "ray_tracing": "off",
     "fps_cap": "off", "scene": "city loop", "duration_s": 135, "shader_cache": "warm"}

Every field except "change" must match between A and B; without the files the
conditions are unverified and the verdict can at best be "inconclusive".

The verdict follows the acceptance criteria of the DXNKEL performance plan:
- the rendered (real) frame rate rises, or the targeted resource (VRAM, RAM) falls,
  by more than the noise measured between the repeated A runs;
- the 1% low and the 99th percentile frame time do not get worse beyond the noise;
- process RAM does not grow by more than 5%, and VRAM use stays within the budget.
Rendered and generated frame rates are never mixed: runs with different frame
generation are not comparable. Image quality, stability over long sessions and
other GPU vendors are not visible in these files and are listed as manual checks.
"""

import argparse
import json
from pathlib import Path
import sys

import bench_summary

# Relative noise floor used when the repeated A runs agree better than this.
MIN_NOISE = 0.01
RAM_GROWTH_LIMIT = 0.05


def meta(run):
    path = Path(run).with_name(Path(run).stem + ".meta.json")
    if not path.is_file():
        return None
    return json.loads(path.read_text(encoding="utf-8"))


def average(summaries, key):
    values = [s[key] for s in summaries if s.get(key) is not None]
    return sum(values) / len(values) if values else None


def spread(summaries, key):
    """Relative difference between the repeated runs of one configuration."""
    values = [s[key] for s in summaries if s.get(key) is not None]
    if len(values) < 2:
        return None
    mid = sum(values) / len(values)
    return (max(values) - min(values)) / mid if mid else None


def change(a, b):
    return None if a in (None, 0) or b is None else (b - a) / a


def interleaved(a_runs, b_runs):
    """Whether the files were written A1, B1, A2, B2, ... (by modification time)."""
    order = []
    for a, b in zip(a_runs, b_runs):
        order += [Path(a).stat().st_mtime, Path(b).stat().st_mtime]
    return all(x < y for x, y in zip(order, order[1:]))


def compare(a_runs, b_runs, skip=0.0, until=None):
    if len(a_runs) < 2 or len(b_runs) < 2 or len(a_runs) != len(b_runs):
        raise ValueError("need the same number of A and B runs, at least two each (A1 B1 A2 B2)")
    a = [bench_summary.summarize(r, skip, until) for r in a_runs]
    b = [bench_summary.summarize(r, skip, until) for r in b_runs]
    problems, notes = [], []

    generation = {s["frame_generation"] for s in a + b}
    if len(generation) > 1:
        problems.append("frame generation differs between runs (" + ", ".join(sorted(generation)) + "): "
                        "rendered frame rates are not comparable")

    metas = [meta(r) for r in a_runs + b_runs]
    if any(m is None for m in metas):
        notes.append("conditions not recorded (no .meta.json beside every run): comparability unverified")
        verified = False
    else:
        verified = True
        keys = set().union(*metas) - {"change"}
        for key in sorted(keys):
            values = {json.dumps(m.get(key), sort_keys=True) for m in metas}
            if len(values) > 1:
                problems.append(f"condition '{key}' differs between runs")
                verified = False
        if len({json.dumps(m.get("change")) for m in metas[: len(a_runs)]}) > 1:
            problems.append("the A runs are not all the same configuration")
        if len({m.get("shader_cache") for m in metas}) > 1:
            problems.append("cold and warm shader cache runs are mixed")
    if not interleaved(a_runs, b_runs):
        notes.append("runs were not written in the order A1, B1, A2, B2 (by file time)")

    def metric(key, higher_is_better):
        av, bv = average(a, key), average(b, key)
        noise = max(MIN_NOISE, spread(a, key) or 0.0, spread(b, key) or 0.0)
        delta = change(av, bv)
        if delta is None:
            verdict = "unmeasured"
        elif abs(delta) <= noise:
            verdict = "within noise"
        elif (delta > 0) == higher_is_better:
            verdict = "better"
        else:
            verdict = "worse"
        return {"a": av, "b": bv, "change": delta, "noise": noise, "verdict": verdict}

    metrics = {
        "real_fps": metric("real_fps", True),
        "low_1pct_fps": metric("low_1pct_fps", True),
        "frame_ms_p99": metric("frame_ms_p99", False),
        "frame_ms_p95": metric("frame_ms_p95", False),
        "vram_used_mb_max": metric("vram_used_mb_max", False),
        "ram_process_mb_max": metric("ram_process_mb_max", False),
        "presented_fps": metric("presented_fps", True),
    }

    reasons = []
    for key in ("low_1pct_fps", "frame_ms_p99"):
        if metrics[key]["verdict"] == "worse":
            reasons.append(f"{key} got worse beyond the noise")
    ram = metrics["ram_process_mb_max"]
    if ram["change"] is not None and ram["change"] > RAM_GROWTH_LIMIT:
        reasons.append(f"process RAM grew by {ram['change']:.1%} (limit {RAM_GROWTH_LIMIT:.0%})")
    for s in b:
        used, budget = s.get("vram_used_mb_max"), s.get("vram_budget_mb_min")
        if used is not None and budget is not None and used > budget:
            reasons.append(f"{s['run']}: VRAM use {used:.0f} MB exceeded the budget {budget:.0f} MB")
    gained = any(metrics[k]["verdict"] == "better" for k in ("real_fps", "vram_used_mb_max", "ram_process_mb_max"))

    if problems:
        verdict = "not comparable"
    elif reasons:
        verdict = "rejected"
    elif gained and verified:
        verdict = "accepted"
    else:
        verdict = "inconclusive"
        if not gained:
            notes.append("no target metric changed beyond the noise")

    return {
        "verdict": verdict,
        "reasons": reasons,
        "problems": problems,
        "notes": notes,
        "metrics": metrics,
        "a": [s["run"] for s in a],
        "b": [s["run"] for s in b],
        "manual_checks": [
            "image quality (compare screenshots of the same frame)",
            "stability over a long session",
            "the same change on the other GPU vendors",
        ],
        "not_recorded": list(bench_summary.NOT_RECORDED),
    }


def report(result):
    lines = [f"Verdict: {result['verdict'].upper()}"]
    for title, items in (("Not comparable", result["problems"]), ("Rejected", result["reasons"]),
                         ("Notes", result["notes"])):
        lines += [f"{title}:"] + [f"  - {x}" for x in items] if items else []
    lines.append(f"{'metric':<22}{'A':>12}{'B':>12}{'change':>10}{'noise':>9}  verdict")
    for key, m in result["metrics"].items():
        fmt = lambda v: "-" if v is None else f"{v:.2f}"
        delta = "-" if m["change"] is None else f"{m['change']:+.1%}"
        lines.append(f"{key:<22}{fmt(m['a']):>12}{fmt(m['b']):>12}{delta:>10}{m['noise']:>9.1%}  {m['verdict']}")
    lines.append("Manual checks: " + "; ".join(result["manual_checks"]) + ".")
    lines.append("Generated frames are not counted as performance: presented_fps is shown for reference only.")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--a", nargs="+", required=True, help="baseline runs, in recording order")
    parser.add_argument("--b", nargs="+", required=True, help="candidate runs, in recording order")
    parser.add_argument("--skip", type=float, default=0.0, help="warm-up seconds to leave out")
    parser.add_argument("--until", type=float, help="last second to include")
    parser.add_argument("--json", type=Path, help="also write the result as JSON")
    args = parser.parse_args(argv)
    try:
        result = compare(args.a, args.b, args.skip, args.until)
    except (OSError, ValueError, KeyError) as e:
        print(f"bench_ab: {e}", file=sys.stderr)
        return 2
    print(report(result))
    if args.json:
        args.json.write_text(json.dumps(result, indent=2), encoding="utf-8")
    return 0 if result["verdict"] in ("accepted", "inconclusive") else 1


if __name__ == "__main__":
    sys.exit(main())
