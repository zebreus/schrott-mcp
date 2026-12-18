"""Isolated SHORT-length contract for the Wave-E verifier installer.

The release cycle accepts 7-40 lowercase hex digits (see test_run_cycle_guard).
The installer runs only after build/probe, so it must accept the same range
instead of failing late. Copies of the installer and synthetic templates run
in a temporary tree; the real checkout is never written to.
"""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


INSTALLER = Path(__file__).resolve().parents[1] / "install_wave_e_verifier.py"
VERIFIER_TEMPLATE = "wave-e-SHORT-seed-expectations.json verify-wave-e-postrollout-SHORT.py wave_e_SHORT_verifier\n"
TEST_TEMPLATE = "verify-wave-e-postrollout-SHORT.py wave_e_SHORT_verifier wave_e_SHORT\n"


class InstallWaveEVerifierShortTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="wave-e-installer-", dir="/tmp/opencode")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        release = self.root / "scripts" / "release"
        release.mkdir(parents=True)
        shutil.copyfile(INSTALLER, release / INSTALLER.name)
        (self.root / "scripts" / "verify-wave-e-postrollout-SHORT.py").write_text(
            VERIFIER_TEMPLATE, encoding="utf-8")
        (self.root / "scripts" / "test_verify_wave_e_postrollout-SHORT.py").write_text(
            TEST_TEMPLATE, encoding="utf-8")

    def run_installer(self, short):
        return subprocess.run(
            [sys.executable, "-B", str(self.root / "scripts" / "release" / INSTALLER.name),
             "--short", short],
            capture_output=True, text=True, timeout=10,
        )

    def installed_files(self):
        return sorted(p.name for p in (self.root / "scripts").iterdir()
                      if "SHORT" not in p.name and p.is_file())

    def test_accepts_cycle_lengths_13_and_40(self):
        for short in ("a" * 13, "b" * 40):
            with self.subTest(length=len(short)):
                result = self.run_installer(short)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn(f"verify-wave-e-postrollout-{short}.py", self.installed_files())
                self.assertIn(f"test_verify_wave_e_postrollout_{short}.py", self.installed_files())
                body = (self.root / "scripts" / f"verify-wave-e-postrollout-{short}.py").read_text()
                self.assertNotIn("SHORT", body.replace(short, ""))

    def test_rejects_out_of_range_before_any_write(self):
        for short in ("a" * 6, "a" * 41, "ABCDEF0"):
            with self.subTest(short=short):
                result = self.run_installer(short)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.installed_files(), [])


if __name__ == "__main__":
    unittest.main()
