"""Exercise only the release-cycle lock against a private temporary directory.

No checkout, disk preflight, export, build, probe or release command runs.
"""

import fcntl
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


CYCLE = Path(__file__).resolve().parents[1] / "run_cycle.sh"
START = 'PROBE_DIR="$ROOT/target/predeploy-$SHORT"\n'
STOP = "# Der **Plattenplatz**"
ENTERED = "SYNTHETIC_GUARDED_SECTION"


class RunCycleLockTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = CYCLE.read_text(encoding="utf-8")
        if source.count(START) != 1 or source.count(STOP) != 1:
            raise AssertionError("lock fixture boundaries must be unique")
        start, stop = source.index(START), source.index(STOP)
        if not start < stop < source.index('echo "== candidate $COMMIT =="'):
            raise AssertionError("lock must precede preflight and export")
        cls.section = source[start:stop]

    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="cycle-lock-", dir="/tmp/opencode")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def run_section(self, *, root=None, path="/usr/bin:/bin", tail=""):
        return subprocess.run(
            ["/bin/bash", "--noprofile", "--norc", "-c",
             "set -euo pipefail\n" + self.section + f"printf '{ENTERED}\\n'\n" + tail],
            env={"PATH": path, "LC_ALL": "C", "ROOT": str(root or self.root),
                 "SHORT": "abcdef01"},
            cwd=self.root, capture_output=True, text=True, timeout=5,
        )

    def assert_blocked(self, result):
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertNotIn(ENTERED, result.stdout)
        self.assertIn("CYCLE-LOCK:", result.stderr)

    def test_existing_directory_lock_blocks_even_another_candidate(self):
        fd = os.open(self.root, os.O_RDONLY | os.O_DIRECTORY)
        try:
            # A shared holder detects regressions to requesting only LOCK_SH.
            for mode in (fcntl.LOCK_EX, fcntl.LOCK_SH):
                with self.subTest(mode=mode):
                    fcntl.flock(fd, mode | fcntl.LOCK_NB)
                    self.assert_blocked(self.run_section())
        finally:
            os.close(fd)
        result = self.run_section()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(ENTERED, result.stdout)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_lock_survives_child_and_denies_another_independent_open_until_exit(self):
        result = self.run_section(tail=r'''
            ( : )
            exec {peer}<"$ROOT"
            if flock --exclusive --nonblock "$peer"; then exit 90; else status=$?; fi
            [[ $status == 1 ]] || exit 91
            exit 42
        ''')
        self.assertEqual(result.returncode, 42, result.stdout + result.stderr)
        self.assertEqual(self.run_section().returncode, 0)

    def test_unavailable_lock_tool_or_directory_fails_closed(self):
        self.assert_blocked(self.run_section(path="/nonexistent-synthetic-lock-path"))
        self.assert_blocked(self.run_section(root=self.root / "missing"))


if __name__ == "__main__":
    unittest.main()
