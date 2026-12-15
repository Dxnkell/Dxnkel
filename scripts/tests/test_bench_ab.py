"""Tests of scripts/bench_ab.py and the Phase 5 additions to bench_summary.py.

Synthetic recordings only: they check the arithmetic and the acceptance rules,
not any real performance result.
"""

from contextlib import redirect_stdout
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bench_ab
import bench_summary
from test_bench_summary import recording

CONDITIONS = {"gpu": "test GPU", "driver": "1.0", "resolution": "2560x1440", "upscaler": "fsr quality",
              "ray_tracing": "off", "fps_cap": "off", "scene": "loop", "duration_s": 10, "shader_cache": "warm"}


class AbTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.clock = time.time() - 1000

    def run_(self, name, frame_ms, change, meta=True, ram_step=100, **kw):
        path = recording(self.dir.name, name, frame_ms, **kw)
        if ram_step != 100:
            text = path.read_text().splitlines()
            out = [text[0]]
            for line in text[1:]:
                cells = line.split(",")
                cells[12] = str(10000 + int(float(cells[0])) * ram_step)
                out.append(",".join(cells))
            path.write_text("\n".join(out) + "\n")
        if meta:
            path.with_name(name + ".meta.json").write_text(json.dumps(dict(CONDITIONS, change=change)))
        # Write order A1, B1, A2, B2 by file time.
        self.clock += 10
        os.utime(path, (self.clock, self.clock))
        return str(path)

    def interleave(self, a_ms, b_ms, **kw):
        a1 = self.run_("a1", a_ms[0], "base", **kw)
        b1 = self.run_("b1", b_ms[0], "LARP_X=1", **kw)
        a2 = self.run_("a2", a_ms[1], "base", **kw)
        b2 = self.run_("b2", b_ms[1], "LARP_X=1", **kw)
        return [a1, a2], [b1, b2]

    def test_a_clear_gain_with_verified_conditions_is_accepted(self):
        a, b = self.interleave((10.0, 10.05), (9.0, 9.02))
        r = bench_ab.compare(a, b)
        self.assertEqual(r["verdict"], "accepted", r)
        self.assertEqual(r["metrics"]["real_fps"]["verdict"], "better")

    def test_a_change_inside_the_noise_is_inconclusive(self):
        # The A runs differ by 5%, B is 2% faster: not a result.
        a, b = self.interleave((10.0, 10.5), (10.0, 10.1))
        r = bench_ab.compare(a, b)
        self.assertEqual(r["verdict"], "inconclusive")
        self.assertEqual(r["metrics"]["real_fps"]["verdict"], "within noise")

    def test_worse_lows_reject_a_faster_average(self):
        a, b = self.interleave((10.0, 10.0), (11.5, 11.5))
        r = bench_ab.compare(a, b)
        self.assertEqual(r["verdict"], "rejected")
        self.assertTrue(any("low_1pct_fps" in x or "frame_ms_p99" in x for x in r["reasons"]))

    def test_ram_growth_beyond_five_percent_is_rejected(self):
        a1 = self.run_("a1", 10.0, "base")
        b1 = self.run_("b1", 9.0, "LARP_X=1", ram_step=1500)
        a2 = self.run_("a2", 10.0, "base")
        b2 = self.run_("b2", 9.0, "LARP_X=1", ram_step=1500)
        r = bench_ab.compare([a1, a2], [b1, b2])
        self.assertEqual(r["verdict"], "rejected")
        self.assertTrue(any("process RAM grew" in x for x in r["reasons"]))

    def test_frame_generation_mismatch_is_not_comparable(self):
        a1 = self.run_("a1", 10.0, "base")
        b1 = self.run_("b1", 10.0, "LARP_X=1", multiplier=2, generator="fsr")
        a2 = self.run_("a2", 10.0, "base")
        b2 = self.run_("b2", 10.0, "LARP_X=1", multiplier=2, generator="fsr")
        r = bench_ab.compare([a1, a2], [b1, b2])
        self.assertEqual(r["verdict"], "not comparable")

    def test_differing_conditions_and_mixed_cache_are_not_comparable(self):
        a, b = self.interleave((10.0, 10.0), (9.0, 9.0))
        m = Path(b[1]).with_name("b2.meta.json")
        m.write_text(json.dumps(dict(CONDITIONS, change="LARP_X=1", shader_cache="cold", driver="2.0")))
        r = bench_ab.compare(a, b)
        self.assertEqual(r["verdict"], "not comparable")
        self.assertTrue(any("driver" in p for p in r["problems"]))
        self.assertTrue(any("cold and warm" in p for p in r["problems"]))

    def test_without_conditions_a_gain_is_only_inconclusive(self):
        a, b = self.interleave((10.0, 10.05), (9.0, 9.02), meta=False)
        r = bench_ab.compare(a, b)
        self.assertEqual(r["verdict"], "inconclusive")
        self.assertTrue(any("unverified" in n for n in r["notes"]))

    def test_out_of_order_runs_are_noted(self):
        a, b = self.interleave((10.0, 10.05), (9.0, 9.02))
        os.utime(a[1], (0, 0))  # A2 now looks older than B1
        r = bench_ab.compare(a, b)
        self.assertTrue(any("order" in n for n in r["notes"]))

    def test_single_runs_are_refused(self):
        a = self.run_("a1", 10.0, "base")
        b = self.run_("b1", 9.0, "LARP_X=1")
        with self.assertRaises(ValueError):
            bench_ab.compare([a], [b])

    def test_command_line_report_keeps_generated_frames_apart(self):
        a, b = self.interleave((10.0, 10.05), (9.0, 9.02))
        out, js = io.StringIO(), Path(self.dir.name) / "ab.json"
        with redirect_stdout(out):
            code = bench_ab.main(["--a", *a, "--b", *b, "--json", str(js)])
        self.assertEqual(code, 0)
        text = out.getvalue()
        self.assertIn("Verdict: ACCEPTED", text)
        self.assertIn("Generated frames are not counted as performance", text)
        self.assertIn("Manual checks", text)
        self.assertEqual(json.loads(js.read_text())["verdict"], "accepted")


class SummaryAdditionsTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def test_percentiles_shared_memory_and_unmeasured_columns(self):
        path = recording(self.dir.name, "a", 10.0)
        path.write_text(path.read_text().replace(",95.0,", ",,"))
        s = bench_summary.summarize(path)
        self.assertLessEqual(s["frame_ms_p95"], s["frame_ms_p99"])
        self.assertLessEqual(s["frame_ms_p99"], s["frame_ms_p99_9"])
        self.assertEqual(s["shared_used_mb_max"], 300)
        self.assertEqual(s["unmeasured"], ["gpu_busy_est_pct"])
        text = bench_summary.table([s])
        self.assertIn("Frame time p95 (ms)", text)
        self.assertIn("GPU temperature", text)
        self.assertIn("empty in this recording: gpu_busy_est_pct", text)

    def test_every_recorded_column_has_a_source(self):
        header = (Path(__file__).resolve().parents[2] / "crates/larp-gpu/src/bench.rs").read_text()
        start = header.index('SECONDS_HEADER: &str = "') + len('SECONDS_HEADER: &str = "')
        columns = "".join(header[start:header.index('";', start)].split("\\\n")).replace(" ", "").split(",")
        measured = [c for c in columns if c not in ("elapsed_s", "frame_ms_avg", "frame_ms_max", "fg_generator", "fg_multiplier")]
        self.assertEqual(sorted(measured), sorted(bench_summary.SOURCES))


if __name__ == "__main__":
    unittest.main()
