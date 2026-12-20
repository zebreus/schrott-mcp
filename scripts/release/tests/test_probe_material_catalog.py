"""Synthetic v19 material-catalog checks; no production, network or server boot."""

import hashlib
import importlib.util
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
import unittest
from contextlib import closing
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("catalog_probe", ROOT / "scripts/probe_release.py")
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)

PIPELINE = "crates/ingestion/src/pipeline.rs"
COMMIT = "a" * 40
DECLARATION = "const MATERIAL_CATALOG: &[(&str, &str, &str, &str, &str)] = &["
HEADER = f'''//! Synthetic candidate, with a line comment inside the array.
use super::seed_traders::seed_traders;
{DECLARATION}
    // ("not-seeded", "Comment", "sonstige", "EUR/kg", "Ignore this tuple"),
'''
SHEET_METAL_ROW = '    ("fixture-blech", "Blech — Größe", "kunststoff", "EUR/t", "Probe, mit … // wörtlich"),'
ALLOY_ROW = '''    (
        "fixture-legierung", "Legierung", "edelmetall", "EUR/g", "",
    ),'''


def rust_source(*rows):
    return (HEADER + "\n".join(rows) + "\n];\n").encode("utf-8")


BLOB = rust_source(SHEET_METAL_ROW, ALLOY_ROW)
# The oracle and the SQLite rows do not come from probe's loader.
CATALOG = {
    "fixture-blech": {"name_de": "Blech — Größe", "category": "kunststoff",
                      "unit": "EUR/t", "description": "Probe, mit … // wörtlich"},
    "fixture-legierung": {"name_de": "Legierung", "category": "edelmetall",
                          "unit": "EUR/g", "description": ""},
}
PHASES = ("source", "first boot", "second boot")
MATERIAL_DDL = '''CREATE TABLE materials (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    name_de TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'sonstige',
    unit TEXT NOT NULL DEFAULT 'EUR/kg',
    description TEXT NOT NULL DEFAULT '',
    extra_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL
)'''


class MaterialCatalogSourceTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.repo = Path(temp.name)
        self.export = self.repo / "candidate #export"
        self.pipeline = self.export / PIPELINE
        self.pipeline.parent.mkdir(parents=True)
        self.pipeline.write_bytes(BLOB)

    def load(self, blob=BLOB, *, commit=COMMIT, object_type=b"commit\n"):
        cat_file = ("git", "--no-replace-objects", "-C", str(self.repo), "cat-file")
        outputs = {(*cat_file, "-t", COMMIT): object_type, (*cat_file, "blob", f"{COMMIT}:{PIPELINE}"): blob}

        def git_output(command):
            return outputs[tuple(command)]

        git = SimpleNamespace(check_output=git_output, CalledProcessError=subprocess.CalledProcessError)
        with patch.multiple(probe, ROOT=self.repo, subprocess=git):
            return probe.load_material_catalog(commit, self.export)

    def test_reads_versioned_catalog_and_reports_source_not_binary_binding(self):
        # The working tree deliberately disagrees with the immutable Git blob.
        checkout_pipeline = self.repo / PIPELINE
        checkout_pipeline.parent.mkdir(parents=True)
        checkout_pipeline.write_bytes(rust_source(ALLOY_ROW))
        catalog, evidence = self.load()
        self.assertEqual(catalog, CATALOG)
        self.assertEqual(evidence["commit"], COMMIT)
        self.assertEqual(evidence["source_path"], PIPELINE)
        self.assertEqual(evidence["source_sha256"], hashlib.sha256(BLOB).hexdigest())
        canonical = json.dumps(CATALOG, sort_keys=True, ensure_ascii=False,
                               separators=(",", ":")).encode("utf-8")
        self.assertEqual(evidence["catalog_sha256"], hashlib.sha256(canonical).hexdigest())
        self.assertIs(evidence["exported_source_matches_commit"], True)
        self.assertIs(evidence["binary_catalog_binding_verified"], False)

    def test_recognizes_the_actual_seed_source(self):
        blob = (ROOT / PIPELINE).read_bytes()
        self.pipeline.write_bytes(blob)
        catalog, _ = self.load(blob)
        self.assertEqual(catalog["gold"]["unit"], "EUR/g")
        self.assertEqual(catalog["katalysatoren"]["unit"], "EUR/Stk")
        self.assertEqual(catalog["optische-datentraeger"]["category"], "kunststoff")

    def test_reads_real_commit_with_unborn_head_and_ignores_replace_ref(self):
        repo = self.repo / "git-fixture"
        repo.mkdir()
        # Avoid inherited Git directories, config, and replacement settings.
        env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                   GIT_AUTHOR_NAME="Fixture", GIT_AUTHOR_EMAIL="fixture@example.invalid",
                   GIT_COMMITTER_NAME="Fixture", GIT_COMMITTER_EMAIL="fixture@example.invalid")

        def git(*args, data=None):
            return subprocess.check_output(["git", "-C", str(repo), *args], input=data, stderr=subprocess.PIPE)

        def commit_with_catalog(blob):
            oid = git("hash-object", "-w", "--stdin", data=blob).decode("ascii").strip()
            entry_type = "100644 blob"
            for name in reversed(Path(PIPELINE).parts):
                entry = f"{entry_type} {oid}\t{name}\n".encode("ascii")
                oid = git("mktree", data=entry).decode("ascii").strip()
                entry_type = "040000 tree"
            return git("commit-tree", oid, "-m", "Material catalog fixture").decode("ascii").strip()

        with patch.dict(os.environ, env, clear=True), patch.object(probe, "ROOT", repo):
            git("init", "--bare", "--quiet", "--template=")
            commit = commit_with_catalog(BLOB)
            self.pipeline.write_bytes(git("cat-file", "blob", f"{commit}:{PIPELINE}"))
            replacement = rust_source(ALLOY_ROW)
            git("replace", commit, commit_with_catalog(replacement))
            self.assertEqual(git("cat-file", "blob", f"{commit}:{PIPELINE}"), replacement)
            with self.assertRaises(subprocess.CalledProcessError):
                git("rev-parse", "--verify", "--quiet", "HEAD")
            catalog, evidence = probe.load_material_catalog(commit, self.export)

        self.assertEqual(catalog, CATALOG)
        self.assertEqual(evidence["commit"], commit)
        self.assertEqual(evidence["source_sha256"], hashlib.sha256(BLOB).hexdigest())

    def test_catalog_requires_matching_export_even_when_values_match(self):
        self.pipeline.unlink()
        with self.assertRaisesRegex(ValueError, "exported material catalog"):
            self.load()
        self.pipeline.write_bytes(BLOB + b"// same values, different source bytes\n")
        with self.assertRaisesRegex(ValueError, "exported material catalog"):
            self.load()

    def test_catalog_requires_full_id_of_a_commit(self):
        with self.assertRaisesRegex(ValueError, "full commit"):
            self.load(commit="HEAD")
        with self.assertRaisesRegex(ValueError, "not a commit"):
            self.load(object_type=b"tree\n")

    def test_empty_duplicate_or_unsupported_source_is_not_partially_accepted(self):
        for case, blob in (
            ("empty", rust_source()),
            ("duplicate", rust_source(SHEET_METAL_ROW, SHEET_METAL_ROW)),
            ("blank slug", rust_source(SHEET_METAL_ROW, ALLOY_ROW.replace("fixture-legierung", "  "))),
            ("wrong arity", rust_source(SHEET_METAL_ROW, '    ("other", "Other", "sonstige", "EUR/g"),')),
            ("nonstring field", rust_source(SHEET_METAL_ROW, ALLOY_ROW.replace('"EUR/g"', '42'))),
            ("unsupported expression", rust_source(SHEET_METAL_ROW, "    make_material!(),")),
            ("commented declaration", f"// {DECLARATION}{SHEET_METAL_ROW}];\n".encode("utf-8")),
            ("unreviewed declaration context", BLOB.replace(b"const ", b"#[cfg(any())]\nconst ", 1)),
            ("non-UTF-8", BLOB.replace(b"Legierung", b"\xff")),
        ):
            with self.subTest(case=case):
                self.pipeline.write_bytes(blob)
                with self.assertRaises(ValueError):
                    self.load(blob)


class MaterialCatalogSnapshotTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.paths = tuple(Path(temp.name) / f"phase #{i}.db" for i in range(3))
        for phase, path in enumerate(self.paths):
            with closing(sqlite3.connect(path)) as db:
                db.execute("PRAGMA user_version=19")
                db.execute(MATERIAL_DDL)
                stamp = ("old refresh", "2026-12-20T17:00:00.123456789+00:00",
                         "2026-12-20T17:00:02.123456789+00:00")[phase]
                db.executemany("INSERT INTO materials VALUES (?,?,?,?,?,?,?,?)", (
                    (47, "fixture-blech", "Blech — Größe", "kunststoff", "EUR/t",
                     "Probe, mit … // wörtlich", '{"review": 1}', stamp),
                    (9, "fixture-legierung", "Legierung", "edelmetall", "EUR/g", "",
                     '{ "origin": "fixture" }', stamp),
                ))
                db.execute("UPDATE sqlite_sequence SET seq=? WHERE name='materials'", (120 + phase * 2,))
                db.commit()

    def verify(self, paths=None, *, catalog=CATALOG):
        paths = self.paths if paths is None else paths
        return probe.verify_material_catalog(*paths, catalog=catalog)

    def mutate(self, indices, sql, args=()):
        paths = list(self.paths)
        for index in indices:
            path = paths[index].with_name(f"mutated #{index}.db")
            shutil.copyfile(paths[index], path)
            with closing(sqlite3.connect(path)) as db:
                self.assertEqual(db.execute(sql, args).rowcount, 1)
                db.commit()
            paths[index] = path
        return paths

    def test_matches_all_seed_fields_without_deducing_ids_or_extra_json(self):
        self.assertEqual(self.verify(), {
            "columns": ["slug", "name_de", "category", "unit", "description"],
            "rows_by_phase": {"source": 2, "first boot": 2, "second boot": 2},
            "all_rows_match_expected_catalog": True,
        })

    def test_stably_wrong_values_in_every_seed_owned_field_fail(self):
        for column, value in (("name_de", "Blech — Gro\u0308ße"), ("category", "kunststoff "),
                              ("unit", "EUR/kg"), ("description", "")):
            with self.subTest(column=column):
                paths = self.mutate(range(3), f"UPDATE materials SET {column}=? WHERE id=47", (value,))
                with self.assertRaisesRegex(ValueError, "source: material contents differ"):
                    self.verify(paths)

    def test_a_single_phase_drift_cannot_be_hidden_by_the_other_two(self):
        for index, phase in enumerate(PHASES):
            with self.subTest(phase=phase):
                paths = self.mutate((index,), "UPDATE materials SET description='drift' WHERE id=47")
                with self.assertRaisesRegex(ValueError, f"{phase}: material contents differ"):
                    self.verify(paths)

    def test_slug_membership_is_exact_even_at_equal_row_count(self):
        for sql in ("DELETE FROM materials WHERE id=47",
                    "INSERT INTO materials(slug,name_de,updated_at) VALUES ('old','Old','old')",
                    "UPDATE materials SET slug='old' WHERE id=47"):
            with self.subTest(sql=sql):
                paths = self.mutate(range(3), sql)
                with self.assertRaisesRegex(ValueError, "source: material catalog slug set differs"):
                    self.verify(paths)

    def test_duplicate_snapshot_slug_cannot_disappear_in_the_catalog_map(self):
        with closing(sqlite3.connect(self.paths[0])) as db:
            db.execute("ALTER TABLE materials RENAME TO originals")
            db.execute(MATERIAL_DDL.replace(" UNIQUE", ""))
            db.execute("INSERT INTO materials SELECT * FROM originals")
            db.execute("INSERT INTO materials SELECT 59, slug, name_de, category, unit, description, "
                       "extra_json, updated_at FROM originals WHERE id=47")
            db.execute("DROP TABLE originals")
            db.commit()
        with self.assertRaisesRegex(ValueError, "source: .*material"):
            self.verify()

    def test_equal_bytes_in_blob_storage_are_not_catalog_text(self):
        for field in ("slug", "name_de"):
            with self.subTest(field=field):
                paths = self.mutate(range(3), f"UPDATE materials SET {field}=CAST({field} AS BLOB) WHERE id=47")
                with closing(sqlite3.connect(paths[0])) as db:
                    self.assertEqual(db.execute(f"SELECT typeof({field}) FROM materials WHERE id=47").fetchone(),
                                     ("blob",))
                with self.assertRaisesRegex(ValueError, "source: .*material"):
                    self.verify(paths)

    def test_invalid_expected_catalog_cannot_be_reported_as_verified(self):
        for catalog in ({}, {"fixture-blech": {"unit": "EUR/t"}},
                        {**CATALOG, "fixture-blech": {**CATALOG["fixture-blech"], "unit": b"EUR/t"}}):
            with self.subTest(catalog=catalog), self.assertRaisesRegex(ValueError, "expected material catalog"):
                self.verify(catalog=catalog)

    def test_detects_committed_wal_only_drift_at_archived_first_boot(self):
        first = self.paths[1]
        with closing(sqlite3.connect(first)) as db:
            self.assertEqual(db.execute("PRAGMA journal_mode=WAL").fetchone(), ("wal",))
            db.execute("PRAGMA wal_autocheckpoint=0")
            before = first.read_bytes()
            db.execute("UPDATE materials SET unit='EUR/g' WHERE id=47")
            db.commit()
            self.assertEqual(first.read_bytes(), before)
            self.assertGreater(first.with_name(first.name + "-wal").stat().st_size, 0)
            with self.assertRaisesRegex(ValueError, "first boot: material contents differ"):
                self.verify()


if __name__ == "__main__":
    unittest.main()
