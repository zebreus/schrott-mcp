"""Synthetic provenance-helper and pending-template parent-join tests."""

import hashlib
import importlib.util
import json
import sqlite3
import sys
import unittest
from pathlib import Path

RELEASE_DIR = Path(__file__).resolve().parents[1]
SCRIPTS_DIR = RELEASE_DIR.parent


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


provenance = load_module("scheduler_provenance_under_test",
                         RELEASE_DIR / "scheduler_provenance.py")
pending = load_module("pending_corrections_template_under_test",
                      SCRIPTS_DIR / "verify-pending-corrections.py")

SINCE = "2026-01-01T00:00:00.000000000+00:00"
FIRST = "1" * 32
FINAL = "2" * 32


class SchedulerProvenanceHelperTests(unittest.TestCase):
    def test_exact_nanosecond_parsing_and_canonical_invocation(self):
        earlier = provenance.parse_utc_instant_ns(
            "2026-01-01T00:00:00.000000001+00:00", "t")
        later = provenance.parse_utc_instant_ns(
            "2026-01-01T00:00:00.000000002Z", "t")
        self.assertEqual(later - earlier, 1)
        for bad in ("2026-01-01T00:00:00.0000000001+00:00", "2026-02-29T00:00:00Z",
                    "2026-01-01T00:00:00+01:00", "2026-01-01 00:00:00Z",
                    "２０２６-01-01T00:00:00Z", "2026-٠١-01T00:00:00Z",
                    "2026-01-０１T00:00:00Z", "2026-01-01T００:00:00Z",
                    "2026-01-01T00:٠٠:00Z", "2026-01-01T00:00:００Z",
                    "2026-01-01T00:00:00.１Z", None, 0):
            with self.subTest(bad=bad):
                with self.assertRaises(provenance.ProvenanceError):
                    provenance.parse_utc_instant_ns(bad, "t")
        for bad in ("0" * 32, "A" * 32, "1" * 31, "1" * 33, None):
            with self.subTest(bad=bad):
                with self.assertRaises(provenance.ProvenanceError):
                    provenance.require_canonical_invocation(bad)

    def test_unicode_digits_are_not_rfc3339_timestamps(self):
        for malformed in (
                "２０２６-01-01T00:00:00Z",
                "2026-０１-01T00:00:00Z",
                "2026-01-01T00:００:00Z",
                "2026-01-01T00:00:00.１Z"):
            with self.subTest(malformed=malformed):
                with self.assertRaises(provenance.ProvenanceError):
                    provenance.parse_utc_instant_ns(malformed, "t")
        row = {"id": 10, "started_at": "2026-01-01T00:00:01.１Z",
               "finished_at": "2026-01-01T00:00:02Z", "status": "ok",
               "trigger_kind": "scheduler", "scheduler_invocation": FIRST}
        with self.assertRaises(provenance.ProvenanceError):
            provenance.validate_run_row(
                row, baseline_id=0,
                candidate_started_ns=provenance.parse_utc_instant_ns(SINCE, "start"),
                checked_ns=provenance.parse_utc_instant_ns("2026-01-01T00:00:03Z", "end"),
                allowed_invocations=(FIRST,))

    def test_old_schema_without_provenance_columns_is_hard_error(self):
        conn = sqlite3.connect(":memory:")
        self.addCleanup(conn.close)
        conn.execute("CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT)")
        with self.assertRaisesRegex(provenance.ProvenanceError, "schema is unavailable"):
            provenance.require_run_schema(conn)


class PendingTemplateParentJoinTests(unittest.TestCase):
    def setUp(self):
        self.public = sqlite3.connect(":memory:")
        self.public.row_factory = sqlite3.Row
        self.internal = sqlite3.connect(":memory:")
        self.internal.row_factory = sqlite3.Row
        self.addCleanup(self.public.close)
        self.addCleanup(self.internal.close)
        self.public.executescript("""
            CREATE TABLE traders (id INTEGER, slug TEXT, phone TEXT, website TEXT,
                street TEXT, postcode TEXT, city TEXT, extra_json TEXT,
                notes TEXT, dropoff_json TEXT, pickup_json TEXT);
            CREATE TABLE materials (id INTEGER, unit TEXT);
            CREATE TABLE prices (id INTEGER, material_id INTEGER, trader_id INTEGER,
                variant TEXT, source_url TEXT, extra_json TEXT, price_kind TEXT,
                confidence REAL, price REAL, unit TEXT, currency TEXT,
                published INTEGER, source_type TEXT, observed_at TEXT,
                published_at TEXT);
            CREATE TABLE current_prices (id INTEGER, trader_id INTEGER,
                material_id INTEGER, variant TEXT, price_id INTEGER);
        """)
        seed_extra = json.dumps({"seed_hash": "0" * 16})
        for trader_id, slug in enumerate(
                list(pending.CLEARS) + [pending.GOTHA, pending.PORTAL], 1):
            is_gotha = slug == pending.GOTHA
            self.public.execute(
                "INSERT INTO traders VALUES (?,?,?,?,?,?,?,?,?,?,?)",
                (trader_id, slug, "", "",
                 "An der Ostbahn 4" if is_gotha else "",
                 "99867" if is_gotha else "", "Gotha" if is_gotha else "",
                 seed_extra, "", "{}", "{}"))
        self.internal.executescript("""
            CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT,
                finished_at TEXT, status TEXT, trigger_kind TEXT,
                scheduler_invocation TEXT);
            CREATE TABLE ingestion_steps (id INTEGER PRIMARY KEY, run_id INTEGER,
                scraper TEXT, status TEXT, items_upserted INTEGER, message TEXT,
                started_at TEXT, finished_at TEXT);
            CREATE TABLE raw_fetches (id INTEGER PRIMARY KEY, run_id INTEGER,
                scraper TEXT, status_code INTEGER, byte_len INTEGER, url TEXT);
        """)
        expectations = {
            slug: {"seed_hash": "0" * 16,
                   "notes_sha256": hashlib.sha256(b"").hexdigest()}
            for slug in list(pending.CLEARS) + [pending.GOTHA, pending.PORTAL]}
        self.expectations = expectations
        self.add_run(10, FIRST, "scheduler")
        self.add_run(11, FINAL, "scheduler")
        self.add_run(12, None, "forced")

    def add_run(self, run_id, invocation, trigger):
        self.internal.execute(
            "INSERT INTO ingestion_runs VALUES (?,?,?,?,?,?)",
            (run_id, "2026-01-01T00:00:01.000000000+00:00",
             "2026-01-01T00:00:03.000000000+00:00", "ok", trigger, invocation))

    def add_step(self, step_id, run_id, slug, count):
        url = pending.MSG_URL if slug == pending.MSG else pending.GOTHA_URL
        step_time = "2026-01-01T00:00:02.000000000+00:00"
        self.internal.execute(
            "INSERT INTO ingestion_steps VALUES (?,?,?,?,?,?,?,?)",
            (step_id, run_id, slug, "ok", count, "", step_time, step_time))
        self.internal.execute(
            "INSERT INTO raw_fetches VALUES (?,?,?,?,?,?)",
            (step_id, run_id, slug, 200, 10, url))

    def verify(self):
        return pending.verify(self.public, self.internal, SINCE,
                              [FIRST, FINAL], 5, self.expectations)

    def test_latest_forced_step_parent_rejected_without_fallback(self):
        self.add_step(1, 10, pending.GOTHA, 19)       # older scheduler step
        self.add_step(2, 12, pending.GOTHA, 19)       # newer forced step wins as latest
        self.add_step(3, 11, pending.MSG, 124)        # scheduler final activation
        failures = self.verify()["failures"]
        self.assertIn(f"{pending.GOTHA}: latest step parent is not an eligible "
                      "scheduler run", failures)
        self.assertNotIn(f"{pending.MSG}: latest step parent is not an eligible "
                         "scheduler run", failures)

    def test_old_schema_parent_provenance_unavailable(self):
        old_internal = sqlite3.connect(":memory:")
        old_internal.row_factory = sqlite3.Row
        self.addCleanup(old_internal.close)
        old_internal.executescript("""
            CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT,
                finished_at TEXT, status TEXT);
            CREATE TABLE ingestion_steps (id INTEGER PRIMARY KEY, run_id INTEGER,
                scraper TEXT, status TEXT, items_upserted INTEGER, message TEXT,
                started_at TEXT, finished_at TEXT);
            CREATE TABLE raw_fetches (id INTEGER PRIMARY KEY, run_id INTEGER,
                scraper TEXT, status_code INTEGER, byte_len INTEGER, url TEXT);
        """)
        old_internal.execute(
            "INSERT INTO ingestion_runs VALUES (10, ?, ?, 'ok')",
            ("2026-01-01T00:00:01.000000000+00:00", "2026-01-01T00:00:03.000000000+00:00"))
        # Reuse the fixture steps/fetches shape against the old-schema DB.
        self.add_step(1, 10, pending.GOTHA, 19)
        self.add_step(2, 10, pending.MSG, 124)
        for table in ("ingestion_steps", "raw_fetches"):
            rows = self.internal.execute(f"SELECT * FROM {table}").fetchall()
            placeholders = ",".join("?" for _ in rows[0].keys())
            old_internal.executemany(f"INSERT INTO {table} VALUES ({placeholders})",
                                     [tuple(row) for row in rows])
        result = pending.verify(self.public, old_internal, SINCE, [FIRST, FINAL], 5,
                                self.expectations)
        self.assertIn(f"{pending.GOTHA}: scheduler parent provenance unavailable "
                      "(schema)", result["failures"])

    def test_scheduler_parents_pass_and_malformed_latest_blocks(self):
        self.add_step(1, 10, pending.GOTHA, 19)
        self.add_step(2, 11, pending.MSG, 124)
        failures = self.verify()["failures"]
        self.assertFalse(any("latest step parent" in item or
                             "malformed start time" in item for item in failures),
                         failures)
        self.internal.execute(
            "INSERT INTO ingestion_steps VALUES (?,?,?,?,?,?,?,?)",
            (3, 10, pending.GOTHA, "ok", 19, "", "bogus", SINCE))
        failures = self.verify()["failures"]
        self.assertIn(f"{pending.GOTHA}: latest post-rollout step has malformed "
                      "start time", failures)


if __name__ == "__main__":
    unittest.main()
