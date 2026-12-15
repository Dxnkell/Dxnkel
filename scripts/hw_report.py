"""Record the test environment of a DXNKEL hardware or benchmark run.

    python -B scripts/hw_report.py [--probe dxnkel-gpu-probe] [--log launcher.log]
        [--resolution 2560x1440] [--refresh-hz 144] [--game-build 1.0.123]
        [--out env.json] [--bench-meta run.meta.json --change base --scene "city loop" ...]

Collects what this machine can state about itself: OS, CPU, RAM, DXNKEL commit,
the detected GPUs (from dxnkel-gpu-probe's JSON when given, otherwise the Linux
launcher's sysfs reader) and the adapter the runtime selected (the last
"runtime adapter:" line of a log). What cannot be read here (the display mode,
the game build, the scene) must be given on the command line; anything not
known is null with its reason in "unavailable". Nothing is estimated.

With --bench-meta it also writes the conditions file scripts/bench_ab.py
compares between A and B runs.
"""

import argparse
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "linux"))
import launcher  # noqa: E402  (the Linux launcher's GPU reader and runtime-line parser)


def cpu_name():
    try:
        for line in Path("/proc/cpuinfo").read_text(encoding="utf-8", errors="replace").splitlines():
            if line.startswith("model name"):
                return line.split(":", 1)[1].strip()
    except OSError:
        pass
    return os.environ.get("PROCESSOR_IDENTIFIER") or platform.processor() or None


def ram_bytes():
    try:
        for line in Path("/proc/meminfo").read_text(encoding="utf-8").splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) * 1024
    except (OSError, ValueError, IndexError):
        pass
    if os.name == "nt":
        import ctypes

        class Status(ctypes.Structure):
            _fields_ = [("length", ctypes.c_ulong), ("load", ctypes.c_ulong), ("total", ctypes.c_ulonglong),
                        ("avail", ctypes.c_ulonglong), ("page_total", ctypes.c_ulonglong),
                        ("page_avail", ctypes.c_ulonglong), ("virt_total", ctypes.c_ulonglong),
                        ("virt_avail", ctypes.c_ulonglong), ("ext", ctypes.c_ulonglong)]
        status = Status(length=ctypes.sizeof(Status))
        if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return status.total
    return None


def git_commit():
    try:
        done = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"], capture_output=True, text=True,
                              timeout=5, check=True)
        return done.stdout.strip() or None
    except (OSError, subprocess.SubprocessError):
        return None


def gpu_report(probe):
    if probe:
        try:
            done = subprocess.run([str(probe), "--all"], capture_output=True, text=True, timeout=20, check=True)
            return json.loads(done.stdout), f"{Path(probe).name} --all"
        except (OSError, subprocess.SubprocessError, ValueError) as error:
            return None, f"dxnkel-gpu-probe failed: {error}"
    if sys.platform.startswith("linux"):
        return launcher.gpu_report("/"), "Linux launcher sysfs reader (no Vulkan)"
    return None, "no detector: pass --probe with dxnkel-gpu-probe"


def runtime_adapter(log):
    last = None
    try:
        for line in Path(log).read_text(encoding="utf-8", errors="replace").splitlines():
            last = launcher.parse_runtime_adapter(line) or last
    except OSError:
        return None
    return last


def collect(args):
    unavailable = {}
    report, gpu_source = gpu_report(args.probe)
    runtime = runtime_adapter(args.log) if args.log else None
    match = None
    if runtime and report:
        kind, indexes = launcher.match_runtime_adapter(report.get("gpus", []), runtime)
        match = {"kind": kind, "indexes": indexes}
    env = {
        "dxnkel_commit": git_commit(),
        "os": f"{platform.system()} {platform.release()}".strip() or None,
        "cpu": cpu_name(),
        "logical_cpus": os.cpu_count(),
        "ram_bytes": ram_bytes(),
        "gpu_report": report,
        "gpu_source": gpu_source,
        "runtime_adapter": runtime,
        "runtime_match": match,
        "resolution": args.resolution,
        "refresh_hz": args.refresh_hz,
        "game_build": args.game_build,
    }
    reasons = {
        "dxnkel_commit": "not a git checkout",
        "cpu": "not readable on this OS",
        "ram_bytes": "not readable on this OS",
        "gpu_report": gpu_source,
        "runtime_adapter": "no --log given, or no 'runtime adapter:' line in it (start the game once)",
        "runtime_match": "needs both the GPU report and the runtime adapter",
        "resolution": "pass --resolution (the display mode is not read here)",
        "refresh_hz": "pass --refresh-hz",
        "game_build": "pass --game-build",
    }
    for key, why in reasons.items():
        if env.get(key) in (None, ""):
            unavailable[key] = why
    env["unavailable"] = unavailable
    real = [g for g in (report or {}).get("gpus", []) if g.get("detectionStatus") != "softwareAdapter"]
    env["physical_gpu_present"] = bool(real)
    return env


def bench_meta(env, args):
    """The conditions file bench_ab.py compares (every field but "change" must match)."""
    rt = env.get("runtime_adapter") or {}
    return {
        "change": args.change,
        "gpu": rt.get("name"),
        "gpu_ids": f"{rt['vendorId']:04x}:{rt['deviceId']:04x}" if rt else None,
        "driver": rt.get("driver"),
        "cpu": env["cpu"],
        "ram_bytes": env["ram_bytes"],
        "os": env["os"],
        "resolution": env["resolution"],
        "refresh_hz": env["refresh_hz"],
        "game_build": env["game_build"],
        "upscaler": args.upscaler,
        "ray_tracing": args.ray_tracing,
        "fps_cap": args.fps_cap,
        "frame_generation": args.frame_generation,
        "scene": args.scene,
        "duration_s": args.duration_s,
        "shader_cache": args.shader_cache,
        "dxnkel_commit": env["dxnkel_commit"],
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--probe", type=Path, help="path to dxnkel-gpu-probe")
    parser.add_argument("--log", type=Path, help="launcher.log or runtime output with the 'runtime adapter:' line")
    parser.add_argument("--resolution")
    parser.add_argument("--refresh-hz", type=float)
    parser.add_argument("--game-build")
    parser.add_argument("--out", type=Path, help="write the environment JSON here")
    parser.add_argument("--bench-meta", type=Path, help="also write a bench_ab.py conditions file")
    for name in ("change", "upscaler", "ray-tracing", "fps-cap", "frame-generation", "scene", "shader-cache"):
        parser.add_argument(f"--{name}")
    parser.add_argument("--duration-s", type=float)
    args = parser.parse_args(argv)
    env = collect(args)
    text = json.dumps(env, indent=2)
    if args.out:
        args.out.write_text(text + "\n", encoding="utf-8")
    else:
        print(text)
    if args.bench_meta:
        meta = bench_meta(env, args)
        args.bench_meta.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
        missing = [k for k, v in meta.items() if v is None]
        if missing:
            print("bench meta: not recorded: " + ", ".join(missing), file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
