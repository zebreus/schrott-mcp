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
        # Never use /tmp for build/test artifacts or touch real deployment paths.
        temp_root = SCRIPT.parents[2] / "target/tmp"
        temp_root.mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(prefix="rollout-unit-", dir=temp_root)
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        root = self.base / "repo"
        probe = root / "target/predeploy-316f7396"
        prod, bins = self.base / "prod", self.base / "bin"
        for path in (probe / "build/release", prod, bins):
            path.mkdir(parents=True)
        script_copy = root / "rollout.py"
        script_copy.write_bytes(SCRIPT.read_bytes())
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
            "test result: ok. 936 passed; 0 failed; 24 ignored; 0 measured;\nexit_code: 0\n")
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
            "finished_at TEXT, status TEXT, detail TEXT);")
        conn.execute("INSERT INTO users VALUES (1, ?)", (SECRET,))
        conn.commit()
        conn.close()
        for path in prod.iterdir():
            path.chmod(0o644)
        self.state = "active"
        self.events = []
        self.generate_key = True
        self.schedule_run = True
        self.bad_pair = False
        self.zip_body = self.make_zip()
        # Non-root CI can test ownership rules against its own fixture UID.
        # Production still hard-codes ROOT_UID=0; there is no CLI/env override.
        for patcher in (mock.patch.object(rollout, "ROOT_UID", os.getuid()),
                        mock.patch.object(rollout, "systemctl", side_effect=self.systemctl),
                        mock.patch.object(rollout, "http_get", side_effect=self.http_get),
                        mock.patch.object(rollout.time, "sleep", return_value=None)):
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
            "workspace_tests_log_sha256": rollout.sha256(self.cfg.tests_log),
            "target_slugs_sha256": rollout.sha256(self.cfg.targets_file),
        }
        self.save_approval()

    def save_approval(self):
        self.cfg.approval.write_text(json.dumps(self.approval))
        self.cfg.approval.chmod(0o600)

    def systemctl(self, *args, **kwargs):
        self.events.append(("service", args[0]))
        if args[0] == "is-active":
            return self.state
        if args[0] == "show":
            if args[2] == "KillMode":
                return "control-group"
            return "0" if args[2] in ("MainPID", "ControlPID") else "synthetic initial timestamp"
        if args[0] == "stop":
            self.state = "inactive"
            return ""
        if args[0] == "start":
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
                conn.execute("INSERT INTO ingestion_runs(started_at, finished_at, status, detail) "
                             "VALUES (?, ?, 'ok', ?)", (rollout.now(), rollout.now(), SECRET))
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

    def test_test_log_must_match_manifest_and_have_936_passes(self):
        self.cfg.tests_log.write_text(self.cfg.tests_log.read_text().replace("936 passed", "935 passed"))
        self.approve()  # Even an operator cannot bypass the technical test gate.
        with self.assertRaisesRegex(rollout.RolloutError, "test log binding"):
            rollout.gate_check(self.cfg)
        tests = self.manifest["build_binding"]["workspace_tests"]
        tests["log_sha256"] = rollout.sha256(self.cfg.tests_log)
        tests["summary"] = rollout.test_summary(self.cfg.tests_log)
        self.save_manifest()
        self.approve()
        with self.assertRaisesRegex(rollout.RolloutError, "936 passed"):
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
        self.assertEqual(manifest["status"], "verified_maintenance_retained")
        self.assertEqual(self.state, "active")
        self.assert_frozen()
        for label, name in rollout.BINARIES.items():
            self.assertEqual((self.cfg.bin_dir / name).read_bytes(), self.cfg.binary(label).read_bytes())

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

    def test_no_natural_run_cannot_report_success(self):
        self.schedule_run = False
        result, output = self.run_rollout()
        self.assertEqual(result, 2)
        self.assertIn("no valid completed natural scheduler run", output)
        self.assertEqual(self.state, "inactive")
        self.assert_frozen()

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
