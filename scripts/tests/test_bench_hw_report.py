"""Tests of scripts/hw_report.py: the test-environment recorder (simulated inputs)."""

import json
import os
from pathlib import Path
import stat
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import hw_report

RUNTIME = ("INFO larp_gpu::host: runtime adapter: vendor=0x10de device=0x2786 luid=00000000:0000a002 "
           "vram_mib=12288 shared_mib=16384 uma=false reason=discrete driver=32.0.15.6094 "
           "name=NVIDIA GeForce RTX 4070")


def report(luid):
    gpu = {"identity": {"pciVendorId": 0x10DE, "pciDeviceId": 0x2786, "modelName": "NVIDIA GeForce RTX 4070"},
           "adapterLuid": luid, "detectionStatus": "detected"}
    warp = {"identity": {"pciVendorId": 0x1414, "pciDeviceId": 0x8C, "modelName": "Microsoft Basic Render Driver"},
            "adapterLuid": "00000000:0000b001", "detectionStatus": "softwareAdapter"}
    return {"status": "available", "gpus": [warp, gpu], "reason": None}


class HwReportTests(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: __import__("shutil").rmtree(self.dir, ignore_errors=True))

    def probe(self, payload):
        path = self.dir / "dxnkel-gpu-probe"
        path.write_text("#!/bin/sh\ncat <<'EOF'\n" + json.dumps(payload) + "\nEOF\n")
        path.chmod(path.stat().st_mode | stat.S_IXUSR)
        return path

    def run_report(self, *argv):
        out = self.dir / "env.json"
        self.assertEqual(hw_report.main([*argv, "--out", str(out)]), 0)
        return json.loads(out.read_text())

    @unittest.skipIf(os.name == "nt", "the fake probe is a shell script")
    def test_runtime_adapter_is_matched_by_luid_and_software_is_not_a_gpu(self):
        log = self.dir / "launcher.log"
        log.write_text("start\n" + RUNTIME + "\nbye\n")
        env = self.run_report("--probe", str(self.probe(report("00000000:0000a002"))), "--log", str(log),
                              "--resolution", "2560x1440", "--refresh-hz", "144", "--game-build", "1.0.1")
        self.assertEqual(env["runtime_adapter"]["name"], "NVIDIA GeForce RTX 4070")
        self.assertEqual(env["runtime_match"], {"kind": "luid", "indexes": [1]})
        self.assertTrue(env["physical_gpu_present"])
        self.assertNotIn("runtime_adapter", env["unavailable"])
        self.assertEqual((env["resolution"], env["refresh_hz"], env["game_build"]), ("2560x1440", 144.0, "1.0.1"))

    @unittest.skipIf(os.name == "nt", "the fake probe is a shell script")
    def test_only_a_software_adapter_means_no_physical_gpu(self):
        payload = {"status": "noHardwareFound", "gpus": [report("x")["gpus"][0]], "reason": None}
        env = self.run_report("--probe", str(self.probe(payload)))
        self.assertFalse(env["physical_gpu_present"])

    def test_what_is_not_given_stays_null_with_a_reason(self):
        env = self.run_report("--probe", str(self.dir / "missing-probe"))
        for key in ("runtime_adapter", "resolution", "refresh_hz", "game_build", "gpu_report"):
            self.assertIsNone(env[key], key)
            self.assertIn(key, env["unavailable"], key)
        self.assertIn("dxnkel-gpu-probe failed", env["unavailable"]["gpu_report"])
        self.assertFalse(env["physical_gpu_present"])

    @unittest.skipIf(os.name == "nt", "the fake probe is a shell script")
    def test_bench_meta_carries_the_conditions_bench_ab_compares(self):
        log = self.dir / "launcher.log"
        log.write_text(RUNTIME + "\n")
        meta_path = self.dir / "a1.meta.json"
        self.run_report("--probe", str(self.probe(report("00000000:0000a002"))), "--log", str(log),
                        "--bench-meta", str(meta_path), "--change", "base", "--resolution", "2560x1440",
                        "--upscaler", "fsr quality", "--scene", "city loop", "--shader-cache", "warm",
                        "--duration-s", "135")
        meta = json.loads(meta_path.read_text())
        self.assertEqual(meta["gpu"], "NVIDIA GeForce RTX 4070")
        self.assertEqual(meta["gpu_ids"], "10de:2786")
        self.assertEqual(meta["driver"], "32.0.15.6094")
        self.assertEqual((meta["change"], meta["shader_cache"], meta["duration_s"]), ("base", "warm", 135.0))
        self.assertIsNone(meta["fps_cap"])  # not given: not invented


if __name__ == "__main__":
    unittest.main()
