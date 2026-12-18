"""Offline SQLite contract tests; these fixtures are not rollout evidence."""
import hashlib
import importlib.util
import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
SCRIPT = Path(__file__).with_name("verify-pending-corrections.py")
SPEC = importlib.util.spec_from_file_location("pending_verifier", SCRIPT)
VERIFIER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(VERIFIER)
SINCE = "2026-10-11T00:00:00Z"


class PendingCorrectionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir="/tmp/opencode")
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        self.public = sqlite3.connect(self.directory / "public.db")
        self.internal = sqlite3.connect(self.directory / "internal.db")
        self.addCleanup(self.public.close)
        self.addCleanup(self.internal.close)
        self.public.executescript("""
            CREATE TABLE traders (id INTEGER PRIMARY KEY, slug TEXT, phone TEXT DEFAULT '',
                website TEXT DEFAULT '', updated_at TEXT, dropoff_json TEXT DEFAULT '{}',
                pickup_json TEXT DEFAULT '{}', street TEXT, postcode TEXT, city TEXT,
                notes TEXT DEFAULT '', extra_json TEXT DEFAULT '{}');
            CREATE TABLE materials (id INTEGER PRIMARY KEY, slug TEXT, unit TEXT);
            PRAGMA foreign_keys=ON;
            CREATE TABLE prices (id INTEGER PRIMARY KEY, trader_id INTEGER NOT NULL REFERENCES traders(id),
                material_id INTEGER NOT NULL REFERENCES materials(id), variant TEXT NOT NULL,
                extra_json TEXT, price_kind TEXT, confidence REAL, price REAL, unit TEXT,
                currency TEXT, published INTEGER, source_type TEXT, observed_at TEXT,
                published_at TEXT, source_url TEXT);
            CREATE TABLE current_prices (trader_id INTEGER NOT NULL, material_id INTEGER NOT NULL,
                variant TEXT NOT NULL, price_id INTEGER NOT NULL REFERENCES prices(id),
                PRIMARY KEY (trader_id, material_id, variant));
            INSERT INTO materials VALUES (1, 'fixture', 'EUR/kg'), (2, 'other', 'EUR/kg');
        """)
        self.internal.executescript("""
            CREATE TABLE ingestion_steps (id INTEGER PRIMARY KEY, run_id INTEGER,
                scraper TEXT, status TEXT, items_upserted INTEGER, message TEXT,
                started_at TEXT, finished_at TEXT);
            CREATE TABLE raw_fetches (run_id INTEGER, scraper TEXT, url TEXT,
                status_code INTEGER, byte_len INTEGER);
        """)
        release_expectations = VERIFIER.load_seed_expectations()
        self.seed_expectations = {}
        for slug in (*VERIFIER.CLEARS, VERIFIER.PORTAL, VERIFIER.GOTHA, VERIFIER.MSG):
            expected = release_expectations.get(slug)
            extra = {} if expected is None else {"seed_hash": expected["seed_hash"]}
            notes = "" if expected is None else "release seed notes"
            if expected is not None:
                self.seed_expectations[slug] = {
                    "seed_hash": expected["seed_hash"],
                    "notes_sha256": hashlib.sha256(notes.encode()).hexdigest(),
                }
            self.public.execute(
                "INSERT INTO traders(slug,updated_at,notes,extra_json) VALUES (?,?,?,?)",
                (slug, SINCE, notes, json.dumps(extra)),
            )
        self.public.execute(
            "UPDATE traders SET street='An der Ostbahn 4',postcode='99867',city='Gotha' WHERE slug=?",
            (VERIFIER.GOTHA,),
        )
        trader_id = self.public.execute("SELECT id FROM traders WHERE slug=?", (VERIFIER.MSG,)).fetchone()[0]
        for ident in range(1, 125):
            extra = {"snapshot_owner": "msg-visible-tiers-v1", "source_title": f"Grade {ident}",
                     "quantity_min_text": "100", "quantity_min": 100, "quantity_unit": "kg",
                     "source_price_unit": "EUR/kg"}
            variant = f"Grade {ident} / ab 100 kg"
            self.public.execute("INSERT INTO prices VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", (
                ident, trader_id, 1, variant, json.dumps(extra), "exact", 1.0,
                1.2, "EUR/kg", "EUR", 1, "haendler_angabe", SINCE, None, VERIFIER.MSG_URL))
            self.public.execute("INSERT INTO current_prices VALUES (?,1,?,?)", (trader_id, variant, ident))
        for ident, (slug, count) in enumerate(((VERIFIER.GOTHA, 19), (VERIFIER.MSG, 124)), 1):
            self.internal.execute("INSERT INTO ingestion_steps VALUES (?,?,?,?,?,?,?,?)",
                                  (ident, ident, slug, "ok", count, "ok", SINCE, SINCE))
            self.internal.execute("INSERT INTO raw_fetches VALUES (?,?,?,?,?)",
                                  (ident, slug, VERIFIER.MSG_URL if slug == VERIFIER.MSG else VERIFIER.GOTHA_URL, 200, 100))
        self.public.commit()
        self.internal.commit()

    def verify(self):
        public = VERIFIER.connect(self.directory / "public.db")
        internal = VERIFIER.connect(self.directory / "internal.db")
        try:
            result = VERIFIER.verify(public, internal, SINCE, self.seed_expectations)
        finally:
            public.close()
            internal.close()
        return (0 if result["ok"] else 1), result

    def test_generated_gate_rejects_modified_expectations_even_with_matching_database(self):
        scripts = self.directory / "scripts"
        (scripts / "release").mkdir(parents=True)
        pin = scripts / "release" / "pin_pending_corrections.py"
        shutil.copyfile(SCRIPT, scripts / SCRIPT.name)
        shutil.copyfile(SCRIPT.parent / "release" / pin.name, pin)
        release, tree = "a" * 40, "b" * 40
        short = release[:8]
        probe = self.directory / "manifest.json"
        probe.write_text(json.dumps({"repository_head": release, "repository_tree": tree,
                                     "private_only": True}), encoding="utf-8")
        subprocess.run([sys.executable, "-B", str(pin), "--release", release, "--tree", tree,
                        "--rehearsal", str(self.directory / "public.db"), "--manifest", str(probe),
                        "--short", short], check=True, capture_output=True)
        gate = scripts / f"verify-pending-corrections-{short}.py"
        cmd = [sys.executable, "-B", str(gate), "--since", SINCE, "--data-dir", str(self.directory)]
        result = subprocess.run(cmd, capture_output=True, text=True, check=True)
        self.assertTrue(json.loads(result.stdout)["ok"])
        path = scripts / f"pending-corrections-{short}-seed-expectations.json"
        expected = json.loads(path.read_bytes())
        replacement = "deadbeefdeadbeef"
        self.assertNotEqual(expected["traders"][VERIFIER.GOTHA]["seed_hash"], replacement)
        expected["traders"][VERIFIER.GOTHA]["seed_hash"] = replacement
        self.public.execute("UPDATE traders SET extra_json=? WHERE slug=?",
                            (json.dumps({"seed_hash": replacement}), VERIFIER.GOTHA))
        self.public.commit()
        for raw in (json.dumps(expected, indent=2).encode() + b"\n", b"{}", b"not JSON"):
            with self.subTest(raw=raw[:12]):
                path.write_bytes(raw)
                result = subprocess.run(cmd, capture_output=True, text=True)
                self.assertNotEqual(result.returncode, 0, result.stdout)
                self.assertIn("seed expectation manifest digest mismatch", result.stderr)

    def test_green_fixture_preserves_database_bytes_and_readonly_enforced(self):
        paths = [self.directory / name for name in ("public.db", "internal.db")]
        before = [path.read_bytes() for path in paths]
        self.assertEqual(self.verify()[0], 0)
        for path in paths:
            db = VERIFIER.connect(path)
            try:
                with self.assertRaises(sqlite3.OperationalError):
                    db.execute("CREATE TABLE forbidden (id INTEGER)")
            finally:
                db.close()
        self.assertEqual(before, [path.read_bytes() for path in paths])

    def test_msg_requires_matching_current_keys_even_with_124_joined_rows(self):
        self.public.row_factory = self.internal.row_factory = sqlite3.Row
        for change in (
            "UPDATE current_prices SET material_id=2 WHERE price_id=1",
            "UPDATE current_prices SET variant='different' WHERE price_id=1",
            "UPDATE current_prices SET price_id=2 WHERE price_id=1",
            "UPDATE prices SET trader_id=1 WHERE id=1",
        ):
            with self.subTest(change=change):
                self.public.execute(change)
                self.assertEqual(self.public.execute('PRAGMA foreign_key_check').fetchall(), [])
                self.assertEqual(self.public.execute('SELECT COUNT(*) FROM current_prices').fetchone()[0], 124)
                result = VERIFIER.verify(self.public, self.internal, SINCE, self.seed_expectations)
                self.public.rollback()
                self.assertFalse(result['ok'])
                self.assertIn('MSG: Current/price identity mismatch', result['failures'])
                self.assertEqual(result['msg_managed_count'], 123)

    def test_legacy_contacts_portal_and_hybrid_address_fail(self):
        self.public.execute("UPDATE traders SET phone='legacy',website='legacy',pickup_json='[]',street='Hauptstraße 46',postcode='99947'")
        self.public.commit()
        code, result = self.verify()
        self.assertEqual(code, 1)
        self.assertTrue(any("clear values" in failure for failure in result["failures"]))
        self.assertIn("Gutzmann: branch address incorrect", result["failures"])
        self.assertIn("Schrott24: pickup_json is not an explicit empty object", result["failures"])

    def test_stale_seed_quotes_and_step_fail(self):
        for slug in (*VERIFIER.CLEARS, VERIFIER.GOTHA):
            self.public.execute("UPDATE traders SET updated_at='2020-01-01' WHERE slug=?", (slug,))
        self.public.execute("UPDATE prices SET observed_at='2020-01-01'")
        self.internal.execute("UPDATE ingestion_steps SET started_at='2020-01-01'")
        self.public.commit()
        self.internal.commit()
        code, result = self.verify()
        self.assertEqual(code, 1)
        self.assertFalse(any("reviewed release seed" in failure for failure in result["failures"]))
        self.assertNotIn("Gutzmann: branch address incorrect", result["failures"])

    def test_release_seed_fingerprint_and_notes_are_required(self):
        self.public.execute(
            "UPDATE traders SET extra_json=? WHERE slug=?",
            (json.dumps({"seed_hash": "0000000000000000"}), "hh-iserbrook-22589-hamburger-schrotthandel-pruffall-hamburg"),
        )
        self.public.execute("UPDATE traders SET notes='tampered' WHERE slug=?", (VERIFIER.GOTHA,))
        self.public.commit()
        code, result = self.verify()
        self.assertEqual(code, 1)
        self.assertIn(
            "hh-iserbrook-22589-hamburger-schrotthandel-pruffall-hamburg: reviewed release seed hash mismatch",
            result["failures"],
        )
        self.assertIn("Gutzmann: reviewed release seed notes mismatch", result["failures"])

    def test_fetch_error_wrong_provenance_and_latest_failed_step_fail(self):
        for update in ("UPDATE raw_fetches SET status_code=500", "UPDATE raw_fetches SET status_code=200,url='wrong'", "UPDATE ingestion_steps SET status='error'"):
            with self.subTest(update=update):
                self.internal.execute("UPDATE raw_fetches SET status_code=200,url=? WHERE scraper=?", (VERIFIER.MSG_URL, VERIFIER.MSG))
                self.internal.execute("UPDATE raw_fetches SET status_code=200,url=? WHERE scraper=?", (VERIFIER.GOTHA_URL, VERIFIER.GOTHA))
                self.internal.execute("UPDATE ingestion_steps SET status='ok'")
                self.internal.execute(update)
                self.internal.commit()
                self.assertEqual(self.verify()[0], 1)

    def test_canary_wrong_count_and_unfinished_step_fail(self):
        for assignment in ("message='CANARY'", "items_upserted=123", "finished_at=NULL"):
            with self.subTest(assignment=assignment):
                self.internal.execute("UPDATE ingestion_steps SET message='ok',items_upserted=124,finished_at=? WHERE scraper=?", (SINCE, VERIFIER.MSG))
                self.internal.execute(f"UPDATE ingestion_steps SET {assignment} WHERE scraper=?", (VERIFIER.MSG,))
                self.internal.commit()
                self.assertEqual(self.verify()[0], 1)

    def test_inferred_date_requires_central_marker(self):
        extra = json.loads(self.public.execute("SELECT extra_json FROM prices WHERE id=1").fetchone()[0])
        extra["published_at_basis"] = "observed_price_change"
        self.public.execute("UPDATE prices SET published_at=?,extra_json=? WHERE id=1", (SINCE, json.dumps(extra)))
        self.public.commit()
        self.assertEqual(self.verify()[0], 0)
        extra["published_at_basis"] = "page_stated"
        self.public.execute("UPDATE prices SET extra_json=? WHERE id=1", (json.dumps(extra),))
        self.public.commit()
        self.assertEqual(self.verify()[0], 1)

    def test_metadata_legacy_invalid_quantity_and_publication_fail(self):
        for extra in ("{}", "[]", "not json", json.dumps({"snapshot_owner": "msg-visible-tiers-v1", "source_title": "Grade 1", "quantity_min_text": "100", "quantity_min": 99, "quantity_unit": "kg", "source_price_unit": "EUR/kg"})):
            with self.subTest(extra=extra):
                self.public.execute("UPDATE prices SET extra_json=? WHERE id=1", (extra,))
                self.public.commit()
                self.assertEqual(self.verify()[0], 1)

    def test_124_current_rows_cannot_hide_a_duplicate_price_pointer(self):
        self.public.execute("UPDATE current_prices SET price_id=1 WHERE price_id=2")
        self.public.commit()
        self.assertEqual(self.public.execute("PRAGMA foreign_key_check").fetchall(), [])
        code, result = self.verify()
        self.assertEqual(code, 1)
        self.assertIn("MSG: duplicate Current price ID", result["failures"])
        self.assertEqual(result["msg_managed_count"], 123)

    def test_semantics_and_missing_current_fail(self):
        self.public.execute("UPDATE prices SET price_kind='approx',confidence=0.8,price=-1,unit='EUR/t',published_at=? WHERE id=1", (SINCE,))
        self.public.execute("DELETE FROM current_prices WHERE price_id=2")
        self.public.commit()
        code, result = self.verify()
        self.assertEqual(code, 1)
        self.assertIn("MSG: unsupported publication date", result["failures"])
        self.assertIn("MSG: 123 managed quotes instead of reviewed 124", result["failures"])


if __name__ == "__main__":
    unittest.main()
