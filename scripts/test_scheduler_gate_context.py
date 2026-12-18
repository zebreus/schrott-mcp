"""Synthetic separate-gate consistency checks, NOT acquisition integration.

The release provider remains fail-closed. Even a consistent injected observation
is only diagnostic and proves neither binding, code pins, systemd identity nor
snapshot acquisition. No production DB/service is touched.
"""
import copy
import io
import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from contextlib import ExitStack, closing, contextmanager, redirect_stdout
from datetime import datetime, timedelta
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from scripts import test_verify_handler_release as handlers
from scripts import test_verify_kernschrott_release as kern
from scripts import test_verify_mkm_release as mkm


CASES = (
    (handlers.VerifyReleaseTests, handlers.VERIFIER, handlers.SINCE),
    (kern.KernReleaseTests, kern.V, kern.SINCE),
    (mkm.MkmAllRequestReleaseTests, mkm.V, mkm.ALL_REQUEST_SINCE),
)
FIRST = "1" * 32
FINAL = "2" * 32
OTHER = "3" * 32


def at(since, seconds=0, nanoseconds=0):
    base = datetime.fromisoformat(since.replace("Z", "+00:00")) + timedelta(seconds=seconds)
    return base.strftime("%Y-%m-%dT%H:%M:%S") + f".{nanoseconds:09d}+00:00"


def rows(result):
    return result if isinstance(result, list) else [result]


# Audit hooks reject even accidental DB/service/network access outside the
# explicit fixtures. Release-mode tests must fail BEFORE ANY DB access.
CLI = """
import json, runpy, sys
from pathlib import Path
script, directory, since, mode = sys.argv[1:]
allowed = { (Path(directory) / name).resolve().as_uri() + '?mode=ro'
            for name in ('public.db', 'internal.db') } if mode == 'diagnostic' else set()
def guard(event, args):
    if event == 'sqlite3.connect' and args[0] not in allowed:
        raise AssertionError('non-fixture, writable or unexpected database access')
    if event == 'subprocess.Popen' or event.startswith('socket.'):
        raise AssertionError('service/process/network access forbidden')
sys.addaudithook(guard)
sys.argv = [script, '--since', since, '--data-dir', directory]
if mode == 'diagnostic':
    sys.argv += ['--diagnostic-only']
runpy.run_path(script, run_name='__main__')
"""


class SeparateGateContextTests(unittest.TestCase):
    def fixtures(self):
        for case, verifier, since in CASES:
            fixture = case()
            try:
                fixture.setUp()
                fixture.internal.row_factory = fixture.public.row_factory = sqlite3.Row
                fixture.internal.execute(
                    "CREATE TABLE ingestion_runs(id INTEGER PRIMARY KEY,started_at TEXT,"
                    "finished_at TEXT,status TEXT,trigger_kind TEXT,scheduler_invocation TEXT)")
                fixture.internal.execute("INSERT INTO ingestion_runs VALUES(1,?,?,'ok','scheduler',?)",
                                         (since, at(since, 30), FIRST))
                fixture.internal.commit()
                gate = verifier._gate()
                slugs = tuple(verifier.HANDLERS) if hasattr(verifier, "HANDLERS") else (verifier.SLUG,)
                yield fixture, verifier, gate, slugs, since
            finally:
                fixture.doCleanups()

    def windows(self, since):
        return {
            "first": {"invocation_id": FIRST, "started_utc": since,
                      "cutoff_utc": at(since, 40), "baseline_run_id": 0},
            "final": {"invocation_id": FINAL, "started_utc": at(since, 60),
                      "cutoff_utc": at(since, 100), "baseline_run_id": 1},
        }

    def run_synthetic(self, fixture, verifier, gate, slugs, since, *, transform=None,
                      exit_error=None, caller_since=None):
        fixture.public.commit()
        fixture.internal.commit()
        output = io.StringIO()
        events = []

        @contextmanager
        def provider(args):
            events.append("entry")
            with ExitStack() as stack:
                public = stack.enter_context(closing(gate.connect(fixture.directory / "public.db")))
                internal = stack.enter_context(closing(gate.connect(fixture.directory / "internal.db")))
                for db in (public, internal):
                    self.assertEqual(db.execute("PRAGMA query_only").fetchone()[0], 1)
                    db.execute("BEGIN")
                    db.set_trace_callback(lambda statement: events.append(statement))
                observation = gate.Observation(
                    public=public, internal=internal, since=since, baseline_run_id=0,
                    windows=self.windows(since), evidence={"synthetic": True})
                if transform:
                    transform(observation)
                try:
                    yield observation
                finally:
                    self.assertEqual(output.getvalue(), "", "success emitted before identity bracket closed")
                    events.append("exit")
                    if exit_error:
                        raise gate.ContextError(exit_error)

        args = SimpleNamespace(since=caller_since or since, data_dir=fixture.directory, diagnostic_only=False)
        with mock.patch.object(gate, "_open_verified_observation", provider), redirect_stdout(output):
            code = gate.run_cli(args, slugs, verifier._check_data)
        result = json.loads(output.getvalue())
        self.assertEqual(events[0], "entry")
        self.assertEqual(events[-1], "exit")
        return code, rows(result)

    def assert_unverified(self, code, result):
        self.assertIn(code, (1, 2))
        for item in result:
            self.assertFalse(item["ok"], item)
            self.assertFalse(item["scheduler_verified"], item)
            self.assertTrue(any("provenance unverified" in f for f in item["failures"]), item)

    def assert_parent_qualified(self, code, result):
        self.assertEqual(code, 1, result)
        self.assert_unverified(code, result)
        for item in result:
            self.assertEqual(item["mode"], "diagnostic_only", item)
            self.assertTrue(item["parent_consistency"], item)
            self.assertIn("parent_diagnostic", item)
            self.assertNotIn("scheduler_parent", item)

    def assert_parent_rejected(self, code, result):
        self.assertEqual(code, 1, result)
        self.assert_unverified(code, result)
        for item in result:
            self.assertEqual(item["mode"], "diagnostic_only", item)
            self.assertFalse(item["parent_consistency"], item)
            self.assertNotIn("parent_diagnostic", item)
            self.assertTrue(any("scheduler parent consistency failed:" in f
                                for f in item["failures"]), item)

    def test_constructed_observation_never_authenticates_release(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            with self.subTest(script=Path(verifier.__file__).name):
                observation = gate.Observation(
                    public=fixture.public, internal=fixture.internal, since=since,
                    baseline_run_id=0, windows=self.windows(since),
                    evidence={"authenticated": True, "scheduler_verified": True})
                result = gate._check_observation(
                    observation, SimpleNamespace(since=since), slugs, verifier._check_data)
                for item in rows(result):
                    self.assertTrue(item["diagnostic_ok"], item)
                    self.assertFalse(item["ok"], item)
                    self.assertFalse(item["scheduler_verified"], item)
                    self.assertEqual(item["mode"], "diagnostic_only")
                    self.assertTrue(item["parent_consistency"], item)
                    self.assertNotIn("rollout_observation", item)

    def test_first_parent_cannot_exceed_final_stopped_snapshot_maximum(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            with self.subTest(script=Path(verifier.__file__).name):
                observation = gate.Observation(
                    public=fixture.public, internal=fixture.internal, since=since,
                    baseline_run_id=0, windows=self.windows(since), evidence={"synthetic": True})
                # Equality with the final stopped maximum is allowed.
                step = fixture.internal.execute("SELECT * FROM ingestion_steps LIMIT 1").fetchone()
                self.assertEqual(gate._parent(fixture.internal, step, observation)["run"]["id"], 1)
                fixture.internal.execute("UPDATE ingestion_runs SET id=2")
                fixture.internal.execute("UPDATE ingestion_steps SET run_id=2")
                fixture.internal.execute("UPDATE raw_fetches SET run_id=2")
                step = fixture.internal.execute("SELECT * FROM ingestion_steps LIMIT 1").fetchone()
                with self.assertRaisesRegex(gate.ContextError, "first.*(snapshot|baseline)"):
                    gate._parent(fixture.internal, step, observation)
                result = rows(gate._check_observation(
                    observation, SimpleNamespace(since=since), slugs, verifier._check_data))
                self.assert_parent_rejected(1, result)
                self.assertTrue(all(any("first scheduler parent is after final stopped snapshot baseline" in f
                                        for f in item["failures"]) for item in result))

    def test_latest_step_with_unicode_fraction_never_falls_back(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            with self.subTest(script=Path(verifier.__file__).name):
                malformed = at(since, 1).replace(".000000000+00:00", ".１Z")
                columns = [row[1] for row in fixture.internal.execute("PRAGMA table_info(ingestion_steps)")]
                for step in fixture.internal.execute("SELECT * FROM ingestion_steps").fetchall():
                    values = dict(step)
                    values.update(id=step["id"] + 100, started_at=malformed,
                                  finished_at=at(since, 30))
                    fixture.internal.execute(
                        "INSERT INTO ingestion_steps VALUES(" + ",".join("?" for _ in columns) + ")",
                        [values[column] for column in columns])
                result, steps = gate.diagnose(
                    fixture.public, fixture.internal, since, slugs, verifier._check_data)
                self.assertTrue(all(steps[slug] is None for slug in slugs), steps)
                self.assertFalse(any(item["diagnostic_ok"] for item in rows(result)), result)

    def test_correct_first_parent_for_each_gate_and_terminal_status(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            paths = [fixture.directory / name for name in ("public.db", "internal.db")]
            for status in ("ok", "partial", "warning"):
                with self.subTest(status=status):
                    fixture.internal.execute("UPDATE ingestion_runs SET status=?", (status,))
                    fixture.internal.commit()
                    before = [path.read_bytes() for path in paths]
                    code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
                    self.assert_parent_qualified(code, result)
                    for item in result:
                        self.assertTrue(item["diagnostic_ok"], item)
                        self.assertEqual(item["parent_diagnostic"]["activation"], "first")
                        self.assertEqual(item["parent_diagnostic"]["run"]["status"], status)
                    self.assertEqual(before, [path.read_bytes() for path in paths])

    def to_final(self, fixture, since):
        fixture.internal.execute("INSERT INTO ingestion_runs VALUES(3,?,?,'warning','scheduler',?)",
                                 (at(since, 60), at(since, 90), FINAL))
        fixture.internal.execute("UPDATE ingestion_steps SET run_id=3,started_at=?,finished_at=?",
                                 (at(since, 60), at(since, 90)))
        fixture.internal.execute("UPDATE raw_fetches SET run_id=3")
        if isinstance(fixture, mkm.MkmAllRequestReleaseTests):
            stamp = at(since, 70)
            manifest = copy.deepcopy(fixture.manifest)
            manifest["observed_at"] = stamp
            fixture.public.execute("UPDATE source_article_snapshots SET observed_at=?,manifest_json=?",
                                   (stamp, json.dumps(manifest)))
            for table in ("trader_materials", "article_acceptance_owners"):
                fixture.public.execute(f"UPDATE {table} SET observed_at=?", (stamp,))

    def test_correct_later_final_parent_is_not_forced_to_global_first_run(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            self.to_final(fixture, since)
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
            self.assert_parent_qualified(code, result)
            for item in result:
                self.assertTrue(item["diagnostic_ok"], item)
                self.assertEqual(item["parent_diagnostic"]["activation"], "final")
                self.assertEqual(item["parent_diagnostic"]["run"]["id"], 3)

    def test_actual_parent_not_global_scheduler_witness(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            fixture.internal.execute("INSERT INTO ingestion_runs VALUES(2,?,?,'ok','forced',NULL)",
                                     (since, at(since, 30)))
            fixture.internal.execute("UPDATE ingestion_steps SET run_id=2")
            fixture.internal.execute("UPDATE raw_fetches SET run_id=2")
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
            self.assert_parent_rejected(code, result)
            self.assertTrue(all(item["diagnostic_ok"] for item in result))

    def test_wrong_parent_and_old_schema_fail_each_gate(self):
        mutations = (
            "UPDATE ingestion_runs SET trigger_kind='manual',scheduler_invocation=NULL",
            "UPDATE ingestion_runs SET trigger_kind='unknown',scheduler_invocation=NULL",
            "UPDATE ingestion_runs SET scheduler_invocation='" + OTHER + "'",
            "UPDATE ingestion_runs SET scheduler_invocation=NULL",
            "UPDATE ingestion_runs SET scheduler_invocation='" + "0" * 32 + "'",
            "UPDATE ingestion_runs SET scheduler_invocation='" + "A" * 32 + "'",
            "UPDATE ingestion_runs SET status='running'",
            "UPDATE ingestion_runs SET finished_at=NULL",
            "DELETE FROM ingestion_runs",
            "ALTER TABLE ingestion_runs DROP COLUMN scheduler_invocation",
        )
        for fixture, verifier, gate, slugs, since in self.fixtures():
            for statement in mutations:
                with self.subTest(mutation=statement):
                    fixture.internal.execute("SAVEPOINT mutation")
                    try:
                        fixture.internal.execute(statement)
                        # These arbitrary test connections are not release acquisition.
                        observation = gate.Observation(public=fixture.public, internal=fixture.internal,
                            since=since, baseline_run_id=0, windows=self.windows(since), evidence={"synthetic": True})
                        result = gate._check_observation(
                            observation, SimpleNamespace(since=since), slugs, verifier._check_data)
                        self.assert_parent_rejected(1, rows(result))
                    finally:
                        fixture.internal.execute("ROLLBACK TO mutation")
                        fixture.internal.execute("RELEASE mutation")

    def test_newest_forced_or_malformed_step_never_falls_back(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            fixture.internal.execute("INSERT INTO ingestion_runs VALUES(2,?,?,'ok','forced',NULL)",
                                     (since, at(since, 30)))
            columns = [row[1] for row in fixture.internal.execute("PRAGMA table_info(ingestion_steps)")]
            for step in fixture.internal.execute("SELECT * FROM ingestion_steps").fetchall():
                values = dict(step)
                values.update(id=step["id"] + 100, run_id=2)
                fixture.internal.execute("INSERT INTO ingestion_steps VALUES(" + ",".join("?" for _ in columns) + ")",
                                         [values[column] for column in columns])
            for fetch in fixture.internal.execute("SELECT * FROM raw_fetches").fetchall():
                values = list(fetch)
                values[0] += 100
                values[1] = 2
                fixture.internal.execute("INSERT INTO raw_fetches VALUES(?,?,?,?,?,?)", values)
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
            self.assert_parent_rejected(code, result)
            self.assertTrue(all(item["diagnostic_ok"] for item in result))
            fixture.internal.execute("UPDATE ingestion_steps SET started_at='malformed' WHERE id>100")
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
            self.assert_parent_rejected(code, result)
            self.assertFalse(any(item["diagnostic_ok"] for item in result))

    def test_first_and_final_windows_cannot_be_interchanged(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            fixture.internal.execute("UPDATE ingestion_runs SET scheduler_invocation=?", (FINAL,))
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
            self.assert_parent_rejected(code, result)
            fixture.internal.execute("UPDATE ingestion_runs SET scheduler_invocation=?", (FIRST,))
            self.to_final(fixture, since)
            fixture.internal.execute("UPDATE ingestion_runs SET scheduler_invocation=? WHERE id=3", (FIRST,))
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
            self.assert_parent_rejected(code, result)

    def test_one_nanosecond_outside_parent_or_activation_rejected(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            for start, finish in ((at(since, -1, 999999999), at(since, 30)),
                                  (since, at(since, 40, 1)),
                                  (since, at(since, -1, 999999999))):
                with self.subTest(start=start, finish=finish):
                    fixture.internal.execute("UPDATE ingestion_runs SET started_at=?,finished_at=?", (start, finish))
                    code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
                    self.assert_parent_rejected(code, result)

    def test_mkm_ledger_one_nanosecond_outside_step_is_red(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            if not isinstance(fixture, mkm.MkmAllRequestReleaseTests):
                continue
            stamp = at(since, 30, 1)
            changed = copy.deepcopy(fixture.manifest)
            changed["observed_at"] = stamp
            fixture.public.execute("UPDATE source_article_snapshots SET observed_at=?,manifest_json=?",
                                   (stamp, json.dumps(changed)))
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
            self.assert_parent_qualified(code, result)
            self.assertFalse(result[0]["diagnostic_ok"])
            self.assertIn("manifest is not from latest completed step window", result[0]["failures"])

    def test_wrong_fetch_parent_or_slug_remains_red(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            fixture.internal.execute("UPDATE raw_fetches SET scraper='foreign-handler'")
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since)
            self.assert_parent_qualified(code, result)
            self.assertFalse(any(item["diagnostic_ok"] for item in result))
            self.assertTrue(all(any("fetch" in f for f in item["failures"]) for item in result))

    def test_wrong_baseline_and_missing_windows_fail_closed(self):
        def wrong_baseline(observation):
            observation.baseline_run_id = 1
        def missing_windows(observation):
            observation.windows = {}
        for fixture, verifier, gate, slugs, since in self.fixtures():
            for transform in (wrong_baseline, missing_windows):
                code, result = self.run_synthetic(fixture, verifier, gate, slugs, since, transform=transform)
                self.assert_parent_rejected(code, result)

    def test_final_parent_must_be_after_stopped_post_snapshot_baseline(self):
        def final_baseline(observation):
            observation.windows["final"]["baseline_run_id"] = 3
        for fixture, verifier, gate, slugs, since in self.fixtures():
            self.to_final(fixture, since)
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since, transform=final_baseline)
            self.assert_parent_rejected(code, result)
            self.assertTrue(all(item["diagnostic_ok"] for item in result))

    def test_cutoff_cannot_be_before_the_consumed_parent(self):
        def early_cutoff(observation):
            observation.windows["first"]["cutoff_utc"] = observation.since
        for fixture, verifier, gate, slugs, since in self.fixtures():
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since, transform=early_cutoff)
            self.assert_parent_rejected(code, result)

    def test_context_exit_identity_mismatch_invalidates_all_results(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since,
                                             exit_error="synthetic final live activation mismatch")
            self.assertEqual(code, 2)
            self.assert_unverified(code, result)
            self.assertFalse(any("parent_diagnostic" in item or "scheduler_parent" in item
                                 for item in result))

    def test_since_must_match_protected_context_not_caller_value(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            code, result = self.run_synthetic(fixture, verifier, gate, slugs, since, caller_since=at(since, 1))
            self.assertEqual(code, 2)
            self.assert_unverified(code, result)

    def test_unintegrated_observation_provider_itself_fails_closed(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            args = SimpleNamespace(since=since, data_dir=fixture.directory, diagnostic_only=False)
            with self.subTest(script=Path(verifier.__file__).name):
                with mock.patch.object(gate, "connect", side_effect=AssertionError("unexpected DB access")), \
                     mock.patch.object(gate, "_check_observation", side_effect=AssertionError("unexpected check")):
                    with self.assertRaisesRegex(gate.ContextError, "shared observation API not integrated"):
                        gate._open_verified_observation(args)
                    output = io.StringIO()
                    with redirect_stdout(output):
                        code = gate.run_cli(args, slugs, verifier._check_data)
                self.assertEqual(code, 2)
                self.assert_unverified(code, rows(json.loads(output.getvalue())))

    def test_unintegrated_binding_cannot_open_any_db_or_service(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            for extra_env in ({}, {"RELEASE_COMMIT": "a" * 40, "RELEASE_TREE": "b" * 40,
                                  "RELEASE_ROLLOUT_MANIFEST": str(fixture.directory / "manifest.json"),
                                  "RELEASE_SHORT": "aaaaaaa", "RELEASE_SERVER_SHA256": "c" * 64,
                                  "RELEASE_QUERY_WORKER_SHA256": "d" * 64}):
                process = subprocess.run([sys.executable, "-c", CLI, verifier.__file__,
                                          str(fixture.directory), since, "release"],
                                         env={"PYTHONDONTWRITEBYTECODE": "1", **extra_env},
                                         capture_output=True, text=True)
                self.assertEqual(process.returncode, 2, process.stderr)
                result = rows(json.loads(process.stdout))
                self.assert_unverified(process.returncode, result)
                self.assertTrue(all(any("shared observation API not integrated" in f
                                        for f in item["failures"]) for item in result))

    def test_explicit_diagnostics_remain_usable_but_never_release_green(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            process = subprocess.run([sys.executable, "-c", CLI, verifier.__file__,
                                      str(fixture.directory), since, "diagnostic"],
                                     env={"PYTHONDONTWRITEBYTECODE": "1"}, capture_output=True, text=True)
            self.assertEqual(process.returncode, 0, process.stderr)
            for item in rows(json.loads(process.stdout)):
                self.assertTrue(item["diagnostic_ok"])
                self.assertFalse(item["ok"])
                self.assertFalse(item["scheduler_verified"])
                self.assertEqual(item["mode"], "diagnostic_only")
            result = verifier.verify(fixture.public, fixture.internal, since)
            self.assertTrue(all(item["diagnostic_ok"] for item in rows(result)))
            self.assertFalse(any(item["ok"] or item["scheduler_verified"] for item in rows(result)))
            self.assertTrue(all(item["mode"] == "diagnostic_only" for item in rows(result)))

    def test_readonly_connection_cannot_be_made_writable_or_create_db(self):
        for fixture, verifier, gate, slugs, since in self.fixtures():
            path = fixture.directory / "internal.db"
            before = path.read_bytes()
            with closing(gate.connect(path)) as db:
                self.assertEqual(db.execute("PRAGMA query_only").fetchone()[0], 1)
                db.execute("PRAGMA query_only=OFF")
                with self.assertRaises(sqlite3.OperationalError):
                    db.execute("DELETE FROM ingestion_runs")
            self.assertEqual(path.read_bytes(), before)
            missing = fixture.directory / "missing.db"
            with self.assertRaises(sqlite3.OperationalError):
                gate.connect(missing)
            self.assertFalse(missing.exists())

    def test_exact_ns_parser_supports_utc_only_and_rejects_malformed(self):
        gate = handlers.VERIFIER._gate()
        self.assertEqual(gate.ns("2026-10-09T20:00:00.000000001Z") - gate.ns(handlers.SINCE), 1)
        self.assertEqual(gate.ns(handlers.SINCE), gate.ns("2026-10-09T20:00:00.000000000+00:00"))
        for value in (None, "2026-10-09", "2026-02-30T00:00:00Z", "2026-10-09T20:00:00+01:00",
                      "2026-10-09T20:00:00.0000000001Z", "2026-10-09T20:00:00.１Z",
                      "2026-10-09T20:00:00.١Z", "２０２６-10-09T20:00:00Z"):
            with self.subTest(value=value), self.assertRaises(gate.ContextError):
                gate.ns(value)


# Execute the actual standalone copies as well as an audited import/entrypoint.
# Neither an absent sibling nor executable hostile sibling is trusted for release.
AUDITED_COPY = r"""
import importlib.util, runpy, sys
script, directory, mode = sys.argv[1:]
def guard(event, args):
    if event == 'open' and 'scheduler_gate_context.' in str(args[0]):
        raise AssertionError('helper acquisition forbidden')
    if event == 'sqlite3.connect' or event == 'subprocess.Popen' or event.startswith('socket.'):
        raise AssertionError('database/process/network access forbidden')
sys.addaudithook(guard)
if mode == 'import':
    spec = importlib.util.spec_from_file_location('copied_verifier', script)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
else:
    sys.argv = [script, '--since', '2026-01-01T00:00:00Z', '--data-dir', directory]
    runpy.run_path(script, run_name='__main__')
"""


class StandaloneReleaseRejectionTests(unittest.TestCase):
    def test_release_and_import_never_acquire_copied_sibling(self):
        for _, verifier, _ in CASES:
            for sibling in ("absent", "marker"):
                with self.subTest(script=Path(verifier.__file__).name, sibling=sibling):
                    with tempfile.TemporaryDirectory(dir="/tmp/opencode") as directory:
                        directory = Path(directory)
                        script = directory / Path(verifier.__file__).name
                        shutil.copyfile(verifier.__file__, script)
                        marker = directory / "helper-ran"
                        if sibling == "marker":
                            (directory / "scheduler_gate_context.py").write_text(
                                "from pathlib import Path\n"
                                f"Path({str(marker)!r}).write_text('executed')\n")
                        args = ["--since", "2026-01-01T00:00:00Z", "--data-dir", str(directory)]
                        commands = (
                            ([sys.executable, str(script), *args], 2),
                            ([sys.executable, "-c", AUDITED_COPY, str(script), str(directory), "entry"], 2),
                            ([sys.executable, "-c", AUDITED_COPY, str(script), str(directory), "import"], 0),
                        )
                        for command, expected in commands:
                            run = subprocess.run(command, env={"PYTHONDONTWRITEBYTECODE": "1"},
                                                 capture_output=True, text=True)
                            self.assertFalse(marker.exists(), "untrusted helper executed")
                            self.assertEqual(run.returncode, expected, run.stderr)
                            if expected == 2:
                                self.assertLess(len(run.stdout), 8192)
                                self.assertNotIn(str(directory), run.stdout)
                                for item in rows(json.loads(run.stdout)):
                                    self.assertFalse(item["ok"], item)
                                    self.assertFalse(item["scheduler_verified"], item)
                                    self.assertEqual(item["mode"], "release")
                                    self.assertTrue(item["failures"], item)
                            else:
                                self.assertEqual(run.stdout, "")


if __name__ == "__main__":
    unittest.main()
