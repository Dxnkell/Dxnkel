"""GPU identity on the Linux launcher (Phase 4.6).

The Tk launcher carries a Python port of the dxnkel-gpu-identity crate. These
tests hold it in lockstep with the Rust crate: the crate's golden
classification table, its Intel device-id tables and its Linux sysfs fixtures
(with their expected.json). All inputs are simulated; no real GPU is involved.
"""
import json
import os
from pathlib import Path
import re
import stat
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import launcher

REPO = Path(__file__).resolve().parents[2]
CRATE = REPO / "crates" / "dxnkel-gpu-identity"
FIXTURES = CRATE / "tests" / "fixtures" / "linux"


class ClassifierLockstep(unittest.TestCase):
    def test_golden_table(self):
        golden = json.loads((CRATE / "tests" / "golden" / "classification.json").read_text())
        self.assertGreaterEqual(len(golden["cases"]), 30)
        for case in golden["cases"]:
            got = launcher.gpu_classify(case["vendorId"], case["deviceId"], case["name"])
            self.assertEqual(got["class"], {k: case[k] for k in ("vendor", "architecture", "confidence")}, case["name"])
            self.assertEqual(got["capabilities"], case["capabilities"], case["name"])

    def test_intel_tables_match_the_crate(self):
        source = (CRATE / "src" / "lib.rs").read_text()
        for name, arch in [("INTEL_XE_LP_IDS", "xeLp"), ("INTEL_XE_LPG_IDS", "xeLpg"),
                           ("INTEL_XE_HPG_IDS", "xeHpg"), ("INTEL_XE2_IDS", "xe2")]:
            body = re.search(name + r": &\[u16\] =\s*&\[(.*?)\];", source, re.S).group(1)
            ids = frozenset(int(x, 16) for x in re.findall(r"0x[0-9A-Fa-f]{4}", body))
            self.assertEqual(launcher.GPU_INTEL_IDS[arch], ids, name)

    def test_virtual_drivers_match_the_crate(self):
        source = (CRATE / "src" / "detect" / "linux.rs").read_text()
        body = re.search(r"const VIRTUAL_DRIVERS: &\[&str\] = &\[(.*?)\];", source, re.S).group(1)
        self.assertEqual(launcher.GPU_VIRTUAL_DRIVERS, frozenset(re.findall(r'"([^"]+)"', body)))


class SysfsLockstep(unittest.TestCase):
    def test_every_fixture_matches_expected(self):
        roots = sorted(p for p in FIXTURES.iterdir() if (p / "expected.json").is_file())
        self.assertGreaterEqual(len(roots), 12)
        for root in roots:
            expected = json.loads((root / "expected.json").read_text())
            report = launcher.gpu_report(root)
            self.assertEqual(report["status"], expected["status"], root.name)
            self.assertEqual(len(report["gpus"]), len(expected["gpus"]), root.name)
            skipped = sum("skipped" in note for note in report["notes"])
            self.assertEqual(skipped, expected["skipped"], root.name)
            for gpu, want in zip(report["gpus"], expected["gpus"]):
                ident, mem = gpu["identity"], gpu["memory"]
                got = {
                    "vendorId": ident["pciVendorId"], "deviceId": ident["pciDeviceId"], "name": ident["modelName"],
                    "architecture": ident["class"]["architecture"], "confidence": ident["class"]["confidence"],
                    "pciBusId": gpu["pciBusId"], "driver": gpu["driverName"], "driverVersion": gpu["driverVersion"],
                    "dedicatedVramBytes": mem["dedicatedVramBytes"],
                    "sharedSystemMemoryBytes": mem["sharedSystemMemoryBytes"], "usedBytes": mem["usedBytes"],
                    "memorySource": mem["source"], "gpuKind": gpu["gpuKind"], "detectionStatus": gpu["detectionStatus"],
                }
                self.assertEqual(got, {k: want[k] for k in got}, root.name)
                self.assertNotEqual(gpu["detectionStatus"], "softwareAdapter", root.name)


class ReportStates(unittest.TestCase):
    def test_missing_sysfs_is_unavailable(self):
        report = launcher.gpu_report("/definitely/not/a/dxnkel/root")
        self.assertEqual(report["status"], "detectionUnavailable")
        self.assertEqual(report["gpus"], [])
        self.assertTrue(report["reason"])

    def test_reader_failure_is_an_error_not_success(self):
        with patch.object(launcher, "gpu_scan", side_effect=PermissionError("denied")):
            report = launcher.gpu_report(FIXTURES / "amd-rdna2")
        self.assertEqual(report["status"], "detectionError")
        self.assertEqual(report["gpus"], [])
        self.assertIn("denied", report["reason"])

    def _probe(self, folder, body):
        probe = Path(folder) / "dxnkel-gpu-probe"
        probe.write_text("#!/bin/sh\n" + body)
        probe.chmod(probe.stat().st_mode | stat.S_IXUSR)
        return probe

    def test_native_probe_is_preferred_and_bad_output_falls_back(self):
        with tempfile.TemporaryDirectory() as tmp:
            good = {"status": "noHardwareFound", "gpus": [], "reason": None, "platform": "linux", "notes": ["native"]}
            probe = self._probe(tmp, "cat <<'EOF'\n" + json.dumps(good) + "\nEOF\n")
            self.assertEqual(launcher.gpu_report(FIXTURES / "amd-rdna2", probe), good)
            bad = self._probe(tmp, "echo not-json\n")
            self.assertEqual(launcher.gpu_report(FIXTURES / "amd-rdna2", bad)["status"], "available")
            failing = self._probe(tmp, "exit 3\n")
            self.assertEqual(launcher.gpu_report(FIXTURES / "amd-rdna2", failing)["status"], "available")


class PanelText(unittest.TestCase):
    def test_multi_gpu_panel_keeps_memory_apart_and_says_unavailable(self):
        text = launcher.gpu_text(launcher.gpu_report(FIXTURES / "multi-gpu"))
        self.assertIn("Intel Meteor Lake-P [Intel Arc Graphics]", text)
        self.assertIn("NVIDIA AD104 [GeForce RTX 4070]", text)
        self.assertIn("(not physical VRAM)", text)
        self.assertIn("Dedicated VRAM        Unavailable", text)
        self.assertIn("nvidia · 550.54.14", text)
        # RTX 40: DLSS FG needs a runtime check, MFG is unsupported with a reason.
        self.assertRegex(text, r"DLSS Frame Generation\s+Needs runtime check")
        self.assertRegex(text, r"DLSS Multi Frame Generation\s+Unsupported — .*RTX 50")
        self.assertIn("Information only", text)

    def test_amd_memory_is_read_from_sysfs(self):
        text = launcher.gpu_text(launcher.gpu_report(FIXTURES / "amd-rdna2"))
        self.assertIn("Dedicated VRAM        16.0 GiB", text)
        self.assertIn("FSR Frame Generation", text)

    def test_no_gpu_and_errors_are_stated(self):
        self.assertIn("No graphics card was found", launcher.gpu_text(launcher.gpu_report(FIXTURES / "software-adapter")))
        self.assertIn("GPU detection:", launcher.gpu_text({"status": "detectionError", "gpus": [], "reason": "boom"}))


@unittest.skipUnless(os.environ.get("DISPLAY"), "needs a display (run under xvfb-run)")
class DesktopGpuTab(unittest.TestCase):
    def test_gpu_tab_refreshes_off_the_ui_thread(self):
        import tkinter as tk
        root = tk.Tk()
        self.addCleanup(root.destroy)
        with tempfile.TemporaryDirectory() as tmp:
            app = launcher.Launcher(root, Path(tmp) / "settings.json")
            titles = [app.tabs.tab(tab, "text") for tab in app.tabs.tabs()]
            self.assertEqual(titles, ["Game", "Setup", "GPU", "Log"])

            def settle():
                deadline = time.monotonic() + 5
                while app.gpu_button.instate(["disabled"]) and time.monotonic() < deadline:
                    root.update()
                    time.sleep(0.005)
                self.assertFalse(app.gpu_button.instate(["disabled"]))

            settle()  # The automatic refresh at start-up.
            app.refresh_gpus(FIXTURES / "multi-gpu")
            self.assertTrue(app.gpu_button.instate(["disabled"]))
            settle()
            self.assertEqual(app.gpu_report["status"], "available")
            self.assertIn("GeForce RTX 4070", app.gpu_text.get("1.0", "end"))
            self.assertIn("2 graphics card(s) found", app.gpu_status.get())
            self.assertTrue(app.gpu_text.cget("state") == "disabled")
            app.refresh_gpus(FIXTURES / "no-drm")
            settle()
            self.assertEqual(app.gpu_status.get(), "GPU detection unavailable.")


if __name__ == "__main__":
    unittest.main()
