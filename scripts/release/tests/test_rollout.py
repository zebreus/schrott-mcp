"""Synthetic cutover tests: every filesystem/HTTP/service target is injected."""

import contextlib
import hashlib
import hmac
import importlib.util
import io
import json
import os
import sqlite3
import stat
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "rollout.py"
SPEC = importlib.util.spec_from_file_location("synthetic_release_rollout", SCRIPT)
rollout = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = rollout
SPEC.loader.exec_module(rollout)
SECRET = "original.user@example.invalid; secret-session-token; quietdraftcontact; backupflags"
KEY_BYTES = b"synthetic-private-key-32-bytes!!"
assert len(KEY_BYTES) == 32


def mode(path):
    return stat.S_IMODE(path.stat().st_mode)


class RolloutTests(unittest.TestCase):
    def setUp(self):
        # Exercise the machinery with a distinct synthetic candidate; f7 is
        # incompatible even if an operator supplies a fresh matching approval.
        for name, value in (("COMMIT", "a" * 40), ("TREE", "b" * 40),
                            ("SHORT", "aaaaaaaa")):
            patcher = mock.patch.object(rollout, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        # Never use /tmp for build/test artifacts or touch real deployment paths.
        temp_root = SCRIPT.parents[2] / "target/tmp"
        temp_root.mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(prefix="rollout-unit-", dir=temp_root)
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        root = self.base / "repo"
        probe = root / "target/predeploy-aaaaaaaa"
        prod, bins = self.base / "prod", self.base / "bin"
        for path in (probe / "build/release", prod, bins):
            path.mkdir(parents=True)
        script_copy = root / "rollout.py"
        script_copy.write_bytes(SCRIPT.read_bytes())
        helper_copy = root / "scheduler_provenance.py"
        helper_copy.write_bytes((SCRIPT.parent / "scheduler_provenance.py").read_bytes())
        self.cfg = rollout.Config(
            root=root, probe=probe, prod=prod, bin_dir=bins,
            backup_root=self.base / "backups", maintenance=self.base / "maintenance",
            lock=self.base / "release.lock", approval=self.base / "approval.json",
            targets_file=self.base / "targets.json", script=script_copy)
        self.targets = [f"effective-slug-{n}" for n in range(72)]
        self.cfg.targets_file.write_text(json.dumps(self.targets))
        for label, name in rollout.BINARIES.items():
            self.cfg.binary(label).write_text("exact reviewed candidate " + label)
            (bins / name).write_text("old installed binary " + label)
            (bins / name).chmod(0o755)
        self.cfg.tests_log.write_text(
            "command: cargo test --workspace --locked --offline\n"
            f"cwd: {probe / 'src'}\ntarget_dir: {probe / 'build'}\n"
            "test result: ok. 975 passed; 0 failed; 24 ignored; 0 measured;\nexit_code: 0\n")
        (probe / "fmt-check.log").write_text("")
        self.manifest = {
            "repository_head": rollout.COMMIT, "repository_tree": rollout.TREE,
            "build_binding": {
                "binary_sha256": {label: rollout.sha256(self.cfg.binary(label))
                                  for label in rollout.BINARIES},
                "tree_binding": {"identical_to_commit": True, "commit": rollout.COMMIT,
                                 "mismatched_or_missing": []},
                "format_check": {"exit_code": 0, "passed": True,
                                 "log": str((probe / "fmt-check.log").relative_to(root)),
                                 "log_sha256": rollout.sha256(probe / "fmt-check.log")},
                "workspace_tests": {
                    "log": str(self.cfg.tests_log.relative_to(root)),
                    "log_sha256": rollout.sha256(self.cfg.tests_log),
                    "summary": rollout.test_summary(self.cfg.tests_log)}},
            "first_boot": {"seed_rows_written": 3945},
            "second_boot": {"seed_rows_written": 0},
            "effective_delta": {"all_changes_explained_by_seed": True,
                                "changed_trader_count": 72,
                                "changed_rows": [{"slug": slug} for slug in self.targets]},
            "clear_directive_check": {"all_clears_applied": True},
            "query_worker": {"all_targets_read": True},
            "production_integrity": {"production_untouched": True},
        }
        self.save_manifest()
        self.approve()
        self.cfg.maintenance.write_text(rollout.COMMIT + "\n")
        self.cfg.maintenance.chmod(0o600)
        conn = sqlite3.connect(prod / "public.db")
        conn.execute("CREATE TABLE traders (slug TEXT PRIMARY KEY, lat REAL, lon REAL, dropoff_json TEXT)")
        conn.executemany("INSERT INTO traders VALUES (?, 52, 13, ?)",
                         [(slug, '{"allowed":true}') for slug in self.targets])
        for table in ("materials", "prices", "current_prices", "trader_materials"):
            conn.execute(f"CREATE TABLE {table} (id INTEGER)")
        conn.commit()
        conn.close()
        conn = sqlite3.connect(prod / "internal.db")
        conn.executescript(
            "CREATE TABLE users (id INTEGER PRIMARY KEY, username TEXT);"
            "CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT, "
            "finished_at TEXT, status TEXT, detail TEXT, "
            "trigger_kind TEXT NOT NULL DEFAULT 'unknown', scheduler_invocation TEXT);")
        conn.execute("INSERT INTO users VALUES (1, ?)", (SECRET,))
        conn.commit()
        conn.close()
        for path in prod.iterdir():
            path.chmod(0o644)
        self.state = "active"
        self.events = []
        self.generate_key = True
        self.schedule_run = True
        self.schedule_trigger = "scheduler"
        self.schedule_invocation_value = "default"  # Trigger-appropriate default otherwise.
        self.schedule_status = "ok"
        self.activation = 0
        self.current_invocation = "a" * 32
        self.bad_pair = False
        self.zip_body = self.make_zip()
        # Non-root CI can test ownership rules against its own fixture UID.
        # Production still hard-codes ROOT_UID=0; there is no CLI/env override.
        for patcher in (mock.patch.object(rollout, "ROOT_UID", os.getuid()),
                        mock.patch.object(rollout, "systemctl", side_effect=self.systemctl),
                        mock.patch.object(rollout, "http_get", side_effect=self.http_get),
                        mock.patch.object(rollout, "read_process_identity",
                                          side_effect=self.process_identity),
                        mock.patch.object(rollout.time, "sleep", return_value=None)):
            patcher.start()
            self.addCleanup(patcher.stop)
        # Direct primitive tests inject only the already verified fixture helper.
        fixture_helper = rollout._load_scheduler_provenance(
            helper_copy, self.approval["scheduler_provenance_sha256"])
        patcher = mock.patch.object(rollout, "provenance", fixture_helper)
        patcher.start()
        self.addCleanup(patcher.stop)

    def save_manifest(self):
        self.cfg.probe_manifest.write_text(json.dumps(self.manifest))

    def approve(self):
        self.approval = {
            "schema_version": 1, "approved": True,
            "candidate_commit": rollout.COMMIT, "candidate_tree": rollout.TREE,
            "probe_manifest_sha256": rollout.sha256(self.cfg.probe_manifest),
            "binary_sha256": {label: rollout.sha256(self.cfg.binary(label))
                              for label in rollout.BINARIES},
            "rollout_script_sha256": rollout.sha256(self.cfg.script),
            "scheduler_provenance_sha256": rollout.sha256(
                self.cfg.script.parent / "scheduler_provenance.py"),
            "workspace_tests_log_sha256": rollout.sha256(self.cfg.tests_log),
            "target_slugs_sha256": rollout.sha256(self.cfg.targets_file),
        }
        self.save_approval()

    def save_approval(self):
        self.cfg.approval.write_text(json.dumps(self.approval))
        self.cfg.approval.chmod(0o600)

    def process_identity(self, pid, data_dir):
        exe = self.cfg.bin_dir / rollout.BINARIES["server"]
        info = exe.stat()
        return {"exe_path": str(exe.resolve()), "exe_sha256": rollout.sha256(exe),
                "exe_dev": info.st_dev, "exe_ino": info.st_ino,
                "cwd": "/synthetic-cwd-not-the-data-dir",
                "data_dir": str(Path(data_dir).resolve()),
                "proc_starttime_ticks": pid}

    def systemctl(self, *args, **kwargs):
        self.events.append(("service", args[0]))
        if args[0] == "is-active":
            return self.state
        if args[0] == "show":
            if args[2] == "KillMode":
                return "control-group"
            if args[2] == "InvocationID":
                return self.current_invocation if self.state == "active" else ""
            if args[2] == "MainPID":
                return str(4200 + self.activation) if self.state == "active" else "0"
            if args[2] == "ControlPID":
                return "0"
            if args[2] == "NRestarts":
                return "0"
            if args[2] == "ExecMainStartTimestampMonotonic":
                return str(9000 + self.activation)
            return "synthetic initial timestamp"
        if args[0] == "stop":
            self.state = "inactive"
            return ""
        if args[0] == "start":
            self.activation += 1
            self.current_invocation = f"{self.activation:032x}"
            self.assertEqual(self.state, "inactive")
            self.assertEqual(mode(self.cfg.prod / "internal.db"), 0o600)
            self.state = "active"
            # Simulate application startup ONLY on synthetic private fixture DBs.
            if self.generate_key and not (self.cfg.prod / rollout.KEY).exists():
                (self.cfg.prod / rollout.KEY).write_bytes(KEY_BYTES)
                (self.cfg.prod / rollout.KEY).chmod(0o600)
            key = ((self.cfg.prod / rollout.KEY).read_bytes()
                   if (self.cfg.prod / rollout.KEY).exists() else KEY_BYTES)
            check = "u1_" + hmac.new(
                key, b"schrottindex.username.v1\0\0installation-key-check", hashlib.sha256).hexdigest()
            conn = sqlite3.connect(self.cfg.prod / "internal.db")
            conn.execute("CREATE TABLE IF NOT EXISTS account_privacy_state "
                         "(id INTEGER PRIMARY KEY, key_check TEXT)")
            conn.execute("INSERT OR REPLACE INTO account_privacy_state VALUES (1, ?)",
                         ("wrong pairing" if self.bad_pair else check,))
            if self.schedule_run:
                if self.schedule_invocation_value != "default":
                    invocation = self.schedule_invocation_value
                elif self.schedule_trigger == "scheduler":
                    invocation = self.current_invocation
                else:
                    invocation = None
                conn.execute(
                    "INSERT INTO ingestion_runs(started_at, finished_at, status, detail, "
                    "trigger_kind, scheduler_invocation) VALUES (?, ?, ?, ?, ?, ?)",
                    (rollout.now(), rollout.now(), self.schedule_status, SECRET,
                     self.schedule_trigger, invocation))
            conn.commit()
            conn.close()
            return ""
        self.fail("unexpected mocked systemctl invocation")

    def http_get(self, url):
        self.events.append(("http", url))
        if url.startswith(rollout.PUBLIC_ORIGIN):
            return 503, {}, b"externally prepared maintenance"
        if url.endswith("/health"):
            return 200, {}, b'{"ok":true,"service":"schrott-mcp"}'
        if url.endswith(".zip"):
            return 200, {"Content-Type": "application/zip"}, self.zip_body
        return 200, {"Content-Type": "text/html; charset=utf-8"}, SECRET.encode()

    def make_zip(self):
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w") as archive:
            for name in ("plugin.json", "mcp.json", "openai-auth.json"):
                archive.writestr(name, "{}")
            for name in ("README.md", "skills/schrottindex/SKILL.md",
                         "skills/schrottindex/references/queries.sql"):
                archive.writestr(name, SECRET)
            archive.writestr("skills/schrottindex/references/schema.md", "CREATE TABLE traders")
        return out.getvalue()

    def run_rollout(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            result = rollout.main(self.cfg)
        return result, output.getvalue()

    def result_manifest(self):
        return json.loads(next(self.cfg.backup_root.glob("rollout-*/manifest.json")).read_text())

    def assert_frozen(self):
        self.assertEqual(self.cfg.maintenance.read_text(), rollout.COMMIT + "\n")

    def is_directory_fd(self, fd, path):
        opened = os.fstat(fd)
        if not stat.S_ISDIR(opened.st_mode) or not path.exists():
            return False
        expected = path.stat()
        return (opened.st_dev, opened.st_ino) == (expected.st_dev, expected.st_ino)

    def test_historical_f7_blocked_before_lock_or_disruption_even_with_approval(self):
        with mock.patch.object(rollout, "COMMIT", rollout.INCOMPATIBLE_HISTORICAL_COMMIT):
            self.manifest["repository_head"] = rollout.COMMIT
            self.manifest["build_binding"]["tree_binding"]["commit"] = rollout.COMMIT
            self.save_manifest()
            self.approve()  # Fresh protected approval matches the synthetic f7 inputs.
            with self.assertRaisesRegex(rollout.RolloutError, "unconditionally blocked"):
                rollout.gate_check(self.cfg)
            result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("unconditionally blocked", output)
        self.assertEqual(self.events, [])
        self.assertFalse(self.cfg.lock.exists())
        self.assertEqual(self.state, "active")
        self.assert_frozen()

    def test_unapproved_helper_bytes_never_execute_or_use_cached_code(self):
        path = self.cfg.script.parent / "scheduler_provenance.py"
        marker = self.base / "helper-executed"
        path.write_text(f"from pathlib import Path\nPath({str(marker)!r}).touch()\n")
        with self.assertRaisesRegex(rollout.RolloutError, "digest mismatch"):
            rollout.gate_check(self.cfg)
        self.assertFalse(marker.exists())
        self.assertEqual(self.events, [])

    def test_exact_approval_and_all_hash_bindings_required(self):
        self.assertEqual(len(rollout.gate_check(self.cfg)["targets"]), 72)
        for field in ("candidate_commit", "candidate_tree", "probe_manifest_sha256",
                      "rollout_script_sha256", "workspace_tests_log_sha256", "target_slugs_sha256"):
            with self.subTest(field=field):
                original = self.approval[field]
                self.approval[field] = "0" * len(original)
                self.save_approval()
                with self.assertRaisesRegex(rollout.RolloutError, field):
                    rollout.gate_check(self.cfg)
                self.approval[field] = original
        for label in rollout.BINARIES:
            with self.subTest(binary=label):
                self.approve()
                self.cfg.binary(label).write_text("unreviewed replacement")
                with self.assertRaisesRegex(rollout.RolloutError, "binary_sha256"):
                    rollout.gate_check(self.cfg)
                self.cfg.binary(label).write_text("exact reviewed candidate " + label)
        self.approve()
        self.approval["approved"] = False
        self.save_approval()
        result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("explicit schema-v1 approval", output)
        self.assertEqual(self.events, [])
        self.assert_frozen()

    def test_missing_approval_and_unsafe_approval_permissions_block(self):
        self.cfg.approval.unlink()
        self.assertEqual(self.run_rollout()[0], 2)
        self.save_approval()
        self.cfg.approval.chmod(0o644)
        with self.assertRaisesRegex(rollout.RolloutError, "unsafe permissions"):
            rollout.gate_check(self.cfg)
        self.cfg.approval.chmod(0o600)
        real_fstat = os.fstat
        with mock.patch.object(rollout.os, "fstat", side_effect=lambda fd: SimpleNamespace(
                st_mode=real_fstat(fd).st_mode, st_uid=os.getuid() + 1)):
            with self.assertRaisesRegex(rollout.RolloutError, "root-owned"):
                rollout.gate_check(self.cfg)
        self.assertEqual(self.events, [])

    def test_test_log_must_match_manifest_and_have_975_passes(self):
        self.cfg.tests_log.write_text(self.cfg.tests_log.read_text().replace("975 passed", "974 passed"))
        self.approve()  # Even an operator cannot bypass the technical test gate.
        with self.assertRaisesRegex(rollout.RolloutError, "test log binding"):
            rollout.gate_check(self.cfg)
        tests = self.manifest["build_binding"]["workspace_tests"]
        tests["log_sha256"] = rollout.sha256(self.cfg.tests_log)
        tests["summary"] = rollout.test_summary(self.cfg.tests_log)
        self.save_manifest()
        self.approve()
        with self.assertRaisesRegex(rollout.RolloutError, "975 passed"):
            rollout.gate_check(self.cfg)

    def test_source_format_and_seed_gates_retained(self):
        changes = [
            (self.manifest["build_binding"]["tree_binding"], "identical_to_commit", False),
            (self.manifest["build_binding"]["format_check"], "passed", False),
            (self.manifest["second_boot"], "seed_rows_written", 1),
            (self.manifest["effective_delta"], "all_changes_explained_by_seed", False),
            (self.manifest["clear_directive_check"], "all_clears_applied", False),
            (self.manifest["query_worker"], "all_targets_read", False),
            (self.manifest["production_integrity"], "production_untouched", False),
        ]
        for container, key, bad in changes:
            with self.subTest(gate=key):
                original = container[key]
                container[key] = bad
                self.save_manifest()
                self.approve()
                with self.assertRaises(rollout.RolloutError):
                    rollout.gate_check(self.cfg)
                container[key] = original

    def test_single_regression_scope_cannot_replace_effective_72_slugs(self):
        self.cfg.targets_file.write_text(json.dumps(self.targets[:1]))
        self.approve()
        with self.assertRaisesRegex(rollout.RolloutError, "72 unique"):
            rollout.gate_check(self.cfg)

    def test_maintenance_missing_or_wrong_candidate_blocks_before_disruption(self):
        for value in (None, rollout.COMMIT[:8], "0" * 40):
            with self.subTest(value=value):
                if self.cfg.maintenance.exists():
                    self.cfg.maintenance.unlink()
                if value is not None:
                    self.cfg.maintenance.write_text(value)
                self.assertEqual(self.run_rollout()[0], 2)
                self.assertFalse(any(event[0] == "service" for event in self.events))
                self.assertEqual(self.cfg.maintenance.read_text() if value else None, value)

    def test_both_canonical_public_paths_must_return_503(self):
        for bad_path in ("/", "/mcp"):
            with self.subTest(path=bad_path):
                def response(url):
                    return (200 if url == rollout.PUBLIC_ORIGIN + bad_path else 503), {}, b""
                with mock.patch.object(rollout, "http_get", side_effect=response):
                    result, output = self.run_rollout()
                self.assertEqual(result, 2)
                self.assertIn("public freeze check failed", output)
                self.assertFalse(any(event[0] == "service" for event in self.events))
                self.assert_frozen()

    def test_exclusive_nonblocking_lock_prevents_any_cutover(self):
        with rollout.release_lock(self.cfg.lock):
            result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("another release", output)
        self.assertEqual(self.events, [])
        self.assert_frozen()

    def test_backup_namespace_is_durable_before_any_binary_replacement(self):
        trace = []
        real_fsync, real_replace = os.fsync, os.replace

        def fsync(fd):
            real_fsync(fd)
            if self.cfg.backup_root.is_dir():
                if self.is_directory_fd(fd, self.cfg.backup_root.parent):
                    trace.append("fsync:backup_root_parent")
                releases = list(self.cfg.backup_root.glob("rollout-*"))
                if releases and self.is_directory_fd(fd, self.cfg.backup_root):
                    trace.append("fsync:backup_root")
                for path in releases:
                    if self.is_directory_fd(fd, path):
                        trace.append("fsync:release_directory")

        def replace(source, target):
            if Path(target).parent == self.cfg.bin_dir:
                trace.append("replace:" + Path(target).name)
            return real_replace(source, target)

        with mock.patch.object(rollout.os, "fsync", side_effect=fsync), \
                mock.patch.object(rollout.os, "replace", side_effect=replace):
            result, output = self.run_rollout()
        self.assertEqual(result, 0, output)
        replacements = [index for index, event in enumerate(trace) if event.startswith("replace:")]
        self.assertEqual(len(replacements), 2, trace)
        for index in replacements:
            before = trace[:index]
            self.assertIn("fsync:backup_root", before, trace)
            self.assertIn("fsync:backup_root_parent", before, trace)
            self.assertIn("fsync:release_directory", before, trace)
        self.assert_frozen()

    def assert_namespace_fsync_failure_blocks_before_disruption(self, directory, phase):
        failures = []
        real_fsync, real_replace = os.fsync, os.replace
        old_binaries = {name: (self.cfg.bin_dir / name).read_bytes()
                        for name in rollout.BINARIES.values()}

        def fsync(fd):
            if self.is_directory_fd(fd, directory):
                failures.append(directory)
                raise OSError(SECRET)
            return real_fsync(fd)

        with mock.patch.object(rollout.os, "fsync", side_effect=fsync), \
                mock.patch.object(rollout.os, "replace", wraps=real_replace) as replacements:
            result, output = self.run_rollout()
        self.assertEqual(result, 2, output)
        self.assertEqual(failures, [directory])
        self.assertEqual(json.loads(output)["phase"], phase)
        self.assertEqual(json.loads(output)["failure"], "OSError")
        self.assertFalse(any(Path(call.args[1]).parent == self.cfg.bin_dir
                             for call in replacements.call_args_list))
        self.assertEqual({name: (self.cfg.bin_dir / name).read_bytes()
                          for name in old_binaries}, old_binaries)
        self.assertFalse(any(event in self.events for event in
                             (("service", "stop"), ("service", "start"))))
        self.assertEqual(self.state, "active")
        self.assertEqual(mode(self.cfg.prod / "internal.db"), 0o644)
        self.assertFalse((self.cfg.prod / rollout.KEY).exists())
        self.assert_frozen()
        self.assert_no_secret(output)

    def test_backup_root_parent_fsync_failure_prevents_disruption_and_install(self):
        self.assert_namespace_fsync_failure_blocks_before_disruption(
            self.cfg.backup_root.parent, "publish backup root")

    def test_release_directory_publication_fsync_failure_prevents_disruption_and_install(self):
        self.assert_namespace_fsync_failure_blocks_before_disruption(
            self.cfg.backup_root, "publish rollout backup directory")

    def test_stop_precedes_all_backups_and_initially_absent_key_is_paired_after_upgrade(self):
        original_backup = rollout.backup_database
        backups = []

        def backup(source, dest):
            self.assertEqual(self.state, "inactive")
            self.assertIn(("service", "stop"), self.events)
            backups.append(dest)
            return original_backup(source, dest)

        with mock.patch.object(rollout, "backup_database", side_effect=backup):
            result, output = self.run_rollout()
        self.assertEqual(result, 0, output)
        self.assertEqual(len(backups), 4)
        manifest = self.result_manifest()
        self.assertEqual(manifest["pre_rollout_service_state"], "active")
        self.assertFalse(manifest["pre_rollout_username_key_present"])
        self.assertEqual(manifest["pre_upgrade"]["username_key"], {"present": False})
        self.assertTrue(manifest["post_upgrade"]["pairing"]["verified"])
        self.assertEqual(manifest["verification"]["target_count"], 72)
        self.assertEqual(manifest["verification"]["geo_present_count"], 72)
        proof = manifest["scheduler_provenance"]
        self.assertEqual(manifest["manifest_schema_version"], 2)
        self.assertEqual(proof["baseline_run_id"], 0)
        self.assertEqual(proof["selected_run"]["trigger_kind"], "scheduler")
        self.assertEqual(proof["selected_run"]["scheduler_invocation"], f"{1:032x}")
        self.assertEqual(manifest["scheduler_run"], proof["selected_run"])
        self.assertEqual(proof["first_activation"]["invocation_id"], f"{1:032x}")
        self.assertEqual(proof["final_activation"]["invocation_id"], f"{2:032x}")
        self.assertEqual(proof["first_activation"]["exe_sha256"],
                         rollout.sha256(self.cfg.binary("server")))
        self.assertTrue(proof["post_upgrade_snapshot"]["selected_run_verified_from_snapshot"])
        self.assertEqual(proof["post_upgrade_snapshot"]["internal_db_sha256"],
                         manifest["post_upgrade"]["database_backups"]["internal.db"]["sha256"])
        self.assertEqual(manifest["status"], "verified_maintenance_retained")
        self.assertEqual(self.state, "active")
        self.assert_frozen()
        for label, name in rollout.BINARIES.items():
            self.assertEqual((self.cfg.bin_dir / name).read_bytes(), self.cfg.binary(label).read_bytes())

    def test_baseline_is_read_from_preupgrade_stopped_backup(self):
        conn = sqlite3.connect(self.cfg.prod / "internal.db")
        conn.execute("INSERT INTO ingestion_runs(id, started_at, finished_at, status, trigger_kind) "
                     "VALUES (17, '2020-01-01T00:00:00Z', '2020-01-01T00:00:00Z', 'ok', 'manual')")
        conn.commit()
        conn.close()
        result, output = self.run_rollout()
        self.assertEqual(result, 0, output)
        manifest = self.result_manifest()
        proof = manifest["scheduler_provenance"]
        self.assertEqual(proof["baseline_run_id"], 17)
        self.assertEqual(proof["selected_run"]["id"], 18)
        self.assertEqual(proof["pre_upgrade_internal_db_sha256"],
                         manifest["pre_upgrade"]["database_backups"]["internal.db"]["sha256"])
        self.assertLessEqual(proof["first_activation"]["checked_utc"],
                             proof["first_before_stop_checked_utc"])
        self.assertLessEqual(proof["first_before_stop_checked_utc"], proof["final_started_utc"])
        self.assertLessEqual(proof["final_started_utc"], proof["final_activation"]["checked_utc"])

    def test_first_identity_is_checked_after_targets_immediately_before_stop(self):
        real_verify = rollout.verify_targets
        def changed_after_verification(cfg, targets):
            value = real_verify(cfg, targets)
            self.current_invocation = "f" * 32
            return value
        with mock.patch.object(rollout, "verify_targets", side_effect=changed_after_verification):
            result, output = self.run_rollout()
        self.assertEqual(result, 2, output)
        self.assertIn("first candidate identity changed before intentional stop", output)
        self.assertEqual(self.state, "inactive")  # containment, not success
        self.assert_frozen()

    def test_preupgrade_baseline_uses_verified_copy_and_rejects_sidecars(self):
        snapshot_dir = self.base / "fixture-pre-upgrade"
        snapshot_dir.mkdir(mode=0o700)
        path = snapshot_dir / "internal.db"
        path.write_bytes((self.cfg.prod / "internal.db").read_bytes())
        path.chmod(0o600)
        snapshot = {"database_backups": {"internal.db": rollout.file_metadata(path)}}
        connect = sqlite3.connect
        opened = []

        def record_connect(target, *args, **kwargs):
            opened.append(str(target))
            return connect(target, *args, **kwargs)

        with mock.patch.object(rollout.sqlite3, "connect", side_effect=record_connect):
            self.assertEqual(rollout.baseline_from_preupgrade_snapshot(snapshot_dir, snapshot), 0)
        self.assertEqual(len(opened), 1)
        self.assertNotIn(str(path), opened[0])
        self.assertIn("mode=ro&immutable=1", opened[0])
        for suffix in ("-wal", "-shm", "-journal"):
            sidecar = path.with_name(path.name + suffix)
            sidecar.touch()
            with self.assertRaisesRegex(rollout.RolloutError, "unbound SQLite sidecar"):
                rollout.baseline_from_preupgrade_snapshot(snapshot_dir, snapshot)
            sidecar.unlink()
        path.write_bytes(path.read_bytes() + b"tamper")
        with self.assertRaisesRegex(rollout.RolloutError, "recorded digest"):
            rollout.baseline_from_preupgrade_snapshot(snapshot_dir, snapshot)

    def test_live_baseline_changed_after_snapshot_blocks_before_first_start(self):
        with mock.patch.object(rollout, "latest_run_id", return_value=42):
            result, output = self.run_rollout()
        self.assertEqual(result, 2, output)
        self.assertIn("stopped live baseline differs", output)
        self.assertNotIn(("service", "start"), self.events)
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()

    def test_existing_key_preserved_and_all_backup_permissions_protected(self):
        key = self.cfg.prod / rollout.KEY
        key.write_bytes(KEY_BYTES)
        key.chmod(0o600)
        result, output = self.run_rollout()
        self.assertEqual(result, 0, output)
        self.assertEqual(key.read_bytes(), KEY_BYTES)
        self.assertEqual(mode(key), 0o600)
        for path in self.cfg.backup_root.rglob("*"):
            if path.is_dir():
                self.assertEqual(mode(path), 0o700, str(path))
            elif path.name in rollout.DATABASES or path.name == rollout.KEY or path.suffix == ".json":
                self.assertEqual(mode(path), 0o600, str(path))
            else:
                self.assertEqual(mode(path), 0o700, str(path))
        self.assertEqual(mode(self.cfg.backup_root), 0o700)
        snapshots = list(self.cfg.backup_root.rglob(rollout.KEY))
        self.assertEqual(len(snapshots), 2)
        self.assertTrue(all(path.read_bytes() == KEY_BYTES for path in snapshots))

    def test_existing_key_with_unsafe_mode_is_not_changed_or_used(self):
        key = self.cfg.prod / rollout.KEY
        key.write_bytes(KEY_BYTES)
        key.chmod(0o644)
        result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("username key has unsafe permissions", output)
        self.assertEqual(key.read_bytes(), KEY_BYTES)
        self.assertEqual(mode(key), 0o644)
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()
        self.assert_no_secret(output)

    def test_health_failure_stops_service_retains_maintenance_and_has_no_secret_output(self):
        def response(url):
            if url.endswith("/health"):
                raise ValueError(SECRET)
            return self.http_get(url)

        with mock.patch.object(rollout, "http_get", side_effect=response):
            result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("health did not become valid", output)
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()
        self.assert_no_secret(output)
        # Never roll back the binaries or replace migrated databases after failure.
        for label, name in rollout.BINARIES.items():
            self.assertEqual((self.cfg.bin_dir / name).read_bytes(), self.cfg.binary(label).read_bytes())
        self.assertTrue((self.cfg.prod / rollout.KEY).exists())

    def test_no_scheduler_run_cannot_report_success(self):
        self.schedule_run = False
        result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("no valid completed scheduler run", output)
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()

    def test_forced_manual_unknown_and_wrong_invocation_cannot_satisfy_wait(self):
        cases = [
            ("forced", None, "no valid completed scheduler run"),
            ("manual", None, "no valid completed scheduler run"),
            ("unknown", None, "no valid completed scheduler run"),
            ("scheduler", "b" * 32, "scheduler invocation mismatch"),
            ("scheduler", None, "scheduler invocation mismatch"),
            ("forced", f"{1:032x}", "no valid completed scheduler run"),
        ]
        for trigger, invocation, phrase in cases:
            with self.subTest(trigger=trigger, invocation=invocation):
                self.state = "active"
                self.schedule_trigger = trigger
                self.schedule_invocation_value = invocation
                result, output = self.run_rollout()
                self.assertEqual(result, 2, output)
                self.assertIn(phrase, output)
                self.assertEqual(self.state, "inactive")
                self.assert_frozen()
                self.assert_no_secret(output)
        self.schedule_trigger = "scheduler"
        self.schedule_invocation_value = "default"

    def test_scheduler_terminal_statuses_ok_warning_partial_accepted(self):
        for status in ("ok", "warning", "partial"):
            with self.subTest(status=status):
                self.state = "active"
                self.schedule_status = status
                result, output = self.run_rollout()
                self.assertEqual(result, 0, output)
                self.assertEqual(self.state, "active")
        self.schedule_status = "ok"

    def test_identity_change_during_wait_blocks_rollout(self):
        original = rollout.capture_service_identity
        calls = []

        def capture(cfg, sha):
            result = original(cfg, sha)
            calls.append(1)
            if len(calls) >= 3:
                result = {**result, "invocation_id": "f" * 32}
            return result

        with mock.patch.object(rollout, "capture_service_identity", side_effect=capture):
            result, output = self.run_rollout()
        self.assertEqual(result, 2, output)
        self.assertIn("unexpected service restart", output)
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()

    def test_post_upgrade_snapshot_tampering_blocks_before_success(self):
        original = rollout.backup_database

        def backup(source, dest):
            result = original(source, dest)
            if dest.parent.name == "post-upgrade" and dest.name == "internal.db":
                conn = sqlite3.connect(dest)
                conn.execute("UPDATE ingestion_runs SET status='partial' "
                             "WHERE id = (SELECT MIN(id) FROM ingestion_runs)")
                conn.commit()
                conn.close()
            return result

        with mock.patch.object(rollout, "backup_database", side_effect=backup):
            result, output = self.run_rollout()
        self.assertEqual(result, 2, output)
        self.assertIn("does not match the bound proof", output)
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()

    # --- Direct wait_scheduler_run / exact-boundary unit cases (synthetic) ---

    def direct_cfg(self, rows, *, provenance_schema=True):
        self.direct_count = getattr(self, "direct_count", 0) + 1
        prod = self.base / f"direct-{self.direct_count}"
        prod.mkdir()
        conn = sqlite3.connect(prod / "internal.db")
        if provenance_schema:
            conn.execute(
                "CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT,"
                " finished_at TEXT, status TEXT, trigger_kind TEXT,"
                " scheduler_invocation TEXT)")
            conn.executemany("INSERT INTO ingestion_runs VALUES (?,?,?,?,?,?)", rows)
        else:
            conn.execute(
                "CREATE TABLE ingestion_runs (id INTEGER PRIMARY KEY, started_at TEXT,"
                " finished_at TEXT, status TEXT)")
            conn.executemany("INSERT INTO ingestion_runs VALUES (?,?,?,?)",
                             [row[:4] for row in rows])
        conn.commit()
        conn.close()
        (prod / "internal.db").chmod(0o600)
        return SimpleNamespace(prod=prod)

    def test_wait_accepts_scheduler_statuses_and_newer_forced_does_not_replace(self):
        invocation = "1" * 32
        start = "2026-01-01T00:00:01.000000000+00:00"
        finish = "2026-01-01T00:00:02.000000000+00:00"
        for status in ("ok", "warning", "partial"):
            with self.subTest(status=status):
                cfg = self.direct_cfg([(1, start, finish, status, "scheduler", invocation)])
                selected, _ = rollout.wait_scheduler_run(
                    cfg, 0, "2026-01-01T00:00:00.000000000+00:00", invocation,
                    lambda: None, attempts=1)
                self.assertEqual(selected["status"], status)
        cfg = self.direct_cfg([
            (1, start, finish, "warning", "scheduler", invocation),
            (2, start, finish, "ok", "forced", None)])
        selected, _ = rollout.wait_scheduler_run(
            cfg, 0, "2026-01-01T00:00:00.000000000+00:00", invocation,
            lambda: None, attempts=1)
        self.assertEqual(selected["id"], 1)

    def test_default_wait_allows_a_tick_to_finish_after_fifteen_minutes(self):
        invocation = "1" * 32
        start = "2026-01-01T00:00:00Z"
        cfg = self.direct_cfg([])
        elapsed = 0

        def advance(seconds):
            nonlocal elapsed
            elapsed += seconds
            if elapsed == 920:
                # Local fixture only: the scheduler started after a 15-minute
                # interval and finished 20 seconds later.
                with sqlite3.connect(cfg.prod / "internal.db") as conn:
                    conn.execute("INSERT INTO ingestion_runs VALUES (1, ?, ?, 'ok', 'scheduler', ?)",
                                 ("2026-01-01T00:15:00Z", "2026-01-01T00:15:20Z", invocation))
                conn.close()

        epoch_ns = rollout.provenance.parse_utc_instant_ns(start, "start")
        with (mock.patch.object(rollout.time, "sleep", side_effect=advance),
              mock.patch.object(rollout.time, "time_ns", side_effect=lambda: epoch_ns + elapsed * 10**9)):
            selected, _ = rollout.wait_scheduler_run(cfg, 0, start, invocation, lambda: None)
        self.assertEqual((selected["id"], elapsed), (1, 920))

    def test_wait_rejects_forced_manual_unknown_baseline_and_open_runs(self):
        invocation = "1" * 32
        start = "2026-01-01T00:00:01.000000000+00:00"
        finish = "2026-01-01T00:00:02.000000000+00:00"
        cases = [
            ([(1, start, finish, "ok", "forced", None)], 0),
            ([(1, start, finish, "ok", "manual", None)], 0),
            ([(1, start, finish, "ok", "unknown", None)], 0),
            ([(1, start, finish, "ok", "scheduler", invocation)], 1),  # baseline only
            ([(1, start, None, "running", "scheduler", invocation)], 0),  # open
            ([(1, start, finish, "error", "scheduler", invocation)], 0),
        ]
        for rows, baseline in cases:
            with self.subTest(rows=rows, baseline=baseline):
                cfg = self.direct_cfg(rows)
                with self.assertRaisesRegex(rollout.RolloutError,
                                            "no valid completed scheduler run"):
                    rollout.wait_scheduler_run(
                        cfg, baseline, "2026-01-01T00:00:00.000000000+00:00",
                        invocation, lambda: None, attempts=2)

    def test_wait_rejects_old_schema_wrong_invocation_malformed_and_out_of_window(self):
        invocation = "1" * 32
        base_time = "2026-01-01T00:00:00.000000000+00:00"
        start = "2026-01-01T00:00:01.000000000+00:00"
        finish = "2026-01-01T00:00:02.000000000+00:00"
        cases = [
            ([(1, start, finish, "ok", "scheduler", invocation)], False,
             "scheduler provenance schema is unavailable"),
            ([(1, start, finish, "ok", "scheduler", "2" * 32)], True,
             "scheduler invocation mismatch"),
            ([(1, "not-a-time", finish, "ok", "scheduler", invocation)], True,
             "started_at must be"),
            ([(1, start, "2026-01-01T00:00:01.1234567890+00:00", "ok",
               "scheduler", invocation)], True, "finished_at must be"),
            ([(1, "2025-12-31T23:59:59.999999999+00:00", finish, "ok",
               "scheduler", invocation)], True, "outside the candidate window"),
            ([(1, start, "2026-01-01T00:00:00.500000000+00:00", "ok",
               "scheduler", invocation)], True, "outside the candidate window"),
            ([(1, start, "2999-01-01T00:00:00.000000000+00:00", "ok",
               "scheduler", invocation)], True, "outside the candidate window"),
        ]
        for rows, schema, phrase in cases:
            with self.subTest(rows=rows, schema=schema):
                cfg = self.direct_cfg(rows, provenance_schema=schema)
                with self.assertRaisesRegex(rollout.RolloutError, phrase):
                    rollout.wait_scheduler_run(
                        cfg, 0, base_time, invocation, lambda: None, attempts=1)

    def test_wait_detects_identity_change_between_polls(self):
        invocation = "1" * 32
        cfg = self.direct_cfg([(1, "2026-01-01T00:00:01.000000000+00:00", None,
                                "running", "scheduler", invocation)])
        calls = []

        def identity_check():
            calls.append(1)
            if len(calls) >= 2:
                raise rollout.RolloutError(
                    "unexpected service restart or identity change while waiting")

        with self.assertRaisesRegex(rollout.RolloutError, "unexpected service restart"):
            rollout.wait_scheduler_run(
                cfg, 0, "2026-01-01T00:00:00.000000000+00:00", invocation,
                identity_check, attempts=5)

    def test_exact_nanosecond_boundaries_in_evaluation(self):
        invocation = "3" * 32
        candidate_ns = rollout.provenance.parse_utc_instant_ns(
            "2026-01-01T00:00:00.000000001+00:00", "candidate")
        checked_ns = rollout.provenance.parse_utc_instant_ns(
            "2026-01-01T00:00:02.000000002+00:00", "checked")
        at_bounds = {"id": 1, "started_at": "2026-01-01T00:00:00.000000001+00:00",
                     "finished_at": "2026-01-01T00:00:02.000000002+00:00",
                     "status": "ok", "trigger_kind": "scheduler",
                     "scheduler_invocation": invocation}
        selected = rollout.provenance.evaluate_scheduler_rows(
            [at_bounds], baseline_id=0, candidate_started_ns=candidate_ns,
            expected_invocation=invocation, checked_ns=checked_ns)
        self.assertEqual(selected["id"], 1)
        for mutated in (
                {**at_bounds, "started_at": "2026-01-01T00:00:00.000000000+00:00"},
                {**at_bounds, "finished_at": "2026-01-01T00:00:02.000000003+00:00"}):
            with self.assertRaisesRegex(rollout.provenance.ProvenanceError,
                                        "outside the candidate window"):
                rollout.provenance.evaluate_scheduler_rows(
                    [mutated], baseline_id=0, candidate_started_ns=candidate_ns,
                    expected_invocation=invocation, checked_ns=checked_ns)

    def test_missing_generated_key_blocks_post_snapshot_without_regeneration(self):
        self.generate_key = False
        result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("post-upgrade username key is missing", output)
        self.assertFalse((self.cfg.prod / rollout.KEY).exists())
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()

    def test_bad_post_upgrade_pair_stays_frozen_without_automatic_restore(self):
        self.bad_pair = True
        result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("DB/key pairing check failed", output)
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()
        conn = sqlite3.connect(self.cfg.prod / "internal.db")
        self.assertEqual(conn.execute("SELECT key_check FROM account_privacy_state").fetchone()[0],
                         "wrong pairing")
        conn.close()
        self.assert_no_secret(output)

    def test_stop_failure_reports_required_operator_containment(self):
        original = self.systemctl

        def systemctl(*args, **kwargs):
            if args[0] == "stop":
                raise rollout.RolloutError("systemctl stop failed")
            return original(*args, **kwargs)

        with mock.patch.object(rollout, "systemctl", side_effect=systemctl):
            result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("STOP FAILED", output)
        self.assertFalse(list(self.cfg.backup_root.rglob("public.db")))
        self.assert_frozen()

    def assert_no_secret(self, output):
        evidence = output + "\n".join(path.read_text()
                                    for path in self.cfg.backup_root.rglob("*.json"))
        for secret in (SECRET, "original.user@example.invalid", "secret-session-token",
                       KEY_BYTES.decode(), KEY_BYTES.hex()):
            self.assertNotIn(secret, evidence)

    def test_success_evidence_never_contains_keys_private_rows_or_http_bodies(self):
        result, output = self.run_rollout()
        self.assertEqual(result, 0, output)
        self.assert_no_secret(output)

    def test_readonly_source_backup_includes_committed_wal_and_uses_0600(self):
        source = self.cfg.prod / "internal.db"
        conn = sqlite3.connect(source)
        self.addCleanup(conn.close)
        self.assertEqual(conn.execute("PRAGMA journal_mode=WAL").fetchone()[0], "wal")
        conn.execute("INSERT INTO users VALUES (2, ?)", (SECRET,))
        conn.commit()
        self.assertGreater((self.cfg.prod / "internal.db-wal").stat().st_size, 0)
        dest = self.base / "wal-safe.db"
        rollout.backup_database(source, dest)
        self.assertEqual(mode(dest), 0o600)
        backup = sqlite3.connect(dest)
        self.assertEqual(backup.execute("SELECT COUNT(*) FROM users").fetchone()[0], 2)
        backup.close()
        read_only = rollout.readonly_db(source)
        with self.assertRaises(sqlite3.OperationalError):
            read_only.execute("DELETE FROM users")
        read_only.close()

    def test_private_modes_only_do_not_change_public_or_unrelated_files_or_umask(self):
        private = [self.cfg.prod / name for name in
                   ("internal.db", "internal.db-wal", "internal.db-shm")]
        public = [self.cfg.prod / name for name in
                  ("public.db", "public.db-wal", "public.db-shm", "unrelated-file")]
        for path in private[1:] + public[1:]:
            path.write_bytes(b"synthetic metadata fixture")
            path.chmod(0o644)
        before = {path: rollout.sha256(path) for path in private + public}
        old_umask = os.umask(0o022)
        try:
            self.assertEqual(set(rollout.restrict_private_modes(self.cfg)),
                             {p.name for p in private})
            observed = os.umask(0o022)
            self.assertEqual(observed, 0o022)
        finally:
            os.umask(old_umask)
        for path in private:
            self.assertEqual(mode(path), 0o600)
        for path in public:
            self.assertEqual(mode(path), 0o644)
        self.assertEqual({path: rollout.sha256(path) for path in private + public}, before)

    def test_private_mode_hardening_rejects_links_and_nonregular_sidecars(self):
        sidecar = self.cfg.prod / "internal.db-wal"
        other = self.base / "unrelated-target"
        other.write_text("untouched")
        other.chmod(0o644)
        sidecar.symlink_to(other)
        with self.assertRaisesRegex(rollout.RolloutError, "links or nonregular"):
            rollout.restrict_private_modes(self.cfg)
        self.assertEqual(mode(other), 0o644)
        sidecar.unlink()
        os.link(other, sidecar)
        with self.assertRaisesRegex(rollout.RolloutError, "links or nonregular"):
            rollout.restrict_private_modes(self.cfg)
        self.assertEqual(mode(other), 0o644)
        sidecar.unlink()
        sidecar.mkdir()
        with self.assertRaisesRegex(rollout.RolloutError, "links or nonregular"):
            rollout.restrict_private_modes(self.cfg)


if __name__ == "__main__":
    unittest.main()
