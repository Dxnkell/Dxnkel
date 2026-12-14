"""Tests of scripts/bench_summary.py on synthetic recordings. Run from the checkout with unittest."""

from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bench_summary

SECONDS = ("elapsed_s,real_fps,presented_fps,generated_fps,frame_ms_avg,frame_ms_max,gpu_busy_est_pct,"
           "cpu_process_pct,cpu_system_pct,vram_used_mb,vram_budget_mb,shared_used_mb,"
           "ram_process_mb,ram_available_mb,fg_generator,fg_multiplier")


def recording(folder, name, frame_ms, multiplier=1, generator="off", seconds=10):
    """A run at a steady `frame_ms`, every 100th frame twice as long."""
    path = Path(folder) / f"{name}.csv"
    real = 1000.0 / frame_ms
    lines = [SECONDS]
    for s in range(1, seconds + 1):
        presented = real * multiplier
        lines.append(f"{s}.000,{real:.2f},{presented:.2f},{presented - real:.2f},{frame_ms:.3f},{frame_ms * 2:.3f},"
                     f"95.0,40.0,60.0,{6000 + s},8192,300,{10000 + s * 100},{6000 - s * 50},{generator},{multiplier}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    frames, at = ["elapsed_ms,frame_ms"], 0.0
    i = 0
    while at < seconds * 1000:
        ms = frame_ms * 2 if i % 100 == 99 else frame_ms
        at += ms
        frames.append(f"{at:.3f},{ms:.3f}")
        i += 1
    bench_summary.frames_path(path).write_text("\n".join(frames) + "\n", encoding="utf-8")
    return path


class SummaryTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def test_native_run_has_no_generated_frames(self):
        s = bench_summary.summarize(recording(self.dir.name, "a", 1000 / 60))
        self.assertAlmostEqual(s["real_fps"], 59.4, delta=0.2)  # every 100th frame is twice as long
        self.assertAlmostEqual(s["presented_fps"], 60.0, delta=0.1)
        self.assertEqual(s["generated_fps"], 0.0)
        self.assertEqual(s["frame_generation"], "off")
        self.assertAlmostEqual(s["frame_ms_p50"], 16.667, places=2)

    def test_lows_come_from_the_slowest_frames(self):
        s = bench_summary.summarize(recording(self.dir.name, "a", 10.0))
        # Exactly 1% of frames take 20 ms: the 99th percentile sits at the edge
        # of the slow frames, the 99.9th among them.
        self.assertGreaterEqual(s["frame_ms_p99"], 10.0)
        self.assertLessEqual(s["frame_ms_p99"], 20.0)
        self.assertEqual(s["frame_ms_max"], 20.0)
        self.assertAlmostEqual(s["low_0_1pct_fps"], 50.0, delta=0.5)
        self.assertLessEqual(s["low_1pct_fps"], 100.0)

    def test_four_x_frame_generation_is_reported_apart_from_real_frames(self):
        s = bench_summary.summarize(recording(self.dir.name, "fg", 1000 / 30, multiplier=4, generator="dlss"))
        self.assertAlmostEqual(s["presented_fps"], 120.0, delta=0.1)
        self.assertAlmostEqual(s["generated_fps"], 90.0, delta=0.1)
        self.assertLess(s["real_fps"], 31.0)
        self.assertEqual(s["frame_generation"], "dlss 4x")

    def test_warm_up_is_left_out(self):
        path = recording(self.dir.name, "a", 10.0, seconds=20)
        s = bench_summary.summarize(path, skip=15)
        self.assertEqual(s["seconds"], 6)
        self.assertEqual(s["vram_used_mb_max"], 6020)
        with self.assertRaises(ValueError):
            bench_summary.summarize(path, skip=100)

    def test_ram_peak_and_low_free_are_reported(self):
        # ram_process climbs to 10000 + s*100, ram_available falls to 6000 - s*50.
        s = bench_summary.summarize(recording(self.dir.name, "a", 10.0, seconds=10))
        self.assertEqual(s["ram_process_mb_max"], 11000)
        self.assertEqual(s["ram_available_mb_min"], 5500)
        self.assertIn("RAM, game process max (MB)", bench_summary.table([s]))

    def test_command_line_compares_runs_and_writes_json(self):
        a = recording(self.dir.name, "a-native", 1000 / 30)
        b = recording(self.dir.name, "b-fg", 1000 / 30, multiplier=2, generator="fsr")
        out, js = io.StringIO(), Path(self.dir.name) / "s.json"
        with redirect_stdout(out):
            self.assertEqual(bench_summary.main([str(a), str(b), "--json", str(js)]), 0)
        text = out.getvalue()
        self.assertIn("a-native.csv", text)
        self.assertIn("fsr 2x", text)
        self.assertIn("Input latency: not recorded", text)
        self.assertEqual([s["run"] for s in json.loads(js.read_text())], ["a-native.csv", "b-fg.csv"])

    def test_empty_cells_stay_unmeasured(self):
        path = recording(self.dir.name, "a", 10.0)
        text = path.read_text().replace(",40.0,60.0,", ",,,")
        path.write_text(text)
        s = bench_summary.summarize(path)
        self.assertIsNone(s["cpu_process_pct"])
        self.assertIn("-", bench_summary.table([s]))


if __name__ == "__main__":
    unittest.main()
