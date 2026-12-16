import json
from pathlib import Path
import runpy
import unittest

ROOT = Path(__file__).resolve().parents[1]
tool = runpy.run_path(str(ROOT / "scripts/hardware-evidence.py"))


class HardwareEvidence(unittest.TestCase):
    def setUp(self):
        # Synthetic validation only; no output is published as device evidence.
        self.native = dict(
            schema=2,
            supervisor_exit=1,
            checks={"startup": "FAIL", "shutdown": "NOT RUN"},
            manual_observations={"checks": {}, "seat_provider": "unknown"},
            commit="a" * 40,
            distribution="fixture",
            kernel="fixture",
            mesa_rpm=None,
            observed_enabled_modes={},
            observed_output_configuration={},
        )
        self.meta = dict(
            package_version="fixture",
            test_date="2026-12-11",
            gpu_vendor_class="unknown",
            driver="unknown",
            input_classes=[],
            keyboard_layout="unknown",
            power_provider="unknown",
            audio_provider="unknown",
            operator_notes="Synthetic validation only",
        )

    def export(self):
        return tool["build"](
            json.dumps(self.native).encode(), "reviewed.json", self.meta
        )

    def test_schema_and_failure_preservation(self):
        self.assertEqual(
            json.loads(
                (
                    ROOT / "docs/evidence/compatibility/aurora-hardware-schema.json"
                ).read_text()
            ),
            tool["SCHEMA"],
        )
        checks = self.export()["checks"]
        self.assertEqual(checks["startup"], "FAIL")
        self.assertEqual(checks["function_row"], "NOT RUN")

    def test_invalid_evidence(self):
        for key, val in [
            ("startup", "PASS"),
            ("unknown", "PASS"),
            ("function_row", "CERTIFIED"),
        ]:
            self.native["manual_observations"]["checks"] = {key: val}
            with self.assertRaises(ValueError):
                self.export()
        self.native["manual_observations"]["checks"] = {}
        self.meta["serial"] = "private"
        with self.assertRaises(ValueError):
            self.export()

    def test_no_auto_promotion(self):
        self.native["checks"]["hotplug"] = "PASS"
        with self.assertRaises(ValueError):
            self.export()


if __name__ == "__main__":
    unittest.main()
