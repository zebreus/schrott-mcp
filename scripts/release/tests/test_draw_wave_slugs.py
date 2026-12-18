#!/usr/bin/env python3
"""Exercise wave-draw CLI boundaries with a synthetic, non-production pool."""

import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from contextlib import closing
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[1] / "draw_wave_slugs.py"


class DrawWaveSlugsTests(unittest.TestCase):
    def test_explicit_missing_exclusion_file_stops_draw(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            db = root / "public.db"
            conn = sqlite3.connect(db)
            conn.execute("CREATE TABLE traders(slug TEXT, state TEXT, website TEXT, street TEXT)")
            conn.execute("INSERT INTO traders VALUES('ni-test-example', 'NI', '', '')")
            conn.commit()
            conn.close()
            missing = root / "missing-exclusions.txt"
            output = root / "wave.json"
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--db", str(db), "--anzahl", "1",
                 "--shards", "1", "--pro-shard", "1", "--ausschluss", str(missing),
                 "--ausgabe", str(output)],
                text=True, capture_output=True, check=False,
            )
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertFalse(output.exists(), "a draw must not be published without exclusions")
            self.assertIn(str(missing), result.stdout + result.stderr)

    def test_explicit_selection_cannot_ignore_an_excluded_slug(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            selection = root / "selection.txt"
            exclusion = root / "exclusion.txt"
            output = root / "wave.json"
            selection.write_text("ni-test-example\n", encoding="utf-8")
            exclusion.write_text("ni-test-example\n", encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--anzahl", "1", "--shards", "1",
                 "--pro-shard", "1", "--auswahl", str(selection),
                 "--ausschluss", str(exclusion), "--ausgabe", str(output)],
                text=True, capture_output=True, check=False,
            )
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertFalse(output.exists(), "an excluded slug must not be published")

    def test_explicit_selection_requires_exclusion_file_to_exist(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            selection = root / "selection.txt"
            missing = root / "missing.txt"
            output = root / "wave.json"
            selection.write_text("ni-test-example\n", encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--anzahl", "1", "--shards", "1",
                 "--pro-shard", "1", "--auswahl", str(selection),
                 "--ausschluss", str(missing), "--ausgabe", str(output)],
                text=True, capture_output=True, check=False,
            )
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertFalse(output.exists())
            self.assertIn(str(missing), result.stdout + result.stderr)

    def test_explicit_selection_rejects_slug_in_git_scope(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            subprocess.run(["git", "init", "-q", str(root)], check=True)
            dossier = root / "dossiers" / "ni-test-example.md"
            dossier.parent.mkdir()
            dossier.write_text("before\n", encoding="utf-8")
            subprocess.run(["git", "add", "dossiers"], cwd=root, check=True)
            subprocess.run(
                ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                 "commit", "-qm", "fixture"], cwd=root, check=True,
            )
            dossier.write_text("after\n", encoding="utf-8")
            selection = root / "selection.txt"
            selection.write_text("ni-test-example\n", encoding="utf-8")
            output = root / "wave.json"
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--anzahl", "1", "--shards", "1",
                 "--pro-shard", "1", "--auswahl", str(selection),
                 "--ausschluss-scope", "HEAD", "--ausgabe", str(output)],
                cwd=root, text=True, capture_output=True, check=False,
            )
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertFalse(output.exists())

    def test_json_scope_exclusion_filters_pool(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            db = root / "public.db"
            conn = sqlite3.connect(db)
            conn.execute("CREATE TABLE traders(slug TEXT, state TEXT, website TEXT, street TEXT)")
            conn.executemany("INSERT INTO traders VALUES(?, 'NI', '', '')",
                             [("ni-test-example",), ("ni-fresh-example",)])
            conn.commit()
            conn.close()
            exclusion = root / "scope.json"
            exclusion.write_text(json.dumps(["ni-test-example"]), encoding="utf-8")
            output = root / "wave.json"
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--db", str(db), "--anzahl", "1",
                 "--shards", "1", "--pro-shard", "1", "--ausschluss", str(exclusion),
                 "--ausgabe", str(output)],
                text=True, capture_output=True, check=False,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            payload = json.loads(output.read_text(encoding="utf-8"))
            self.assertEqual(payload["shards"][0]["slugs"], ["ni-fresh-example"])
            self.assertEqual(payload["pool_groesse"], 1)

    def test_invalid_json_exclusions_fail_closed(self):
        for contents in ('["ni-test-example",', '{"slugs": ["ni-test-example"]}',
                         '["ni-test-example", 1]'):
            with self.subTest(contents=contents), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                selection = root / "selection.txt"
                selection.write_text("ni-test-example\n", encoding="utf-8")
                exclusion = root / "scope.json"
                exclusion.write_text(contents, encoding="utf-8")
                output = root / "wave.json"
                result = subprocess.run(
                    [sys.executable, str(SCRIPT), "--anzahl", "1", "--shards", "1",
                     "--pro-shard", "1", "--auswahl", str(selection),
                     "--ausschluss", str(exclusion), "--ausgabe", str(output)],
                    text=True, capture_output=True, check=False,
                )
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertFalse(output.exists())

    def test_explicit_selection_rejects_slug_from_json_scope(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            selection = root / "selection.txt"
            selection.write_text("ni-test-example\n", encoding="utf-8")
            exclusion = root / "scope.json"
            exclusion.write_text('["ni-test-example"]', encoding="utf-8")
            output = root / "wave.json"
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--anzahl", "1", "--shards", "1",
                 "--pro-shard", "1", "--auswahl", str(selection),
                 "--ausschluss", str(exclusion), "--ausgabe", str(output)],
                text=True, capture_output=True, check=False,
            )
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("ni-test-example", result.stdout + result.stderr)
            self.assertFalse(output.exists())

    def test_invalid_text_exclusion_preserves_existing_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            selection = root / "selection.txt"
            selection.write_text("ni-test-example\n", encoding="utf-8")
            exclusion = root / "exclusion.txt"
            exclusion.write_text('"ni-test-example",\n', encoding="utf-8")
            output = root / "wave.json"
            output.write_text("old output\n", encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--anzahl", "1", "--shards", "1",
                 "--pro-shard", "1", "--auswahl", str(selection),
                 "--ausschluss", str(exclusion), "--ausgabe", str(output)],
                text=True, capture_output=True, check=False,
            )
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(output.read_text(encoding="utf-8"), "old output\n")

    def test_explicit_selection_accepts_nonexcluded_slug(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            selection = root / "selection.txt"
            selection.write_text("ni-fresh-example\n", encoding="utf-8")
            exclusion = root / "exclusion.txt"
            exclusion.write_text("# prior wave\nni-test-example\n", encoding="utf-8")
            output = root / "wave.json"
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--anzahl", "1", "--shards", "1",
                 "--pro-shard", "1", "--auswahl", str(selection),
                 "--ausschluss", str(exclusion), "--ausgabe", str(output)],
                text=True, capture_output=True, check=False,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            payload = json.loads(output.read_text(encoding="utf-8"))
            self.assertEqual(payload["shards"][0]["slugs"], ["ni-fresh-example"])


class DrawWaveScopeTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.env = {key: value for key, value in os.environ.items()
                    if not key.startswith("GIT_")}
        self.env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        self._git("-c", "core.hooksPath=" + os.devnull, "init", "-q", ".")
        self.dossier = self.root / "dossiers" / "ni-test-example.md"
        self.dossier.parent.mkdir()
        self.dossier.write_text("before\n", encoding="utf-8")
        self._git("add", "--", "dossiers")
        self.base = self._git("write-tree")
        self.dossier.write_text("after\n", encoding="utf-8")
        self._git("add", "--", "dossiers")
        self.db = self.root / "pool.db"
        with closing(sqlite3.connect(self.db)) as conn, conn:
            conn.execute("CREATE TABLE traders(slug TEXT, state TEXT, website TEXT, street TEXT)")
            conn.executemany("INSERT INTO traders VALUES (?, 'NI', '', '')",
                             [("ni-test-example",), ("ni-fresh-example",)])
        self.selection = self.root / "selection.txt"
        self.output = self.root / "wave.json"
        self.previous_output = b"existing scope output\n"

    def tearDown(self):
        object_types = self._git("cat-file", "--batch-all-objects", "--batch-check=%(objecttype)")
        self.assertNotIn("commit", object_types.splitlines())

    def _git(self, *args):
        return subprocess.run(
            ["git", *args], cwd=self.root, env=self.env,
            text=True, capture_output=True, check=True,
        ).stdout.strip()

    def _draw(self, mode, base, cwd=None, slug="ni-test-example"):
        self.selection.write_text(slug + "\n", encoding="utf-8")
        self.output.write_bytes(self.previous_output)
        command = [sys.executable, str(SCRIPT), "--db", str(self.db),
                   "--anzahl", "1", "--shards", "1", "--pro-shard", "1",
                   "--ausschluss-scope=" + base, "--ausgabe", str(self.output)]
        if mode == "selection":
            command.extend(["--auswahl", str(self.selection)])
        return subprocess.run(command, cwd=cwd or self.root, env=self.env,
                              text=True, capture_output=True, check=False)

    def test_invalid_scope_bases_preserve_output_in_both_modes(self):
        blob = self._git("rev-parse", ":dossiers/ni-test-example.md")
        invalid_bases = ("", " \t\n", "--name-only", "--stat", "--", "-R",
                         "--output=unexpected-scope-output.txt", "--all",
                         "no-such-review-ref", self.base + ".." + self.base,
                         "^" + self.base, self.base + "\n" + self.base, blob)
        for mode in ("pool", "selection"):
            for base in invalid_bases:
                with self.subTest(mode=mode, base=base):
                    result = self._draw(mode, base)
                    self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                    self.assertEqual(self.output.read_bytes(), self.previous_output)
                    self.assertIn("Ausschluss-Scope", result.stderr)
                    self.assertNotIn("Traceback", result.stderr)
                    self.assertFalse((self.root / "unexpected-scope-output.txt").exists())

    def test_scope_is_identical_from_root_and_subdirectory(self):
        nested = self.root / "nested" / "working-directory"
        nested.mkdir(parents=True)
        self._git("update-ref", "refs/tags/scope-tree", self.base)
        self._git("config", "diff.relative", "true")
        for base in (self.base, "scope-tree"):
            for mode, slug in (("pool", "ni-test-example"),
                               ("selection", "ni-test-example"),
                               ("selection", "ni-fresh-example")):
                outputs = []
                for cwd in (self.root, nested):
                    with self.subTest(base=base, mode=mode, slug=slug, cwd=cwd):
                        result = self._draw(mode, base, cwd=cwd, slug=slug)
                        outputs.append(self.output.read_bytes())
                        self.assertIn(f"Ausgeschlossen (Scope seit {base}): 1 Dossiers", result.stdout)
                        if mode == "selection" and slug == "ni-test-example":
                            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                            self.assertEqual(self.output.read_bytes(), self.previous_output)
                        else:
                            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                            payload = json.loads(self.output.read_text(encoding="utf-8"))
                            self.assertEqual(payload["shards"][0]["slugs"], ["ni-fresh-example"])
                            self.assertEqual(payload["pool_groesse"], 1)
                with self.subTest(base=base, mode=mode, slug=slug, comparison="outputs"):
                    self.assertEqual(outputs[0], outputs[1])

    def test_scope_excludes_untracked_dossiers_but_no_other_paths(self):
        nested = self.root / "nested"
        nested.mkdir()
        (self.root / ".gitignore").write_text("dossiers/ignored/\n", encoding="utf-8")
        for rel in ("dossiers/ni/ni-new-example.md", "dossiers/ignored/ni-ignored-example.md",
                    "research/ni-fresh-example.md", "other/dossiers/ni-fresh-example.md",
                    "dossiers/ni-fresh-example.txt"):
            path = self.root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("new fixture\n", encoding="utf-8")
        self.assertEqual(self._git("check-ignore", "dossiers/ignored/ni-ignored-example.md"),
                         "dossiers/ignored/ni-ignored-example.md")
        with closing(sqlite3.connect(self.db)) as conn, conn:
            conn.executemany("INSERT INTO traders VALUES (?, 'NI', '', '')",
                             [("ni-new-example",), ("ni-ignored-example",)])
        db_before = self.db.read_bytes()
        for cwd in (self.root, nested):
            for mode, slug in (("pool", "ni-fresh-example"),
                               ("selection", "ni-new-example"),
                               ("selection", "ni-ignored-example"),
                               ("selection", "ni-fresh-example")):
                with self.subTest(mode=mode, slug=slug, cwd=cwd):
                    result = self._draw(mode, self.base, cwd=cwd, slug=slug)
                    self.assertIn(f"Ausgeschlossen (Scope seit {self.base}): 3 Dossiers", result.stdout)
                    if mode == "selection" and slug != "ni-fresh-example":
                        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                        self.assertEqual(self.output.read_bytes(), self.previous_output)
                    else:
                        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                        payload = json.loads(self.output.read_text(encoding="utf-8"))
                        self.assertEqual(payload["shards"][0]["slugs"], ["ni-fresh-example"])
                        self.assertEqual(payload["pool_groesse"], 1)
                    self.assertEqual(self.db.read_bytes(), db_before)

    def test_scope_excludes_both_rename_slugs_and_deleted_dossiers(self):
        nested = self.root / "nested"
        nested.mkdir()
        deleted = self.root / "dossiers" / "ni" / "ni-deleted-example.md"
        deleted.parent.mkdir()
        outside = self.root / "research" / "ni-fresh-example.md"
        outside.parent.mkdir()
        non_dossier = self.root / "dossiers" / "ni-fresh-example.txt"
        for path in (deleted, outside, non_dossier):
            path.write_text("before\n", encoding="utf-8")
        self._git("add", "--", "dossiers", "research")
        self.base = self._git("write-tree")
        self.dossier.rename(self.dossier.with_name("ni-renamed-example.md"))
        deleted.unlink()
        for path in (outside, non_dossier):
            path.write_text("after\n", encoding="utf-8")
        self._git("add", "-A", "--", "dossiers", "research")
        self._git("config", "diff.renames", "true")
        self.assertIn("R100", self._git("diff", "--name-status", self.base, "--", "dossiers/"))
        with closing(sqlite3.connect(self.db)) as conn, conn:
            conn.executemany("INSERT INTO traders VALUES (?, 'NI', '', '')",
                             [("ni-renamed-example",), ("ni-deleted-example",)])
        for cwd in (self.root, nested):
            for mode, slug in (("pool", "ni-fresh-example"),
                               ("selection", "ni-test-example"),
                               ("selection", "ni-renamed-example"),
                               ("selection", "ni-deleted-example"),
                               ("selection", "ni-fresh-example")):
                with self.subTest(mode=mode, slug=slug, cwd=cwd):
                    result = self._draw(mode, self.base, cwd=cwd, slug=slug)
                    self.assertIn(f"Ausgeschlossen (Scope seit {self.base}): 3 Dossiers", result.stdout)
                    if mode == "selection" and slug != "ni-fresh-example":
                        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                        self.assertEqual(self.output.read_bytes(), self.previous_output)
                    else:
                        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                        payload = json.loads(self.output.read_text(encoding="utf-8"))
                        self.assertEqual(payload["shards"][0]["slugs"], ["ni-fresh-example"])
                        self.assertEqual(payload["pool_groesse"], 1)

    def test_clean_tree_scope_keeps_untouched_dossiers_eligible(self):
        base = self._git("write-tree")
        nested = self.root / "nested"
        nested.mkdir()
        for cwd in (self.root, nested):
            for mode in ("pool", "selection"):
                with self.subTest(mode=mode, cwd=cwd):
                    result = self._draw(mode, base, cwd=cwd)
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    self.assertIn(f"Ausgeschlossen (Scope seit {base}): 0 Dossiers", result.stdout)
                    payload = json.loads(self.output.read_text(encoding="utf-8"))
                    if mode == "selection":
                        self.assertEqual(payload["shards"][0]["slugs"], ["ni-test-example"])
                        self.assertEqual(payload["pool_groesse"], 1)
                    else:
                        self.assertEqual(payload["pool_groesse"], 2)

    def test_scope_handles_nul_delimited_paths_without_git_quoting(self):
        nested = self.root / "nested"
        nested.mkdir()
        tracked_slug = "ni-tab\tname-example"
        tracked = self.root / "dossiers" / "quoted\nparent" / (tracked_slug + ".md")
        tracked.parent.mkdir()
        tracked.write_text("before\n", encoding="utf-8")
        self._git("add", "--", "dossiers")
        self.base = self._git("write-tree")
        tracked.write_text("after\n", encoding="utf-8")
        slugs = [tracked_slug, "ni-caf\u00e9-example", "ni-space name-example"]
        for slug in slugs[1:]:
            (self.root / "dossiers" / (slug + ".md")).write_text("new\n", encoding="utf-8")
        if os.name == "posix":
            raw_dir = self.root / "dossiers" / os.fsdecode(b"raw-\xff")
            raw_dir.mkdir()
            (raw_dir / "ni-raw-directory-example.md").write_text("new\n", encoding="utf-8")
            slugs.append("ni-raw-directory-example")
        self._git("config", "core.quotePath", "true")
        self._git("config", "diff.relative", "true")
        with closing(sqlite3.connect(self.db)) as conn, conn:
            conn.execute("DELETE FROM traders")
            conn.executemany("INSERT INTO traders VALUES (?, 'NI', '', '')",
                             [(slug,) for slug in slugs + ["ni-fresh-example"]])
        for cwd in (self.root, nested):
            for mode, slug in [("pool", "ni-fresh-example")] + [
                    ("selection", slug) for slug in slugs + ["ni-fresh-example"]]:
                with self.subTest(mode=mode, slug=slug, cwd=cwd):
                    result = self._draw(mode, self.base, cwd=cwd, slug=slug)
                    self.assertIn(f"Ausgeschlossen (Scope seit {self.base}): {len(slugs)} Dossiers",
                                  result.stdout)
                    if mode == "selection" and slug != "ni-fresh-example":
                        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                        self.assertEqual(self.output.read_bytes(), self.previous_output)
                    else:
                        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                        payload = json.loads(self.output.read_text(encoding="utf-8"))
                        self.assertEqual(payload["shards"][0]["slugs"], ["ni-fresh-example"])
                        self.assertEqual(payload["pool_groesse"], 1)


if __name__ == "__main__":
    unittest.main()
