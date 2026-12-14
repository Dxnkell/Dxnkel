"""The Linux launcher's options come from the generated settings schema."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import launcher

SCHEMA = launcher.SETTINGS_SCHEMA
# Launcher option -> setting key, for the options passed as LARP_* variables.
MAPPED = {"resolution": "resolution", "frame_rate": "frame_rate", "display_mode": "display_mode",
          "upscaler": "upscaler", "frame_generation": "frame_generation"}


class SchemaTests(unittest.TestCase):
    def test_each_option_sends_a_value_of_its_setting(self):
        for option, key in MAPPED.items():
            choices = SCHEMA[key]["choices"]
            shown = [c for c in launcher.OPTIONS[option] if c != launcher.DEFAULT]
            self.assertEqual(sorted(c.lower() for c in shown), sorted(choices), option)
            self.assertEqual(SCHEMA[key]["env"], "LARP_" + option.upper(), option)

    def test_scales_are_the_upscaler_modes(self):
        self.assertEqual(sorted(name.lower() for name in launcher.SCALES),
                         sorted(SCHEMA["upscaler_mode"]["choices"]))
        self.assertEqual(SCHEMA["upscaler_mode"]["env"], "LARP_UPSCALER_SCALE")

    def test_values_saved_by_the_previous_launcher_still_load(self):
        previous = {
            "resolution": ("1280x720", "1280x800", "1664x936", "1680x1050", "1920x1080", "1920x1200",
                           "2560x1440", "2560x1600", "3440x1440", "3840x2160", "3840x2400"),
            "frame_rate": ("20", "30", "40", "60", "90", "120"),
            "display_mode": ("Borderless", "Windowed"),
            "upscaler": ("Off", "FSR", "DLSS", "XeSS"),
            "frame_generation": ("Off", "2x", "3x", "4x"),
        }
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "launcher.json"
            for option, values in previous.items():
                for value in (launcher.DEFAULT, *values):
                    path.write_text(json.dumps({option: value}), encoding="utf-8")
                    self.assertEqual(launcher.settings(path)[option], value, option)

    def test_new_profiles_keep_their_defaults(self):
        with tempfile.TemporaryDirectory() as folder:
            values = launcher.settings(Path(folder) / "none.json")
        for option in ("resolution", "frame_rate", "display_mode", "upscaler", "upscaler_scale"):
            self.assertEqual(values[option], launcher.DEFAULT, option)
        self.assertEqual(values["frame_generation"], "Off")

    def test_unknown_values_are_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "launcher.json"
            path.write_text(json.dumps({"frame_rate": "75"}), encoding="utf-8")
            with self.assertRaises(ValueError):
                launcher.settings(path)


if __name__ == "__main__":
    unittest.main()
