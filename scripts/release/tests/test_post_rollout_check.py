"""Test the disabled CLI separately from archived synthetic v2 assertions."""

import builtins
import contextlib
import copy
import hashlib
import importlib.util
import io
import json
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

if __package__:
    from . import _post_rollout_v2_fixture as historical
else:
    import _post_rollout_v2_fixture as historical


SCRIPT = Path(__file__).resolve().parents[1] / "post_rollout_check.py"
DISABLED_REASON = "release verification disabled: trusted bundle and sealed observations are not implemented"
SHORT = "abcd1234"
COMMIT = SHORT + "0" * 32
TREE = "e" * 40
STARTED = "2021-12-01T04:05:06.123456789+00:00"
FINISHED = "2021-12-01T04:05:07.123456789+00:00"
PROOF_CHECKED = "2021-12-01T04:05:08.123456789+00:00"
CAPTURED = "2021-12-01T04:05:09.123456789+00:00"
FIRST_INVOCATION = "1" * 32
FINAL_INVOCATION = "2" * 32
BASELINE = 3
SERVER_SHA = "a" * 64
WORKER_SHA = "b" * 64
PENDING = f"verify-pending-corrections-{SHORT}.py"
WAVE = f"verify-wave-e-postrollout-{SHORT}.py"
GENERIC_PENDING = "verify-pending-corrections.py"
HISTORICAL_WAVE = "verify-wave-e-postrollout-6b3da663.py"

# Install isolation before importing or running the plain copy of the script.
# Report attempted accesses even if the script catches the guard's exception.
RUN_GUARDED = """
import os, runpy, sys
from pathlib import Path

script, fixture_root = map(Path, sys.argv[1:3])
run_name = sys.argv[3]
forbidden = {'manifest.json', 'scheduler_provenance.py', 'rollout.py',
             'targets.json', 'geo.json', 'internal.db', 'public.db'}
attempts = []

def reject(message):
    attempts.append(message)
    raise AssertionError(message)

def guard(event, args):
    if event in ('sqlite3.connect', 'subprocess.Popen', 'os.system', 'os.exec', 'os.posix_spawn') \\
            or event.startswith('socket.'):
        reject('CLI attempted database, subprocess or network access: ' + event)
    if event == 'open' and isinstance(args[0], (str, bytes)):
        path = Path(os.path.abspath(os.fsdecode(args[0])))
        if path.name in forbidden or path.name.startswith('verify-') or (
                path != script and path.is_relative_to(fixture_root)):
            reject('CLI attempted to open release input, helper or gate: ' + str(path))

class GuardEnv(dict):
    def get(self, key, *args):
        if os.fsdecode(key).startswith('RELEASE_'):
            reject('CLI attempted to read release inputs')
        return super().get(key, *args)
    def __getitem__(self, key):
        if os.fsdecode(key).startswith('RELEASE_'):
            reject('CLI attempted to read release inputs')
        return super().__getitem__(key)
    def __contains__(self, key):
        if os.fsdecode(key).startswith('RELEASE_'):
            reject('CLI attempted to inspect release inputs')
        return super().__contains__(key)

os.environ = GuardEnv(os.environ)
if hasattr(os, 'environb'):
    os.environb = GuardEnv(os.environb)
sys.addaudithook(guard)
sys.argv = [str(script)]
try:
    runpy.run_path(str(script), run_name=run_name)
finally:
    if attempts:
        raise AssertionError(attempts)
"""


def copy_cli(base):
    script = base / "repo/scripts/release" / SCRIPT.name
    script.parent.mkdir(parents=True)
    shutil.copyfile(SCRIPT, script)
    return script


def run_guarded(script, cwd, *, settings=None, run_name="__main__"):
    return subprocess.run(
        [sys.executable, "-I", "-B", "-c", RUN_GUARDED, str(script), str(cwd.parent), run_name],
        env={} if settings is None else settings, cwd=cwd,
        capture_output=True, text=True, timeout=10,
    )


def assert_disabled_cli(case, proc):
    case.assertEqual(proc.returncode, 2, proc.stderr or proc.stdout)
    case.assertEqual(proc.stderr, "")
    result = json.loads(proc.stdout)
    case.assertEqual(set(result), {"checked_utc", "ok", "error"})
    case.assertRegex(result["checked_utc"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{9}\+00:00$")
    case.assertIs(result["ok"], False)
    case.assertEqual(result["error"], DISABLED_REASON)


class DisabledReleaseSafetyTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="disabled-post-check-", dir="/tmp/opencode")
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.cwd = self.base / "invocation"
        self.cwd.mkdir()
        self.script = copy_cli(self.base)

    def test_incomplete_release_protocol_blocks_before_any_database_or_gate(self):
        assert_disabled_cli(self, run_guarded(self.script, self.cwd))

    def test_no_adapter_or_replaced_binding_can_create_a_green_cli(self):
        spec = importlib.util.spec_from_file_location("disabled_post_check", self.script)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        defined = {name for name, value in vars(module).items()
                   if getattr(value, "__module__", None) == module.__name__}
        self.assertEqual(defined, {"InputError", "read_rollout_binding", "main"})
        for checked_ns in (0, object()):
            with self.subTest(checked_ns=checked_ns):
                with self.assertRaisesRegex(module.InputError, re.escape(DISABLED_REASON)):
                    module.read_rollout_binding(checked_ns)
        with (mock.patch.object(module, "read_rollout_binding", return_value=object()),
              contextlib.redirect_stdout(io.StringIO()) as output):
            self.assertEqual(module.main(), 2)
        result = json.loads(output.getvalue())
        self.assertIs(result["ok"], False)
        self.assertEqual(result["error"], DISABLED_REASON)

    def test_import_and_cli_do_not_open_or_execute_unapproved_helper(self):
        marker = self.cwd / "helper-ran"
        (self.script.parent / "scheduler_provenance.py").write_text(
            f"from pathlib import Path\nPath({str(marker)!r}).touch()\n")
        (self.cwd / "manifest.json").write_text("not JSON")
        settings = {"RELEASE_ROLLOUT_MANIFEST": "manifest.json"}
        imported = run_guarded(self.script, self.cwd, settings=settings, run_name="import_only")
        self.assertEqual(imported.returncode, 0, imported.stderr)
        self.assertEqual(imported.stdout, "")
        self.assertFalse(marker.exists())
        assert_disabled_cli(self, run_guarded(self.script, self.cwd, settings=settings))
        self.assertFalse(marker.exists())


class PinnedHistoricalHelperFixtureTests(unittest.TestCase):
    """The former exact-bytes regressions apply only to synthetic source files."""

    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="pinned-helper-fixture-", dir="/tmp/opencode")
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.helper = root / "scheduler_provenance.py"
        self.marker = root / "tamper-ran"
        self.replacement = f"from pathlib import Path\nPath({str(self.marker)!r}).touch()\n".encode()
        self.original = b"VALUE = 'pinned fixture bytes'\n"
        self.expected = hashlib.sha256(self.original).hexdigest()

    def test_digest_mismatch_and_replace_before_compile(self):
        self.helper.write_bytes(self.replacement)
        with self.assertRaisesRegex(historical.FixtureError, "digest mismatch"):
            historical.load_pinned_fixture_helper(self.helper, self.expected)
        self.assertFalse(self.marker.exists())
        self.helper.write_bytes(self.original)

        def replace_before_compile(source, filename, mode, **kwargs):
            self.helper.write_bytes(self.replacement)
            return builtins.compile(source, filename, mode, **kwargs)

        with mock.patch.object(historical, "compile", side_effect=replace_before_compile, create=True):
            loaded = historical.load_pinned_fixture_helper(self.helper, self.expected)
        self.assertEqual(loaded.VALUE, "pinned fixture bytes")
        self.assertFalse(self.marker.exists())

    def test_replace_during_hash_does_not_change_loaded_fixture_bytes(self):
        self.helper.write_bytes(self.original)
        with self.assertRaisesRegex(historical.FixtureError, "digest mismatch"):
            historical.load_pinned_fixture_helper(self.helper, "0" * 64)
        real_hash = hashlib.sha256

        def replace_during_hash(data=b""):
            self.helper.write_bytes(self.replacement)
            return real_hash(data)

        with mock.patch.object(historical.hashlib, "sha256", side_effect=replace_during_hash):
            loaded = historical.load_pinned_fixture_helper(self.helper, self.expected)
        self.assertEqual(loaded.VALUE, "pinned fixture bytes")
        self.assertFalse(self.marker.exists())


class HistoricalV2FixtureTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="post-check-v2-fixture-", dir="/tmp/opencode")
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.scripts = self.base / "repo/scripts"
        self.release_dir = self.scripts / "release"
        self.release_dir.mkdir(parents=True)
        trusted_bytes = (SCRIPT.parent / "scheduler_provenance.py").read_bytes()
        helper = self.release_dir / "scheduler_provenance.py"
        self.helper_sha = hashlib.sha256(trusted_bytes).hexdigest()
        helper.write_bytes(trusted_bytes)
        # The test pin is derived independently of anything in the manifest fixture.
        self.trusted_provenance = historical.load_pinned_fixture_helper(helper, self.helper_sha)
        self.checked_ns = self.trusted_provenance.parse_utc_instant_ns(
            "2026-12-01T00:00:00Z", "fixture checked_utc")
        rollout_bytes = b"synthetic rollout script, not executable\n"
        (self.release_dir / "rollout.py").write_bytes(rollout_bytes)
        self.rollout_sha = hashlib.sha256(rollout_bytes).hexdigest()
        self.cwd = self.base / "invocation"
        self.cwd.mkdir(mode=0o700)
        self.db = self.base / "public.db"
        self.manifest_dir = self.cwd / f"rollout-{SHORT}-20211201T040506123456789Z"
        self.manifest_dir.mkdir(mode=0o700)
        self.snapshot_dir = self.manifest_dir / "post-upgrade"
        self.snapshot_dir.mkdir(mode=0o700)
        self.snapshot_db = self.snapshot_dir / "internal.db"
        self.selected_run = {
            "id": BASELINE + 1, "started_at": STARTED, "finished_at": FINISHED,
            "status": "ok", "trigger_kind": "scheduler",
            "scheduler_invocation": FIRST_INVOCATION,
        }
        self.internal_meta, self.snapshot_doc = self.make_snapshot()
        self.snapshot_json_sha = self.write_snapshot_doc()
        self.manifest_path = self.manifest_dir / "manifest.json"
        self.manifest = self.make_manifest()
        self.write_manifest()
        (self.cwd / "targets.json").write_text('["fixture-trader"]')
        (self.cwd / "geo.json").write_text("[]")
        with contextlib.closing(sqlite3.connect(self.db)) as conn:
            conn.executescript("""
                CREATE TABLE traders (slug TEXT PRIMARY KEY, name TEXT, street TEXT,
                    postcode TEXT, phone TEXT, website TEXT, website_status TEXT,
                    status TEXT, lat REAL, lon REAL, dropoff_json TEXT, updated_at TEXT);
                INSERT INTO traders (slug) VALUES ('fixture-trader');
                CREATE TABLE materials (id INTEGER);
                CREATE TABLE prices (id INTEGER);
                CREATE TABLE current_prices (id INTEGER);
            """)
        self.settings = {
            "RELEASE_COMMIT": COMMIT,
            "RELEASE_TREE": TREE,
            "RELEASE_SHORT": SHORT,
            "RELEASE_SERVER_SHA256": SERVER_SHA,
            "RELEASE_QUERY_WORKER_SHA256": WORKER_SHA,
            "RELEASE_ROLLOUT_MANIFEST": f"{self.manifest_dir.name}/manifest.json",
            "RELEASE_TARGET_SLUGS": "targets.json",
            "RELEASE_GEO_SLUGS": "geo.json",
        }
        for name in (PENDING, WAVE, GENERIC_PENDING, HISTORICAL_WAVE):
            (self.scripts / name).write_bytes(b"inert candidate filename fixture\n")

    def make_snapshot(self):
        with contextlib.closing(sqlite3.connect(self.snapshot_db)) as conn:
            conn.execute(
                "CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT,"
                " finished_at TEXT, status TEXT, trigger_kind TEXT, scheduler_invocation TEXT)")
            conn.executemany(
                "INSERT INTO ingestion_runs VALUES (?,?,?,?,?,?)",
                [(BASELINE, "2021-11-30T00:00:00.000000000+00:00",
                  "2021-11-30T00:01:00.000000000+00:00", "ok", "unknown", None),
                 (BASELINE + 1, STARTED, FINISHED, "ok", "scheduler", FIRST_INVOCATION),
                 (BASELINE + 2, STARTED, FINISHED, "ok", "forced", None)])
            conn.commit()
        self.snapshot_db.chmod(0o600)
        meta = {"sha256": hashlib.sha256(self.snapshot_db.read_bytes()).hexdigest(),
                "size_bytes": self.snapshot_db.stat().st_size, "mode": "0o600",
                "counts": {}, "source": "synthetic fixture"}
        doc = {"captured_utc": CAPTURED, "service_state": "inactive",
               "database_backups": {"internal.db": meta},
               "username_key": {"present": True},
               "pairing": {"verified": True, "method": "synthetic",
                           "internal_db_sha256": meta["sha256"],
                           "username_key_sha256": "c" * 64,
                           "restore_together_only": True}}
        return meta, doc

    def write_snapshot_doc(self):
        path = self.snapshot_dir / "snapshot.json"
        path.write_text(json.dumps(self.snapshot_doc))
        path.chmod(0o600)
        return hashlib.sha256(path.read_bytes()).hexdigest()

    def refresh_snapshot_bindings(self):
        self.internal_meta.update(
            sha256=hashlib.sha256(self.snapshot_db.read_bytes()).hexdigest(),
            size_bytes=self.snapshot_db.stat().st_size)
        self.snapshot_doc["database_backups"]["internal.db"] = dict(self.internal_meta)
        self.snapshot_doc["pairing"]["internal_db_sha256"] = self.internal_meta["sha256"]
        self.snapshot_json_sha = self.write_snapshot_doc()
        self.manifest["post_upgrade"]["database_backups"]["internal.db"] = dict(self.internal_meta)
        self.manifest["post_upgrade"]["pairing"] = dict(self.snapshot_doc["pairing"])
        snap = self.manifest["scheduler_provenance"]["post_upgrade_snapshot"]
        snap["internal_db_sha256"] = self.internal_meta["sha256"]
        snap["internal_db_size_bytes"] = self.internal_meta["size_bytes"]
        snap["snapshot_json_sha256"] = self.snapshot_json_sha

    def activation(self, invocation, pid):
        return {"invocation_id": invocation, "main_pid": pid, "n_restarts": 0,
                "exec_main_start_timestamp_monotonic": 1000 + pid,
                "proc_starttime_ticks": 2000 + pid,
                "exe_path": "/synthetic/bin/server",
                "exe_sha256": SERVER_SHA, "exe_dev": 10, "exe_ino": 20 + pid,
                "cwd": "/synthetic/working-directory", "data_dir": "/synthetic/data",
                "checked_utc": ("2021-12-01T04:05:06.500000000+00:00"
                                if invocation == FIRST_INVOCATION else
                                "2021-12-01T04:05:10.000000000+00:00")}

    def make_manifest(self):
        return {
            "manifest_schema_version": 2,
            "release_source_commit": COMMIT,
            "release_source_tree": TREE,
            "status": "verified_maintenance_retained",
            "candidate_started_utc": STARTED,
            "approval_binding": {
                "candidate_commit": COMMIT,
                "candidate_tree": TREE,
                "binary_sha256": {"server": SERVER_SHA, "query_worker": WORKER_SHA},
                "rollout_script_sha256": self.rollout_sha,
                "scheduler_provenance_sha256": self.helper_sha,
            },
            "scheduler_run": dict(self.selected_run),
            "post_upgrade": {
                "captured_utc": CAPTURED, "service_state": "inactive",
                "database_backups": {"internal.db": dict(self.internal_meta)},
                "username_key": {"present": True},
                "pairing": dict(self.snapshot_doc["pairing"]),
            },
            "scheduler_provenance": {
                "schema_version": 2,
                "candidate_started_utc": STARTED,
                "baseline_run_id": BASELINE,
                "checked_utc": PROOF_CHECKED,
                "selected_run": dict(self.selected_run),
                "first_activation": self.activation(FIRST_INVOCATION, 101),
                "final_activation": self.activation(FINAL_INVOCATION, 202),
                "first_start_n_restarts_before": 0,
                "final_start_n_restarts_before": 0,
                "post_upgrade_snapshot": {
                    "internal_db_path": "post-upgrade/internal.db",
                    "internal_db_sha256": self.internal_meta["sha256"],
                    "internal_db_size_bytes": self.internal_meta["size_bytes"],
                    "snapshot_json_path": "post-upgrade/snapshot.json",
                    "snapshot_json_sha256": self.snapshot_json_sha,
                    "captured_utc": CAPTURED,
                    "selected_run_verified_from_snapshot": True,
                },
            },
        }

    def write_manifest(self, manifest=None):
        self.manifest_path.write_text(json.dumps(self.manifest if manifest is None else manifest))
        self.manifest_path.chmod(0o600)

    def inspect_manifest(self):
        return historical.inspect_manifest_fixture(
            settings=self.settings, fixture_dir=self.cwd, script_dir=self.release_dir,
            checked_ns=self.checked_ns, trusted_provenance=self.trusted_provenance)

    def assert_manifest_rejected(self, phrase, *, rereads_snapshot=False):
        # An archival preflight/hash rejection should not touch even fixture SQLite.
        guard = (contextlib.nullcontext() if rereads_snapshot else mock.patch.object(
            sqlite3, "connect", side_effect=AssertionError("invalid fixture reached SQLite")))
        with guard, self.assertRaisesRegex(historical.FixtureError, re.escape(phrase)):
            self.inspect_manifest()

    def test_cli_rejects_even_complete_historical_inputs_without_inspection(self):
        self.inspect_manifest()  # Confirm the fixture is readable before trying the CLI.
        script = self.release_dir / SCRIPT.name
        shutil.copyfile(SCRIPT, script)
        assert_disabled_cli(self, run_guarded(script, self.cwd, settings=self.settings))

    def test_missing_manifest_or_candidate_pin(self):
        for field in ("RELEASE_ROLLOUT_MANIFEST", "RELEASE_COMMIT", "RELEASE_TREE", "RELEASE_SHORT",
                      "RELEASE_SERVER_SHA256", "RELEASE_QUERY_WORKER_SHA256"):
            with self.subTest(field=field):
                value = self.settings.pop(field)
                try:
                    self.assert_manifest_rejected(field)
                finally:
                    self.settings[field] = value

    def test_unreadable_or_malformed_manifest(self):
        self.manifest_path.unlink()
        self.assert_manifest_rejected("RELEASE_ROLLOUT_MANIFEST")
        conflicting_status = '{"status":"failed_maintenance_retained",' + json.dumps(self.manifest)[1:]
        for content in ("{", "[]", conflicting_status):
            with self.subTest(content=content[:60]):
                self.manifest_path.write_text(content)
                self.manifest_path.chmod(0o600)
                self.assert_manifest_rejected("RELEASE_ROLLOUT_MANIFEST")

    def test_invalid_rollout_result(self):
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
                self.write_manifest(manifest)
                self.assert_manifest_rejected(field)

    def test_short_must_be_a_candidate_commit_prefix(self):
        for short in ("12345678", "abcd12", SHORT.upper()):
            with self.subTest(short=short):
                self.settings["RELEASE_SHORT"] = short
                self.assert_manifest_rejected("RELEASE_SHORT")

    def test_invalid_slug_fixtures(self):
        for field in ("RELEASE_TARGET_SLUGS", "RELEASE_GEO_SLUGS"):
            files = self.settings | {field: "invalid-slugs.json"}
            bad = self.cwd / files[field]
            for content in (None, '{}', '[null]', '["Not a slug"]', ''):
                with self.subTest(field=field, content=content):
                    if content is None:
                        del files[field]
                    else:
                        files[field] = bad.name
                        bad.write_text(content)
                    with self.assertRaisesRegex(historical.FixtureError, field):
                        historical.read_slug_fixture(field, settings=files, fixture_dir=self.cwd)

    def test_generic_pending_cannot_substitute_for_candidate_pin_fixture(self):
        historical.require_candidate_file_fixtures(self.scripts, SHORT)
        pin = self.scripts / PENDING
        pin.unlink()
        with self.assertRaisesRegex(historical.FixtureError, re.escape(PENDING)):
            historical.require_candidate_file_fixtures(self.scripts, SHORT)
        pin.symlink_to(GENERIC_PENDING)
        with self.assertRaisesRegex(historical.FixtureError, re.escape(PENDING)):
            historical.require_candidate_file_fixtures(self.scripts, SHORT)

    def test_historical_wave_cannot_substitute_for_missing_candidate_fixture(self):
        self.assertTrue((self.scripts / HISTORICAL_WAVE).is_file())
        (self.scripts / WAVE).unlink()
        with self.assertRaisesRegex(historical.FixtureError, re.escape(WAVE)):
            historical.require_candidate_file_fixtures(self.scripts, SHORT)

    def test_archived_pending_inputs_preserve_candidate_start_verbatim(self):
        for since in (STARTED, "2021-12-01T04:05:06Z"):
            with self.subTest(since=since):
                self.manifest["candidate_started_utc"] = since
                self.manifest["scheduler_provenance"]["candidate_started_utc"] = since
                self.write_manifest()
                record, proof = self.inspect_manifest()
                # Historical input mapping only: no argv, script path or executable.
                pending_input = {
                    "since": since,
                    "since_source": "RELEASE_ROLLOUT_MANIFEST.candidate_started_utc",
                    "baseline_run_id": BASELINE,
                    "allowed_scheduler_invocations": [FIRST_INVOCATION, FINAL_INVOCATION],
                }
                source_setting, source_field = pending_input["since_source"].split(".")
                self.assertEqual(record["manifest_path"], str(self.cwd / self.settings[source_setting]))
                self.assertEqual(record[source_field], pending_input["since"])
                self.assertEqual(record["baseline_run_id"], pending_input["baseline_run_id"])
                self.assertEqual(record["allowed_scheduler_invocations"],
                                 pending_input["allowed_scheduler_invocations"])
                self.assertEqual(record, {
                    "manifest_path": str(self.manifest_path),
                    "manifest_sha256": hashlib.sha256(self.manifest_path.read_bytes()).hexdigest(),
                    "status": "verified_maintenance_retained",
                    "release_source_commit": COMMIT,
                    "release_source_tree": TREE,
                    "release_short": SHORT,
                    "candidate_started_utc": since,
                    "baseline_run_id": BASELINE,
                    "scheduler_checked_utc": PROOF_CHECKED,
                    "scheduler_run": self.selected_run,
                    "first_invocation_id": FIRST_INVOCATION,
                    "final_invocation_id": FINAL_INVOCATION,
                    "allowed_scheduler_invocations": [FIRST_INVOCATION, FINAL_INVOCATION],
                    "post_upgrade_snapshot_sha256": self.internal_meta["sha256"],
                    "post_upgrade_snapshot_captured_utc": CAPTURED,
                    "server_binary_sha256": SERVER_SHA,
                    "query_worker_binary_sha256": WORKER_SHA,
                })
                self.assertEqual(proof["selected_run"], self.selected_run)
                for name, expected in (("RELEASE_TARGET_SLUGS", ["fixture-trader"]),
                                       ("RELEASE_GEO_SLUGS", [])):
                    self.assertEqual(historical.read_slug_fixture(
                        name, settings=self.settings, fixture_dir=self.cwd), expected)

    def test_missing_or_old_scheduler_proof(self):
        for name, mutate in (
            ("missing proof", lambda m: m.pop("scheduler_provenance")),
            ("old proof", lambda m: m["scheduler_provenance"].update(schema_version=1)),
            ("missing manifest version", lambda m: m.pop("manifest_schema_version")),
            ("missing selected row", lambda m: m["scheduler_provenance"].pop("selected_run")),
        ):
            with self.subTest(name=name):
                manifest = copy.deepcopy(self.manifest)
                mutate(manifest)
                self.write_manifest(manifest)
                self.assert_manifest_rejected("scheduler_provenance")

    def test_wrong_or_forged_invocation_and_activation(self):
        for path, replacement, phrase in (
            (("selected_run", "scheduler_invocation"), "9" * 32, "scheduler invocation mismatch"),
            (("first_activation", "exe_sha256"), "d" * 64, "executable digest mismatch"),
            (("final_activation", "invocation_id"), FIRST_INVOCATION, "must differ from the first activation"),
            (("baseline_run_id",), BASELINE + 1, "not after the stopped baseline"),
            (("first_start_n_restarts_before",), 1, "captured activation restart counter"),
        ):
            with self.subTest(path=path):
                manifest = copy.deepcopy(self.manifest)
                node = manifest["scheduler_provenance"]
                for key in path[:-1]:
                    node = node[key]
                node[path[-1]] = replacement
                if path[0] == "selected_run":
                    manifest["scheduler_run"][path[-1]] = replacement
                self.write_manifest(manifest)
                self.assert_manifest_rejected(phrase)

    def test_binary_and_script_pin_mismatches(self):
        for path, phrase in (
            (("binary_sha256", "server"), "RELEASE_SERVER_SHA256"),
            (("binary_sha256", "query_worker"), "RELEASE_QUERY_WORKER_SHA256"),
            (("rollout_script_sha256",), "rollout_script_sha256"),
            (("scheduler_provenance_sha256",), "scheduler_provenance_sha256"),
        ):
            with self.subTest(path=path):
                manifest = copy.deepcopy(self.manifest)
                node = manifest["approval_binding"]
                for key in path[:-1]:
                    node = node[key]
                node[path[-1]] = "0" * 64
                self.write_manifest(manifest)
                self.assert_manifest_rejected(phrase)

    def test_manifest_and_snapshot_protections(self):
        for path, permissions, phrase in (
            (self.manifest_path, 0o644, "mode 0600"),
            (self.manifest_dir, 0o755, "mode 0700"),
            (self.snapshot_dir, 0o755, "mode 0700"),
            (self.snapshot_db, 0o644, "mode 0600"),
        ):
            with self.subTest(path=path):
                before = path.stat().st_mode & 0o777
                path.chmod(permissions)
                try:
                    self.assert_manifest_rejected(phrase)
                finally:
                    path.chmod(before)

    def test_snapshot_hash_or_bound_row_mismatch(self):
        original_bytes = self.snapshot_db.read_bytes()
        self.snapshot_db.write_bytes(original_bytes + b"tamper")
        try:
            self.assert_manifest_rejected("hash does not match the bound snapshot")
        finally:
            self.snapshot_db.write_bytes(original_bytes)
        with contextlib.closing(sqlite3.connect(self.snapshot_db)) as conn:
            conn.execute("UPDATE ingestion_runs SET status='partial' WHERE id=?", (BASELINE + 1,))
            conn.commit()
        self.refresh_snapshot_bindings()
        self.write_manifest()
        self.assert_manifest_rejected("does not match the bound proof", rereads_snapshot=True)

    def test_snapshot_json_hash_and_bound_pairing(self):
        self.snapshot_doc["pairing"]["verified"] = False
        digest = self.write_snapshot_doc()
        self.assert_manifest_rejected("snapshot.json hash does not match the bound snapshot")
        self.manifest["scheduler_provenance"]["post_upgrade_snapshot"]["snapshot_json_sha256"] = digest
        self.write_manifest()
        self.assert_manifest_rejected("snapshot.json does not match the manifest snapshot binding")

    def test_sqlite_fixture_reads_are_read_only(self):
        before = {path: path.read_bytes() for path in (self.snapshot_db, self.db)}
        uris = [path.as_uri() + "?mode=ro" for path in before]
        opened = []
        statements = {uri: [] for uri in uris}
        real_connect = sqlite3.connect

        def fixture_connect(database, *args, **kwargs):
            self.assertIn(database, uris, "only the synthetic databases may be opened")
            self.assertIs(kwargs.get("uri"), True)
            opened.append(database)
            conn = real_connect(database, *args, **kwargs)
            conn.set_trace_callback(lambda sql: statements[database].append(sql.upper().replace(" ", "")))
            return conn

        with mock.patch.object(sqlite3, "connect", side_effect=fixture_connect):
            record, proof = self.inspect_manifest()
            summary = historical.read_public_fixture(self.db, ["fixture-trader"], [])
        self.assertEqual(record["scheduler_run"], self.selected_run)
        self.assertEqual(proof["selected_run"], self.selected_run)
        self.assertEqual(summary["counts"]["traders"], 1)
        self.assertEqual(summary["target_rows"]["fixture-trader"]["slug"], "fixture-trader")
        self.assertTrue(summary["geo_cleared_ok"])
        self.assertEqual(opened, uris)
        for sql in statements.values():
            self.assertEqual(sql[0], "PRAGMAQUERY_ONLY=ON")
            self.assertEqual(sql.count("PRAGMAQUERY_ONLY=ON"), 1)
            self.assertTrue(any(statement.startswith("SELECT") for statement in sql))
        with historical.open_readonly_fixture_db(self.db) as conn:
            self.assertEqual(conn.execute("PRAGMA query_only").fetchone()[0], 1)
            with self.assertRaises(sqlite3.OperationalError):
                conn.execute("UPDATE traders SET name='not allowed'")
        for path, initial in before.items():
            self.assertEqual(path.read_bytes(), initial)


class ArchivedGateDiagnosticTests(unittest.TestCase):
    def test_nonzero_exit_cannot_be_overridden_by_ok_payload(self):
        for name in (PENDING, WAVE):
            with self.subTest(name=name):
                result = historical.parse_archived_gate_diagnostic(
                    exit_code=7, stdout='{"ok": true}', stderr="")
                self.assertIs(result["diagnostic_ok"], False)
                self.assertEqual(result["exit_code"], 7)

    def test_diagnostic_requires_zero_exit_boolean_ok_and_empty_failures(self):
        cases = (
            (0, '{"ok": true}', True),
            (0, '{"ok": true, "failures": [], "checked_count": 4}', True),
            (0, '{"ok": true, "failures": [1,2,3], "checked_count": 4}', False),
            (7, '{"ok": true}', False),
            (0, '{"ok": false}', False),
            (0, '{"ok": 1}', False),
            (0, '{"ok": false, "ok": true}', False),
            (0, '[]', False),
            (0, '{"ok": true, "failures": "bad"}', False),
            (0, '{"ok": true, "failures": null}', False),
            (0, '{', False),
        )
        for exit_code, stdout, expected in cases:
            with self.subTest(exit_code=exit_code, stdout=stdout):
                result = historical.parse_archived_gate_diagnostic(
                    exit_code=exit_code, stdout=stdout, stderr="stderr")
                self.assertIs(result["diagnostic_ok"], expected)
                self.assertEqual(result["exit_code"], exit_code)
                self.assertNotIn("ok", result, "an archived diagnostic is not a release verdict")

    def test_archived_diagnostic_keeps_bounded_failure_details(self):
        result = historical.parse_archived_gate_diagnostic(
            exit_code=0, stdout=json.dumps({"ok": True, "failures": list(range(20)),
                                            "checked_count": 20, "scalar_checks": {"fixture": True}}),
            stderr="")
        self.assertIs(result["diagnostic_ok"], False)
        self.assertEqual(result["failures"], list(range(10)))
        self.assertEqual(result["checked_count"], 20)
        self.assertEqual(result["scalar_checks"], {"fixture": True})
        result = historical.parse_archived_gate_diagnostic(
            exit_code=0, stdout="x" * 700, stderr="y" * 700)
        self.assertIs(result["diagnostic_ok"], False)
        self.assertEqual(result["stdout"], "x" * 500)
        self.assertEqual(result["stderr"], "y" * 500)
