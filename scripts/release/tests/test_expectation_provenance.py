"""Synthetic CLI checks; generated expectations are not release approval."""

import hashlib
import json
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from contextlib import closing
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
WAVE = ROOT / "scripts/release/make_wave_e_expectations.py"
DELTA = ROOT / "scripts/make_release_delta_expectations.py"
COMMIT, TREE = "a" * 40, "b" * 40
CAPTURED = "2026-12-17T23:59:58.123456+00:00"
FIELDS = [
    "name", "city", "street", "postcode", "phone", "email", "opening_hours",
    "description", "status", "trader_type", "website", "website_status",
]


class ExpectationProvenanceTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="expectation-cli-", dir="/tmp/opencode")
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.db = self.directory / "rehearsal.db"
        with closing(sqlite3.connect(self.db)) as conn, conn:
            conn.execute("CREATE TABLE traders (slug TEXT PRIMARY KEY," +
                         ",".join(field + " TEXT" for field in FIELDS) +
                         ",notes TEXT,extra_json TEXT,lat REAL,lon REAL,"
                         "dropoff_json TEXT,pickup_json TEXT,certifications TEXT)")
            conn.execute("INSERT INTO traders VALUES (" + ",".join("?" for _ in range(20)) + ")", [
                "ni-test-example", *["rehearsal-" + field for field in FIELDS],
                "complete rehearsal Timeline", '{"seed_hash":"0123456789abcdef"}',
                None, None, "{}", "{}", "[]",
            ])
        self.probe = self.directory / "manifest.json"
        self.manifest = {
            "repository_head": COMMIT, "repository_tree": TREE, "private_only": True,
            "captured_utc": CAPTURED,
            "effective_delta": {"changed_rows": [{"slug": "ni-test-example"}]},
        }
        self.save_probe()
        self.base = self.directory / "base.json"
        wave_fields = [field for field in FIELDS if field != "city"]
        self.base_data = {
            "fields": wave_fields, "historical_selection_sha256": "c" * 64,
            "scope": "preserved historical scope, not a source audit",
            "traders": [{"slug": "ni-test-example",
                         "values": {field: "preserved-" + field for field in wave_fields},
                         "notes_sha256": "d" * 64, "seed_hash": "e" * 16}],
        }
        self.base.write_text(json.dumps(self.base_data), encoding="utf-8")
        self.out = self.directory / "expectations.json"

    def save_probe(self):
        self.probe.write_text(json.dumps(self.manifest), encoding="utf-8")

    def run_cli(self, script):
        command = [sys.executable, "-B", str(script), "--rehearsal", str(self.db),
                   "--probe-manifest", str(self.probe), "--release", COMMIT,
                   "--tree", TREE, "--out", str(self.out)]
        if script == WAVE:
            command.extend(["--base", str(self.base)])
        return subprocess.run(command, capture_output=True, text=True, cwd=self.directory)

    def test_wave_names_the_bound_capture_and_distinguishes_preserved_scalars(self):
        before = self.db.read_bytes()
        result = self.run_cli(WAVE)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        manifest = json.loads(self.out.read_bytes())
        self.assertIn(CAPTURED, manifest["expectation_basis"])
        self.assertNotIn("2026-10-27", manifest["expectation_basis"])
        self.assertIn("11 explicit scalars", manifest["expectation_basis"])
        self.assertIn("preserved", manifest["expectation_basis"])
        self.assertEqual(manifest["traders"][0]["values"], self.base_data["traders"][0]["values"])
        self.assertEqual(manifest["traders"][0]["notes_sha256"],
                         hashlib.sha256(b"complete rehearsal Timeline").hexdigest())
        self.assertEqual(manifest["traders"][0]["seed_hash"], "0123456789abcdef")
        self.assertEqual(manifest["rehearsal_manifest_sha256"],
                         hashlib.sha256(self.probe.read_bytes()).hexdigest())
        self.assertEqual(self.db.read_bytes(), before)

    def test_wave_rejects_a_probe_from_another_candidate_before_replacing_output(self):
        for field, value in (("repository_head", "f" * 40), ("repository_tree", "f" * 40),
                             ("private_only", False)):
            with self.subTest(field=field):
                original = self.manifest[field]
                self.manifest[field] = value
                self.save_probe()
                self.out.write_bytes(b"previous reviewed output\n")
                result = self.run_cli(WAVE)
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("private rehearsal binding mismatch", result.stderr)
                self.assertEqual(self.out.read_bytes(), b"previous reviewed output\n")
                self.manifest[field] = original

    def test_delta_describes_all_twelve_documented_scalars(self):
        before = self.db.read_bytes()
        result = self.run_cli(DELTA)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        manifest = json.loads(self.out.read_bytes())
        self.assertEqual(manifest["fields"], FIELDS)
        self.assertIn("12 explicit scalars", manifest["expectation_basis"])
        self.assertNotIn("11 explicit scalars", manifest["expectation_basis"])
        self.assertEqual(manifest["traders"][0]["values"],
                         {field: "rehearsal-" + field for field in FIELDS})
        self.assertEqual(self.db.read_bytes(), before)

    def test_wave_rejects_invalid_capture_before_replacing_output(self):
        for value in (None, "2026-10-27", "not a timestamp", "2026-12-17T23:59:58+01:00"):
            with self.subTest(value=value):
                self.manifest["captured_utc"] = value
                self.save_probe()
                self.out.write_bytes(b"previous reviewed output\n")
                result = self.run_cli(WAVE)
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertEqual(self.out.read_bytes(), b"previous reviewed output\n")


if __name__ == "__main__":
    unittest.main()
