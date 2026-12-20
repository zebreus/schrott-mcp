#!/usr/bin/env python3
"""Exercise the frontmatter checker CLI on isolated synthetic dossiers."""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[3] / "tools" / "check_frontmatter.py"


class CheckFrontmatterTests(unittest.TestCase):
    def run_checker(self, frontmatter):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            (root / "tools").mkdir()
            (root / "dossiers" / "hh").mkdir(parents=True)
            script = root / "tools" / SCRIPT.name
            shutil.copyfile(SCRIPT, script)
            (root / "dossiers" / "hh" / "hh-fixture.md").write_text(
                f"---\n{frontmatter}\n---\n\n## Timeline\n", encoding="utf-8"
            )
            return subprocess.run(
                [sys.executable, "-B", str(script), "hh-fixture"],
                text=True, capture_output=True, check=False,
            )

    def test_folded_opening_hours_and_quotes_are_accepted(self):
        cases = {
            "plain hours": (
                "slug: hh-fixture\n"
                "opening_hours: Mo-Do 10:00-18:00, Fr 10:00-12:00 u. 13:30-18:00, Sa 11:00-17:00, So\n"
                "  geschlossen"
            ),
            "single quoted": "slug: hh-fixture\nname: 'Goldschanze\n  GmbH'",
            "double quoted": 'slug: hh-fixture\nname: "Goldschanze\n  GmbH"',
            "double quoted valid escape": 'slug: hh-fixture\nname: "Gold\\nGmbH"',
        }
        for name, frontmatter in cases.items():
            with self.subTest(name=name):
                result = self.run_checker(frontmatter)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("Geprueft: 1 | Fehler: 0", result.stdout)

    def test_invalid_folded_and_unfolded_frontmatter_is_rejected(self):
        cases = {
            "orphan continuation": "  stray",
            "duplicate key": "slug: hh-fixture\nslug: hh-other",
            "unknown key": "slug: hh-fixture\nunknown_field: value",
            "block scalar": "slug: hh-fixture\nopening_hours: >\n  geschlossen",
            "folded comment": "slug: hh-fixture\nopening_hours: Mo-Fr\n  geschlossen # note",
            "dash suffix is not the closing delimiter": "slug: hh-fixture\nname: text---\n  tail # note",
            "unbalanced quote": "slug: hh-fixture\nopening_hours: 'Mo-Fr",
            "folded invalid escape": 'slug: hh-fixture\nname: "Gold\n  \\q"',
            "plain invalid escape": 'slug: hh-fixture\nname: "Gold\\q"',
            "trailing backslash": 'slug: hh-fixture\nname: "Gold\\"',
        }
        for name, frontmatter in cases.items():
            with self.subTest(name=name):
                result = self.run_checker(frontmatter)
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("Fehler: 1", result.stdout)


if __name__ == "__main__":
    unittest.main()
