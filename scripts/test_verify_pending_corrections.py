"""Offline SQLite contract tests; these fixtures are not rollout evidence."""
import contextlib
import hashlib
import importlib.util
import io
import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.dont_write_bytecode = True
SCRIPT = Path(__file__).with_name("verify-pending-corrections.py")
SPEC = importlib.util.spec_from_file_location("pending_verifier", SCRIPT)
VERIFIER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(VERIFIER)
SINCE = "2026-10-11T00:00:00Z"
INVOCATION = "1" * 32
BASELINE = 0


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
            CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT,
                finished_at TEXT, status TEXT, trigger_kind TEXT, scheduler_invocation TEXT);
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
            self.internal.execute("INSERT INTO ingestion_runs VALUES (?,?,?,?,?,?)",
                                  (ident, SINCE, SINCE, "ok", "scheduler", INVOCATION))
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
            result = VERIFIER.verify(public, internal, SINCE, [INVOCATION], BASELINE,
                                     self.seed_expectations)
        finally:
            public.close()
            internal.close()
        return (0 if result["diagnostic_ok"] else 1), result

    def assert_input_failure(self, process, private=(), max_bytes=1024):
        self.assertEqual(process.returncode, 1, process.stderr or process.stdout)
        self.assertEqual(process.stderr, "")
        self.assertLessEqual(len(process.stdout.encode("utf-8")), max_bytes)
        result = json.loads(process.stdout)
        self.assertIs(result["ok"], False)
        self.assertIs(result["scheduler_verified"], False)
        self.assertIs(result["diagnostic_ok"], False)
        self.assertEqual(result["mode"], "diagnostic_only")
        self.assertTrue(result["failures"])
        for value in private:
            self.assertNotIn(value, process.stdout)

    def test_diagnostic_missing_database_is_sanitized_json(self):
        for missing in ("public.db", "internal.db"):
            with self.subTest(missing=missing):
                incomplete = self.directory / f"secret-missing-{missing}"
                incomplete.mkdir()
                other = "internal.db" if missing == "public.db" else "public.db"
                shutil.copyfile(self.directory / other, incomplete / other)
                cmd = [sys.executable, "-B", str(SCRIPT), "--since", SINCE,
                       "--baseline-run-id", str(BASELINE), "--scheduler-invocation", INVOCATION,
                       "--data-dir", str(incomplete), "--diagnostic-only"]
                result = subprocess.run(cmd, capture_output=True, text=True)
                self.assert_input_failure(result, private=(str(incomplete),))
                self.assertFalse((incomplete / missing).exists())

    def test_diagnostic_incomplete_database_schema_is_sanitized_json(self):
        incomplete = self.directory / "secret-invalid-schema"
        incomplete.mkdir()
        with contextlib.closing(sqlite3.connect(incomplete / "public.db")) as db:
            db.execute("CREATE TABLE traders (slug TEXT)")
            db.execute("INSERT INTO traders VALUES (?)", (next(iter(VERIFIER.CLEARS)),))
            db.commit()
        shutil.copyfile(self.directory / "internal.db", incomplete / "internal.db")
        cmd = [sys.executable, "-B", str(SCRIPT), "--since", SINCE,
               "--baseline-run-id", str(BASELINE), "--scheduler-invocation", INVOCATION,
               "--data-dir", str(incomplete), "--diagnostic-only"]
        self.assert_input_failure(subprocess.run(cmd, capture_output=True, text=True),
                                  private=(str(incomplete),))

    def test_malformed_database_values_are_negative_not_tracebacks(self):
        nested_json = "[" * 1100 + "0" + "]" * 1100
        huge_quantity = json.dumps({"snapshot_owner": "msg-visible-tiers-v1",
                                    "source_title": "Grade 1", "quantity_min_text": "100",
                                    "quantity_min": 10 ** 400, "quantity_unit": "kg",
                                    "source_price_unit": "EUR/kg"})
        cases = ((self.public, "prices", "price", "id=1", "private-invalid-price"),
                 (self.public, "prices", "extra_json", "id=1", huge_quantity),
                 (self.public, "prices", "extra_json", "id=1", nested_json),
                 (self.public, "traders", "extra_json", "id=1", nested_json),
                 (self.public, "traders", "dropoff_json", "slug=?", nested_json),
                 (self.internal, "ingestion_steps", "message", "id=2", b"private-invalid-message"),
                 (self.internal, "raw_fetches", "byte_len", "run_id=2", "private-invalid-length"))
        cmd = [sys.executable, "-B", str(SCRIPT), "--since", SINCE,
               "--baseline-run-id", str(BASELINE), "--scheduler-invocation", INVOCATION,
               "--data-dir", str(self.directory), "--diagnostic-only"]
        for conn, table, column, predicate, value in cases:
            with self.subTest(table=table, column=column, value=str(value)[:24]):
                where = (VERIFIER.PORTAL,) if predicate == "slug=?" else ()
                original = conn.execute(f"SELECT {column} FROM {table} WHERE {predicate}",
                                        where).fetchone()[0]
                conn.execute(f"UPDATE {table} SET {column}=? WHERE {predicate}", (value, *where))
                conn.commit()
                try:
                    result = subprocess.run(cmd, capture_output=True, text=True)
                    self.assert_input_failure(result, private=("private-invalid-price",
                                                               "private-invalid-length",
                                                               "private-invalid-message"),
                                              max_bytes=8192)
                finally:
                    conn.execute(f"UPDATE {table} SET {column}=? WHERE {predicate}",
                                 (original, *where))
                    conn.commit()

    def test_non_integer_parent_ids_are_sanitized_cli_input_failures(self):
        cmd = [sys.executable, "-B", str(SCRIPT), "--since", SINCE,
               "--baseline-run-id", str(BASELINE), "--scheduler-invocation", INVOCATION,
               "--data-dir", str(self.directory), "--diagnostic-only"]
        for storage, expected_type in (("TEXT", "text"), ("REAL", "real"), ("BLOB", "blob")):
            with self.subTest(storage=storage):
                self.internal.executescript(f"""
                    ALTER TABLE ingestion_runs RENAME TO old_runs;
                    CREATE TABLE ingestion_runs (id {storage} PRIMARY KEY, started_at TEXT,
                        finished_at TEXT, status TEXT, trigger_kind TEXT, scheduler_invocation TEXT);
                    INSERT INTO ingestion_runs SELECT CAST(id AS {storage}), started_at, finished_at,
                        status, trigger_kind, scheduler_invocation FROM old_runs;
                    DROP TABLE old_runs;
                    ALTER TABLE ingestion_steps RENAME TO old_steps;
                    CREATE TABLE ingestion_steps (id INTEGER PRIMARY KEY, run_id {storage},
                        scraper TEXT, status TEXT, items_upserted INTEGER, message TEXT,
                        started_at TEXT, finished_at TEXT);
                    INSERT INTO ingestion_steps SELECT id, CAST(run_id AS {storage}), scraper,
                        status, items_upserted, message, started_at, finished_at FROM old_steps;
                    DROP TABLE old_steps;
                """)
                self.internal.commit()
                types = self.internal.execute(
                    "SELECT typeof(r.id), typeof(s.run_id) FROM ingestion_steps s "
                    "JOIN ingestion_runs r ON r.id=s.run_id LIMIT 1").fetchone()
                self.assertEqual(types, (expected_type, expected_type))
                result = subprocess.run(cmd, capture_output=True, text=True)
                self.assert_input_failure(result, private=(str(self.directory),))
                self.assertEqual(json.loads(result.stdout)["failures"],
                                 ["diagnostic input unavailable or invalid"])

    def test_malformed_step_ids_cannot_hide_a_newer_failed_step(self):
        scripts = self.directory / "synthetic-gate"
        scripts.mkdir()
        expectations = {"release_commit": VERIFIER.SEED_RELEASE_COMMIT,
                        "release_tree": VERIFIER.SEED_RELEASE_TREE,
                        "rehearsal_manifest_sha256": VERIFIER.SEED_REHEARSAL_MANIFEST_SHA256,
                        "traders": self.seed_expectations}
        raw = json.dumps(expectations).encode("utf-8")
        (scripts / VERIFIER.SEED_EXPECTATIONS.name).write_bytes(raw)
        template = SCRIPT.read_text(encoding="utf-8")
        self.assertEqual(template.count(VERIFIER.SEED_EXPECTATIONS_SHA256), 1)
        gate = scripts / SCRIPT.name
        gate.write_text(template.replace(VERIFIER.SEED_EXPECTATIONS_SHA256,
                                         hashlib.sha256(raw).hexdigest()), encoding="utf-8")
        cmd = [sys.executable, "-B", str(gate), "--since", SINCE,
               "--baseline-run-id", str(BASELINE), "--scheduler-invocation", INVOCATION,
               "--data-dir", str(self.directory), "--diagnostic-only"]
        baseline = subprocess.run(cmd, capture_output=True, text=True)
        self.assertEqual(baseline.returncode, 2, baseline.stderr or baseline.stdout)
        self.assertIs(json.loads(baseline.stdout)["diagnostic_ok"], True)

        self.internal.executescript("""
            ALTER TABLE ingestion_steps RENAME TO old_steps;
            CREATE TABLE ingestion_steps (id TEXT PRIMARY KEY, run_id INTEGER, scraper TEXT,
                status TEXT, items_upserted INTEGER, message TEXT, started_at TEXT, finished_at TEXT);
            INSERT INTO ingestion_steps SELECT CAST(id AS TEXT), run_id, scraper, status,
                items_upserted, message, started_at, finished_at FROM old_steps;
            DROP TABLE old_steps;
        """)
        self.internal.execute("UPDATE ingestion_steps SET id='9' WHERE scraper=?", (VERIFIER.MSG,))
        self.internal.execute("INSERT INTO ingestion_steps VALUES (?,?,?,?,?,?,?,?)",
                              ("10", 2, VERIFIER.MSG, "error", 124, "failed", SINCE, SINCE))
        self.internal.commit()
        with self.subTest(storage="TEXT sorts 9 before 10"):
            selected = self.internal.execute(
                "SELECT id FROM ingestion_steps WHERE scraper=? ORDER BY id DESC LIMIT 1",
                (VERIFIER.MSG,)).fetchone()[0]
            self.assertEqual(selected, "9")
            result = subprocess.run(cmd, capture_output=True, text=True)
            self.assert_input_failure(result, private=(str(self.directory),))

        # NULL sorts behind integers in descending SQLite order. Checking only
        # the selected row would leave this malformed input undiscovered.
        self.internal.executescript("""
            DROP TABLE ingestion_steps;
            CREATE TABLE ingestion_steps (id, run_id INTEGER, scraper TEXT, status TEXT,
                items_upserted INTEGER, message TEXT, started_at TEXT, finished_at TEXT);
        """)
        self.internal.executemany("INSERT INTO ingestion_steps VALUES (?,?,?,?,?,?,?,?)", [
            (1, 1, VERIFIER.GOTHA, "ok", 19, "ok", SINCE, SINCE),
            (9, 2, VERIFIER.MSG, "ok", 124, "ok", SINCE, SINCE),
            (None, 2, VERIFIER.MSG, "error", 124, "failed", SINCE, SINCE),
        ])
        self.internal.commit()
        with self.subTest(storage="NULL sorts behind integer"):
            selected = self.internal.execute(
                "SELECT id FROM ingestion_steps WHERE scraper=? ORDER BY id DESC LIMIT 1",
                (VERIFIER.MSG,)).fetchone()[0]
            self.assertEqual(selected, 9)
            result = subprocess.run(cmd, capture_output=True, text=True)
            self.assert_input_failure(result, private=(str(self.directory),))

    def test_baseline_requires_an_exact_nonnegative_integer(self):
        class IntSubclass(int):
            pass

        with contextlib.closing(VERIFIER.connect(self.directory / "public.db")) as public, \
                contextlib.closing(VERIFIER.connect(self.directory / "internal.db")) as internal:
            for baseline in (None, False, True, 0.0, "0", IntSubclass(0), -1):
                with self.subTest(baseline=repr(baseline)):
                    with self.assertRaises(VERIFIER._InvalidInput):
                        VERIFIER.verify(public, internal, SINCE, [INVOCATION], baseline,
                                        self.seed_expectations)

    def test_integer_parent_zero_is_ineligible_not_malformed(self):
        self.internal.execute("UPDATE ingestion_runs SET id=0 WHERE id=1")
        self.internal.execute("UPDATE ingestion_steps SET run_id=0 WHERE run_id=1")
        self.internal.execute("UPDATE raw_fetches SET run_id=0 WHERE run_id=1")
        self.internal.commit()
        _, result = self.verify()
        self.assertIs(result["diagnostic_ok"], False)
        self.assertIn(f"{VERIFIER.GOTHA}: latest step parent is not an eligible scheduler run",
                      result["failures"])

    def test_diagnostic_tampered_expectations_are_sanitized_json(self):
        scripts = self.directory / "scripts"
        scripts.mkdir()
        gate = scripts / SCRIPT.name
        shutil.copyfile(SCRIPT, gate)
        expectation = scripts / VERIFIER.SEED_EXPECTATIONS.name
        expectation.write_bytes(b"private tampered manifest")
        cmd = [sys.executable, "-B", str(gate), "--since", SINCE,
               "--baseline-run-id", str(BASELINE), "--scheduler-invocation", INVOCATION,
               "--data-dir", str(self.directory), "--diagnostic-only"]
        result = subprocess.run(cmd, capture_output=True, text=True)
        self.assert_input_failure(result, private=(str(expectation), "private tampered manifest"))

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
        cmd = [sys.executable, "-B", str(gate), "--since", SINCE,
               "--baseline-run-id", str(BASELINE), "--scheduler-invocation", INVOCATION,
               "--data-dir", str(self.directory), "--diagnostic-only"]
        result = subprocess.run(cmd, capture_output=True, text=True)
        self.assertEqual(result.returncode, 2, result.stderr or result.stdout)
        payload = json.loads(result.stdout)
        self.assertTrue(payload["diagnostic_ok"])
        self.assertFalse(payload["ok"])
        self.assertFalse(payload["scheduler_verified"])
        self.assertEqual(payload["mode"], "diagnostic_only")
        blocked_release = subprocess.run(cmd[:-1], capture_output=True, text=True)
        self.assertEqual(blocked_release.returncode, 2)
        self.assertIn("release verification is disabled", blocked_release.stderr)
        missing_dir = subprocess.run(cmd[:-3] + ["--diagnostic-only"], capture_output=True, text=True)
        self.assert_input_failure(missing_dir)

        for missing in ("public.db", "internal.db"):
            with self.subTest(missing=missing):
                incomplete = self.directory / f"private-missing-{missing}"
                incomplete.mkdir()
                other = "internal.db" if missing == "public.db" else "public.db"
                shutil.copyfile(self.directory / other, incomplete / other)
                failed_cmd = cmd.copy()
                failed_cmd[failed_cmd.index("--data-dir") + 1] = str(incomplete)
                failed = subprocess.run(failed_cmd, capture_output=True, text=True)
                self.assert_input_failure(failed, private=(str(incomplete),))
                self.assertFalse((incomplete / missing).exists())

        invalid_db = self.directory / "private-invalid-db"
        invalid_db.mkdir()
        (invalid_db / "public.db").write_bytes(b"not a SQLite database")
        shutil.copyfile(self.directory / "internal.db", invalid_db / "internal.db")
        bad_db_cmd = cmd.copy()
        bad_db_cmd[bad_db_cmd.index("--data-dir") + 1] = str(invalid_db)
        self.assert_input_failure(subprocess.run(bad_db_cmd, capture_output=True, text=True),
                                  private=(str(invalid_db), "not a SQLite database"))

        for flag, value in (("--since", "private-invalid-time"),
                            ("--baseline-run-id", "private-invalid-number"),
                            ("--scheduler-invocation", "private-invalid-id")):
            with self.subTest(flag=flag):
                bad_cmd = cmd.copy()
                bad_cmd[bad_cmd.index(flag) + 1] = value
                self.assert_input_failure(subprocess.run(bad_cmd, capture_output=True, text=True),
                                          private=(value,))
        self.assert_input_failure(subprocess.run(cmd + ["--private-unknown-option"],
                                                 capture_output=True, text=True),
                                  private=("--private-unknown-option",))

        self.internal.execute("UPDATE raw_fetches SET status_code=500")
        self.internal.commit()
        failed = subprocess.run(cmd, capture_output=True, text=True)
        self.assertEqual(failed.returncode, 1, failed.stderr or failed.stdout)
        failure = json.loads(failed.stdout)
        self.assertIs(failure["diagnostic_ok"], False)
        self.assertIs(failure["ok"], False)
        self.assertIs(failure["scheduler_verified"], False)
        self.assertIn(f"{VERIFIER.MSG}: successful source fetch missing", failure["failures"])
        self.internal.execute("UPDATE raw_fetches SET status_code=200")
        self.internal.commit()

        path = scripts / f"pending-corrections-{short}-seed-expectations.json"
        original_bytes = path.read_bytes()
        original_gate = gate.read_text(encoding="utf-8")
        original_digest = hashlib.sha256(original_bytes).hexdigest()
        self.assertIn(original_digest, original_gate)
        expected = json.loads(original_bytes)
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
                self.assert_input_failure(result, private=(str(path), replacement))

        # Matching the digest alone must not make malformed or structurally
        # invalid JSON printable as an exception (or a successful diagnostic).
        for raw in (b'private-not-json', b'[]', b'{"traders": {}}', b'\xff',
                    b'[' * 1100 + b'0' + b']' * 1100):
            with self.subTest(digest_matched_raw=raw):
                path.write_bytes(raw)
                gate.write_text(original_gate.replace(original_digest, hashlib.sha256(raw).hexdigest()),
                                encoding="utf-8")
                result = subprocess.run(cmd, capture_output=True, text=True)
                self.assert_input_failure(result, private=(str(path), "private-not-json"))

        path.unlink()
        missing_expectations = subprocess.run(cmd, capture_output=True, text=True)
        self.assert_input_failure(missing_expectations, private=(str(path),))

    def test_json_decoder_recursion_is_handled_at_the_input_boundary(self):
        with mock.patch.object(VERIFIER.json, "loads", side_effect=RecursionError("private parser payload")):
            with self.assertRaises(ValueError):
                VERIFIER.load_seed_expectations()
            code, result = self.verify()
        self.assertEqual(code, 1)
        self.assertIs(result["diagnostic_ok"], False)
        self.assertNotIn("private parser payload", json.dumps(result))

    def test_legacy_parent_schema_remains_a_negative_diagnostic(self):
        self.internal.executescript("""
            ALTER TABLE ingestion_runs RENAME TO old_runs;
            CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT,
                finished_at TEXT, status TEXT);
            INSERT INTO ingestion_runs SELECT id, started_at, finished_at, status FROM old_runs;
            DROP TABLE old_runs;
        """)
        self.internal.commit()
        cmd = [sys.executable, "-B", str(SCRIPT), "--since", SINCE,
               "--baseline-run-id", str(BASELINE), "--scheduler-invocation", INVOCATION,
               "--data-dir", str(self.directory), "--diagnostic-only"]
        result = subprocess.run(cmd, capture_output=True, text=True)
        self.assertEqual(result.returncode, 1, result.stderr or result.stdout)
        self.assertEqual(result.stderr, "")
        payload = json.loads(result.stdout)
        self.assertIs(payload["diagnostic_ok"], False)
        self.assertTrue(any("scheduler parent provenance unavailable" in failure
                            for failure in payload["failures"]))

    def test_release_disabled_before_database_access(self):
        argv = [str(SCRIPT), "--since", SINCE, "--baseline-run-id", str(BASELINE),
                "--scheduler-invocation", INVOCATION, "--data-dir", str(self.directory)]
        with mock.patch.object(sys, "argv", argv), mock.patch.object(VERIFIER, "connect") as connect, \
                contextlib.redirect_stderr(io.StringIO()) as stderr:
            with self.assertRaises(SystemExit) as exc:
                VERIFIER.main()
        self.assertEqual(exc.exception.code, 2)
        self.assertIn("release verification is disabled", stderr.getvalue())
        connect.assert_not_called()

    def test_unexpected_programmer_exceptions_are_not_masked(self):
        argv = [str(SCRIPT), "--since", SINCE, "--baseline-run-id", str(BASELINE),
                "--scheduler-invocation", INVOCATION, "--data-dir", str(self.directory),
                "--diagnostic-only"]
        for error in (TypeError("programming error"), ValueError("programming error"),
                      RuntimeError("programming error"), sqlite3.ProgrammingError("programming error")):
            with self.subTest(error=type(error).__name__), mock.patch.object(sys, "argv", argv), \
                    mock.patch.object(VERIFIER, "verify", side_effect=error), \
                    contextlib.redirect_stdout(io.StringIO()) as stdout:
                with self.assertRaises(type(error)):
                    VERIFIER.main()
                self.assertEqual(stdout.getvalue(), "")

    def test_pinner_never_executes_template_or_overwrites_existing_artifacts(self):
        scripts = self.directory / "scripts"
        (scripts / "release").mkdir(parents=True)
        pin = scripts / "release" / "pin_pending_corrections.py"
        shutil.copyfile(SCRIPT.parent / "release" / pin.name, pin)
        marker = self.directory / "unreviewed-template-ran"
        template = SCRIPT.read_text(encoding="utf-8") + (
            f"\nfrom pathlib import Path\nPath({str(marker)!r}).touch()\n")
        (scripts / SCRIPT.name).write_text(template, encoding="utf-8")
        release, tree = "a" * 40, "b" * 40
        probe = self.directory / "manifest.json"
        probe.write_text(json.dumps({"repository_head": release, "repository_tree": tree}))
        cmd = [sys.executable, "-B", str(pin), "--release", release, "--tree", tree,
               "--rehearsal", str(self.directory / "public.db"), "--manifest", str(probe),
               "--short", release[:8]]
        proc = subprocess.run(cmd, capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(proc.stdout)["selfcheck"], "syntax_and_pin_substitutions_only")
        self.assertFalse(marker.exists())
        paths = (scripts / f"pending-corrections-{release[:8]}-seed-expectations.json",
                 scripts / f"verify-pending-corrections-{release[:8]}.py")
        before = [path.read_bytes() for path in paths]
        again = subprocess.run(cmd, capture_output=True, text=True)
        self.assertNotEqual(again.returncode, 0)
        self.assertIn("Refusing to overwrite", again.stderr)
        self.assertEqual([path.read_bytes() for path in paths], before)
        self.assertFalse(marker.exists())
        mismatched = cmd.copy()
        mismatched[mismatched.index("--release") + 1] = "c" * 40
        mismatched[mismatched.index("--short") + 1] = "c" * 8
        bad_manifest = subprocess.run(mismatched, capture_output=True, text=True)
        self.assertNotEqual(bad_manifest.returncode, 0)
        self.assertIn("manifest release/tree", bad_manifest.stderr)
        self.assertFalse((scripts / "verify-pending-corrections-cccccccc.py").exists())
        invalid_path = cmd.copy()
        invalid_path[invalid_path.index("--short") + 1] = "../escape"
        bad_short = subprocess.run(invalid_path, capture_output=True, text=True)
        self.assertNotEqual(bad_short.returncode, 0)
        self.assertIn("short must be a release prefix", bad_short.stderr)
        historical = cmd.copy()
        historical[historical.index("--release") + 1] = "f7ebbb9e851e77e013e1dde32374da728826bb9c"
        historical[historical.index("--short") + 1] = "f7ebbb9e"
        refused = subprocess.run(historical, capture_output=True, text=True)
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("Historical f7 artifacts are frozen", refused.stderr)
        frozen_short = historical[historical.index("--short") + 1]
        self.assertFalse((scripts / f"verify-pending-corrections-{frozen_short}.py").exists())
        self.assertFalse((scripts / f"pending-corrections-{frozen_short}-seed-expectations.json").exists())
        self.assertEqual([path.read_bytes() for path in paths], before)

        duplicate_release = "d" * 40
        probe.write_text('{"repository_head":"' + duplicate_release + '",'
                         '"repository_head":"' + duplicate_release + '",'
                         '"repository_tree":"' + tree + '"}', encoding="utf-8")
        duplicate = cmd.copy()
        duplicate[duplicate.index("--release") + 1] = duplicate_release
        duplicate[duplicate.index("--short") + 1] = duplicate_release[:8]
        bad_manifest = subprocess.run(duplicate, capture_output=True, text=True)
        self.assertNotEqual(bad_manifest.returncode, 0)
        self.assertIn("manifest must be valid JSON", bad_manifest.stderr)
        self.assertFalse((scripts / "verify-pending-corrections-dddddddd.py").exists())
        self.assertFalse((scripts / "pending-corrections-dddddddd-seed-expectations.json").exists())

    def test_utc_timestamp_requires_ascii_digits_and_retains_nanoseconds(self):
        base = VERIFIER.parse_utc_ns("2026-10-11T00:00:00Z")
        self.assertIsNotNone(base)
        self.assertEqual(VERIFIER.parse_utc_ns("2026-10-11T00:00:00.000000001Z"), base + 1)
        self.assertEqual(VERIFIER.parse_utc_ns("2026-10-11T00:00:00.123456789+00:00"),
                         base + 123456789)
        self.assertEqual(VERIFIER.parse_utc_ns("2026-10-11T00:00:00.999999999Z"),
                         base + 999999999)
        for value in ("٢٠٢٦-10-11T00:00:00Z", "2026-١٠-11T00:00:00Z",
                      "2026-10-١١T00:00:00Z", "2026-10-11T٠٠:00:00Z",
                      "2026-10-11T00:٠٠:00Z", "2026-10-11T00:00:٠٠Z",
                      "2026-10-11T00:00:00.٠Z", "2026-10-11T00:00:00.１２３Z",
                      "2026-10-11T00:00:00.0000000000Z"):
            with self.subTest(value=value):
                self.assertIsNone(VERIFIER.parse_utc_ns(value))

    def test_latest_malformed_step_never_falls_back_to_passing_step(self):
        for started, finished, failure in (
                ("２０２６-10-11T00:00:00Z", SINCE, "malformed start time"),
                ("2026-10-11T00:00:00.٠Z", SINCE, "malformed start time"),
                ("2026-10-11T00:00:00.0000000000Z", SINCE, "malformed start time"),
                (SINCE, "2026-10-11T00:00:00.٠Z", "successful post-rollout step missing")):
            with self.subTest(started=started, finished=finished):
                self.internal.execute("INSERT INTO ingestion_steps VALUES (?,?,?,?,?,?,?,?)",
                                      (3, 2, VERIFIER.MSG, "ok", 124, "ok", started, finished))
                self.internal.commit()
                try:
                    code, result = self.verify()
                    self.assertEqual(code, 1, result)
                    self.assertTrue(any(failure in item for item in result["failures"]), result)
                finally:
                    self.internal.execute("DELETE FROM ingestion_steps WHERE id=3")
                    self.internal.commit()

    def test_msg_quote_one_nanosecond_before_since_is_stale(self):
        self.public.execute("UPDATE prices SET observed_at=? WHERE id=1",
                            ("2026-10-10T23:59:59.999999999Z",))
        self.public.commit()
        _, result = self.verify()
        self.assertIn("MSG: source/freshness mismatch", result["failures"])

    def test_green_fixture_is_diagnostic_only_and_preserves_database_bytes(self):
        paths = [self.directory / name for name in ("public.db", "internal.db")]
        before = [path.read_bytes() for path in paths]
        _, result = self.verify()
        self.assertIs(result["ok"], False)
        self.assertIs(result["scheduler_verified"], False)
        self.assertIs(result["diagnostic_ok"], True)
        self.assertEqual(result["mode"], "diagnostic_only")
        self.assertEqual(result["failures"], [])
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
                result = VERIFIER.verify(self.public, self.internal, SINCE, [INVOCATION], BASELINE,
                                         self.seed_expectations)
                self.public.rollback()
                self.assertIs(result["diagnostic_ok"], False)
                self.assertIs(result["ok"], False)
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

    def test_successful_fetch_must_match_selected_step_run_and_scraper(self):
        # A green fetch for the right scraper on another run, or for another
        # scraper on the same run, is not associated with the selected step.
        self.internal.execute("DELETE FROM raw_fetches WHERE scraper=?", (VERIFIER.MSG,))
        self.internal.executemany("INSERT INTO raw_fetches VALUES (?,?,?,?,?)", [
            (1, VERIFIER.MSG, VERIFIER.MSG_URL, 200, 100),
            (2, "unrelated-scraper", VERIFIER.MSG_URL, 200, 100),
        ])
        self.internal.commit()
        code, result = self.verify()
        self.assertEqual(code, 1)
        self.assertIn(f"{VERIFIER.MSG}: successful source fetch missing", result["failures"])

    def test_fetch_rejects_modified_run_or_scraper(self):
        for column, value in (("run_id", 999), ("scraper", "other-handler")):
            with self.subTest(column=column):
                self.internal.execute(f"UPDATE raw_fetches SET {column}=? WHERE scraper=?",
                                      (value, VERIFIER.MSG))
                self.internal.commit()
                code, result = self.verify()
                self.assertEqual(code, 1)
                self.assertIn(f"{VERIFIER.MSG}: successful source fetch missing", result["failures"])
                self.internal.execute("DELETE FROM raw_fetches WHERE run_id=999 OR scraper='other-handler'")
                self.internal.execute("INSERT INTO raw_fetches VALUES (?,?,?,?,?)",
                                      (2, VERIFIER.MSG, VERIFIER.MSG_URL, 200, 100))
                self.internal.commit()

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
