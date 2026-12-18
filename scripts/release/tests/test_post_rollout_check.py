"""Exercise the post-rollout CLI using only a copied script and synthetic inputs."""

import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[1] / "post_rollout_check.py"
SHORT = "abcd1234"
COMMIT = SHORT + "0" * 32
TREE = "e" * 40
STARTED = "2021-12-01T04:05:06.123456+00:00"
PENDING = f"verify-pending-corrections-{SHORT}.py"
WAVE = f"verify-wave-e-postrollout-{SHORT}.py"

# Install isolation before running the unmodified copy as __main__. No actual
# SQLite connection or gate subprocess can escape the synthetic fixture root.
RUN_CLI = """
import json, runpy, sqlite3, sys
from pathlib import Path
from urllib.parse import urlsplit

script, db_file, events = map(Path, sys.argv[1:])
scripts = script.parents[1]

def record(*values):
    with events.open('a') as handle:
        handle.write(json.dumps(values) + '\\n')

def guard(event, args):
    if event == 'sqlite3.connect' and args[0] != db_file.as_uri() + '?mode=ro':
        raise AssertionError('attempted to open a non-fixture or writable database')
    if event == 'subprocess.Popen':
        exe, argv, cwd, _ = args
        if exe != sys.executable or Path(cwd, argv[1]).resolve().parent != scripts:
            raise AssertionError('attempted to invoke a non-fixture gate')
    if event.startswith('socket.'):
        raise AssertionError('network forbidden in post-rollout CLI test')

sys.addaudithook(guard)
real_connect = sqlite3.connect

def fixture_connect(database, *args, **kwargs):
    record('db', database)
    original = urlsplit(database)
    if original.scheme != 'file' or kwargs.get('uri') is not True:
        raise AssertionError('SQLite connection must use a file URI')
    conn = real_connect(db_file.as_uri() + '?' + original.query, *args, **kwargs)
    conn.set_trace_callback(lambda sql: record('sql', sql))
    return conn

sqlite3.connect = fixture_connect
sys.argv = [str(script)]
runpy.run_path(str(script), run_name='__main__')
"""


class PostRolloutCheckTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="post-rollout-check-")
        self.addCleanup(temp.cleanup)
        base = Path(temp.name)
        self.scripts = base / "repo/scripts"
        self.script = self.scripts / "release" / SCRIPT.name
        self.script.parent.mkdir(parents=True)
        shutil.copyfile(SCRIPT, self.script)
        self.cwd = base / "invocation"
        self.cwd.mkdir()
        self.db = base / "public.db"
        self.events = base / "events.jsonl"
        self.manifest_path = self.cwd / "manifest.json"
        self.manifest = {
            "release_source_commit": COMMIT,
            "release_source_tree": TREE,
            "status": "verified_maintenance_retained",
            "candidate_started_utc": STARTED,
        }
        self.write_manifest()
        (self.cwd / "targets.json").write_text('["fixture-trader"]')
        (self.cwd / "geo.json").write_text("[]")
        conn = sqlite3.connect(self.db)
        conn.executescript("""
            CREATE TABLE traders (slug TEXT PRIMARY KEY, name TEXT, street TEXT,
                postcode TEXT, phone TEXT, website TEXT, website_status TEXT,
                status TEXT, lat REAL, lon REAL, dropoff_json TEXT, updated_at TEXT);
            INSERT INTO traders (slug) VALUES ('fixture-trader');
            CREATE TABLE materials (id INTEGER);
            CREATE TABLE prices (id INTEGER);
            CREATE TABLE current_prices (id INTEGER);
        """)
        conn.close()
        self.env = {
            "PYTHONDONTWRITEBYTECODE": "1",
            "FIXTURE_EVENTS": str(self.events),
            "RELEASE_COMMIT": COMMIT,
            "RELEASE_TREE": TREE,
            "RELEASE_SHORT": SHORT,
            "RELEASE_ROLLOUT_MANIFEST": self.manifest_path.name,
            "RELEASE_TARGET_SLUGS": "targets.json",
            "RELEASE_GEO_SLUGS": "geo.json",
        }
        for gate in (PENDING, WAVE, "verify-wave-e-postrollout-6b3da663.py",
                     "verify-pending-corrections.py"):
            self.write_gate(gate)

    def write_manifest(self):
        self.manifest_path.write_text(json.dumps(self.manifest))

    def write_gate(self, name, *, exit_code=0):
        (self.scripts / name).write_text(
            "import json, os, sys\n"
            "with open(os.environ['FIXTURE_EVENTS'], 'a') as events:\n"
            f"    events.write(json.dumps(['gate', {name!r}, sys.argv[1:]]) + '\\n')\n"
            "print('{\"ok\": true}')\n"
            f"sys.exit({exit_code})\n"
        )

    def run_check(self):
        self.events.unlink(missing_ok=True)
        return subprocess.run(
            [sys.executable, "-B", "-c", RUN_CLI, str(self.script), str(self.db), str(self.events)],
            env=self.env, cwd=self.cwd, capture_output=True, text=True, timeout=10,
        )

    def read_events(self):
        return [json.loads(line) for line in self.events.read_text().splitlines()]

    def assert_preflight_blocked(self, field):
        proc = self.run_check()
        self.assertFalse(self.events.exists(), "invalid input must not reach SQLite or any gate")
        self.assertEqual(proc.returncode, 2, proc.stderr or proc.stdout)
        result = json.loads(proc.stdout)
        self.assertIs(result["ok"], False)
        self.assertIn(field, result["error"])

    def test_missing_input_blocks_before_db_or_gates(self):
        for field in ("RELEASE_ROLLOUT_MANIFEST", "RELEASE_COMMIT", "RELEASE_TREE", "RELEASE_SHORT"):
            with self.subTest(field=field):
                value = self.env.pop(field)
                try:
                    self.assert_preflight_blocked(field)
                finally:
                    self.env[field] = value

    def test_unreadable_or_malformed_manifest_blocks_before_db_or_gates(self):
        self.manifest_path.unlink()
        self.assert_preflight_blocked("RELEASE_ROLLOUT_MANIFEST")
        conflicting_status = '{"status":"failed_maintenance_retained",' + json.dumps(self.manifest)[1:]
        for content in ("{", "[]", conflicting_status):
            with self.subTest(content=content):
                self.manifest_path.write_text(content)
                self.assert_preflight_blocked("RELEASE_ROLLOUT_MANIFEST")

    def test_invalid_rollout_result_blocks_before_db_or_gates(self):
        for field, value in (
            ("release_source_commit", SHORT + "1" * 32),
            ("release_source_tree", "d" * 40),
            ("status", "post_upgrade_pair_verified"),
            ("status", "failed_maintenance_retained"),
            ("status", None),
            ("candidate_started_utc", None),
            ("candidate_started_utc", 0),
            ("candidate_started_utc", "2021-12-01T04:05:06"),
            ("candidate_started_utc", "2021-12-01T04:05:06-01:00"),
            ("candidate_started_utc", "2021-02-29T04:05:06Z"),
            ("candidate_started_utc", "9999-12-31T23:59:59Z"),
        ):
            with self.subTest(field=field, value=value):
                manifest = self.manifest | {field: value}
                if value is None:
                    del manifest[field]
                self.manifest_path.write_text(json.dumps(manifest))
                self.assert_preflight_blocked(field)

    def test_short_must_be_a_candidate_commit_prefix(self):
        self.env["RELEASE_SHORT"] = "12345678"
        self.assert_preflight_blocked("RELEASE_SHORT")

    def test_invalid_slug_inputs_block_before_db_or_gates(self):
        for field in ("RELEASE_TARGET_SLUGS", "RELEASE_GEO_SLUGS"):
            with self.subTest(field=field, problem="unset"):
                value = self.env.pop(field)
                try:
                    self.assert_preflight_blocked(field)
                finally:
                    self.env[field] = value
            for content in ('{}', '[null]', '["Not a slug"]', ''):
                with self.subTest(field=field, content=content):
                    path = self.cwd / self.env[field]
                    original = path.read_text()
                    try:
                        path.write_text(content)
                        self.assert_preflight_blocked(field)
                    finally:
                        path.write_text(original)

    def test_generic_pending_cannot_substitute_for_candidate_pin(self):
        pin = self.scripts / PENDING
        pin.unlink()
        self.assert_preflight_blocked(PENDING)
        pin.symlink_to("verify-pending-corrections.py")
        self.assert_preflight_blocked(PENDING)

    def test_missing_candidate_wave_blocks_before_db_or_gates(self):
        (self.scripts / WAVE).unlink()
        self.assert_preflight_blocked(WAVE)

    def test_nonzero_gate_exit_cannot_be_overridden_by_ok_payload(self):
        for name, label in ((PENDING, "pending_corrections"), (WAVE, f"wave_e_{SHORT}")):
            with self.subTest(gate=name):
                self.write_gate(name, exit_code=7)
                try:
                    proc = self.run_check()
                    self.assertEqual(proc.returncode, 1, proc.stderr or proc.stdout)
                    result = json.loads(proc.stdout)
                    self.assertIs(result["ok"], False)
                    self.assertIs(result["gates"][label]["ok"], False)
                    self.assertEqual(result["gates"][label]["exit_code"], 7)
                finally:
                    self.write_gate(name)

    def test_pending_uses_candidate_start_verbatim(self):
        for since in (STARTED, "2021-12-01T04:05:06Z"):
            with self.subTest(since=since):
                self.manifest["candidate_started_utc"] = since
                self.write_manifest()
                proc = self.run_check()
                self.assertEqual(proc.returncode, 0, proc.stderr or proc.stdout)
                result = json.loads(proc.stdout)
                self.assertIs(result["ok"], True)
                calls = [e[1:] for e in self.read_events() if e[0] == "gate"]
                self.assertEqual([args for name, args in calls if name == PENDING], [["--since", since]])
                self.assertNotIn("verify-pending-corrections.py", [name for name, _ in calls])
                self.assertEqual(result["rollout_binding"], {
                    "manifest_path": str(self.manifest_path),
                    "status": "verified_maintenance_retained",
                    "release_source_commit": COMMIT,
                    "release_source_tree": TREE,
                    "release_short": SHORT,
                    "candidate_started_utc": since,
                })
                pending = result["gates"]["pending_corrections"]
                self.assertEqual(pending["since"], since)
                self.assertEqual(pending["since_source"], "RELEASE_ROLLOUT_MANIFEST.candidate_started_utc")

    def test_sqlite_reads_are_read_only(self):
        before = self.db.read_bytes()
        proc = self.run_check()
        self.assertEqual(proc.returncode, 0, proc.stderr or proc.stdout)
        result = json.loads(proc.stdout)
        self.assertEqual(result["counts"]["traders"], 1)
        self.assertEqual(result["target_rows"]["fixture-trader"]["slug"], "fixture-trader")
        events = self.read_events()
        uris = [uri for kind, uri, *_ in events if kind == "db"]
        self.assertEqual(len(uris), 1)
        self.assertTrue(uris[0].endswith("?mode=ro"))
        statements = [sql.upper().replace(" ", "") for kind, sql, *_ in events if kind == "sql"]
        first_select = next(i for i, sql in enumerate(statements) if sql.startswith("SELECT"))
        self.assertIn("PRAGMAQUERY_ONLY=ON", statements[:first_select])
        self.assertEqual(self.db.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
