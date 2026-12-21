"""File and process boundaries of the private migration, synthetic v19 data only."""

import errno
import json
import os
from pathlib import Path
import sqlite3
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from test_probe_orphan_acceptances import REMOVE, images, pin
from test_rehearse_orphan_acceptances import DML, canonical, changed_header, receipt


REPO = Path(__file__).resolve().parents[3]
CHILD = """
import hashlib, os, sys
sys.path.insert(0, sys.argv[1])
from scripts.release.execute_orphan_acceptances import run_private_file_migration

def stop(name):
    if name == sys.argv[3]:
        os._exit(73)

raw = sys.stdin.buffer.read()
run_private_file_migration(sys.argv[2], before=raw, before_sha256=hashlib.sha256(raw).hexdigest(), checkpoint=stop)
"""


class FileMigrationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(REPO))
        try:
            from scripts.release import execute_orphan_acceptances, rehearse_orphan_acceptances
        finally:
            sys.path.pop(0)
        cls.files = execute_orphan_acceptances
        cls.migration = rehearse_orphan_acceptances
        cls.before, cls.cleaned = images()
        cls.archive = cls.migration.prepare_private_archive(cls.before, before_sha256=pin(cls.before))

    def setUp(self):
        scratch = TemporaryDirectory(dir="/tmp/opencode")
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.store = self.files.prepare_private_store(self.root)
        self.source = self.store / "backup/source.db"
        self.saved = self.store / "backup/orphan-rows.json"
        self.work = self.store / "work/public.db"
        self.receipts = self.store / "receipts"

    def first(self, **overrides):
        inputs = dict(store=self.store, before=self.before, before_sha256=pin(self.before))
        return self.files.run_private_file_migration(**{**inputs, **overrides})

    def resume(self, **overrides):
        inputs = dict(store=self.store, before_sha256=pin(self.before), archive_sha256=pin(self.archive))
        return self.files.resume_private_file_migration(**{**inputs, **overrides})

    def interrupt(self, name="after_commit"):
        result = subprocess.run([sys.executable, "-IB", "-c", CHILD, REPO, self.store, name],
                                input=self.before, timeout=30)
        self.assertEqual(result.returncode, 73)
        self.assertEqual(self.source.read_bytes(), self.before)
        self.assertEqual(self.saved.read_bytes(), self.archive)
        self.assertEqual(list(self.receipts.iterdir()), [])

    def test_normal_file_commit_creates_strict_replayable_receipt(self):
        observed = []

        def check(name):
            observed.append(name)
            self.assertEqual(self.source.read_bytes(), self.before)
            self.assertEqual(self.saved.read_bytes(), self.archive)
            self.assertEqual(self.work.exists(), name != "after_backup")
            self.assertEqual(list(self.receipts.iterdir()), [])

        result = self.first(checkpoint=check)
        self.assertEqual(observed, ["after_backup", "after_commit", "before_receipt"])
        current = self.work.read_bytes()
        proof = self.receipts / "receipt.json"
        digest = receipt(self.before, self.archive, current)
        self.assertEqual(result["receipt_sha256"], digest)
        self.assertEqual(pin(proof.read_bytes()), digest)
        self.assertEqual(result["removed_this_run"], 24)
        self.assertFalse(result["rollback_verified_this_run"])
        self.assertFalse(result["release_authorized"])
        for path in (self.store, self.work.parent, self.receipts, self.source.parent):
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o700)
        for path in (self.source, self.saved, proof):
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o400)
        self.assertEqual(stat.S_IMODE(self.work.stat().st_mode), 0o600)
        args = dict(before_sha256=pin(self.before), archive=self.archive, archive_sha256=pin(self.archive),
                    completed_receipt_sha256=digest)
        same, replay = self.migration.rehearse_private_migration(self.before, current, **args)
        self.assertEqual(same, current)
        self.assertEqual(replay["transition"], result["transition"])
        self.assertEqual(replay["removed_this_run"], 0)
        with self.assertRaisesRegex(ValueError, "completed_receipt_mismatch"):
            self.migration.rehearse_private_migration(self.before, changed_header(current), **args)
        for fn in (self.first, self.resume):
            with self.assertRaises(ValueError):
                fn()
        self.assertEqual(list(self.receipts.iterdir()), [proof])
        self.assertEqual(pin(proof.read_bytes()), digest)

    def test_exit_after_commit_recovers_only_logically_without_writable_connection(self):
        self.interrupt()
        current = self.work.read_bytes()
        self.assertNotEqual(current, self.before)
        with self.assertRaisesRegex(ValueError, "first_run_requires_original"):
            self.migration.rehearse_private_migration(self.before, current, before_sha256=pin(self.before),
                                                      archive=self.archive, archive_sha256=pin(self.archive))
        connect = sqlite3.connect
        sql = []

        def memory_only(database, *args, **kwargs):
            self.assertEqual(database, ":memory:")
            db = connect(database, *args, **kwargs)
            db.set_trace_callback(sql.append)
            return db

        with (patch.object(sqlite3, "connect", memory_only),
              patch.object(self.files, "_commit", side_effect=AssertionError("second migration"))):
            result = self.resume()
        self.assertTrue(sql)
        self.assertNotRegex("\n".join(sql), DML)
        self.assertEqual(self.work.read_bytes(), current)
        self.assertEqual(result["removed_this_run"], 0)
        self.assertEqual(result["transition"]["removed_acceptances"], 24)
        self.assertEqual(result["transition"]["after_sha256"], pin(current))
        for flag in ("writer_exclusion_proved", "durability_proved", "release_authorized"):
            self.assertIs(result[flag], False)
        proof = self.receipts / "recovery.json"
        self.assertEqual(list(self.receipts.iterdir()), [proof])
        self.assertEqual(json.loads(proof.read_bytes())["format"], "schrott-mcp/orphan-acceptances/recovery/v1")
        self.assertEqual(proof.read_bytes(), canonical(result["recovery_receipt"]))
        self.assertEqual(pin(proof.read_bytes()), result["recovery_receipt_sha256"])
        self.assertNotIn("receipt_sha256", result)
        for fn in (self.first, self.resume):
            with self.assertRaises(ValueError):
                fn()

    def test_exit_after_backup_does_not_infer_completion_or_retry(self):
        self.interrupt("after_backup")
        for fn in (self.resume, self.first):
            with self.assertRaises(ValueError):
                fn()
        self.assertEqual(list(self.work.parent.iterdir()), [])
        self.assertEqual(list(self.receipts.iterdir()), [])

    def test_exit_before_receipt_with_changed_header_still_needs_full_transition(self):
        self.interrupt("before_receipt")
        changed = changed_header(self.work.read_bytes())
        self.work.write_bytes(changed)
        result = self.resume()
        self.assertEqual(self.work.read_bytes(), changed)
        self.assertEqual(result["transition"]["after_sha256"], pin(changed))
        self.assertNotIn("after_sha256", result["recovery_receipt"])

    def test_original_partial_or_collateral_changes_cannot_be_receipted(self):
        self.interrupt()
        for raw in (self.before, changed_header(self.before), images(remove=REMOVE + " AND rowid<>1070")[1],
                    images(after_sql="UPDATE prices SET price=12 WHERE id=101")[1], self.cleaned[:-1]):
            self.work.write_bytes(raw)
            with self.subTest(digest=pin(raw)), self.assertRaises(ValueError):
                self.resume()
            self.assertEqual(self.work.read_bytes(), raw)
            self.assertEqual(list(self.receipts.iterdir()), [])

    def test_recovery_requires_both_external_pins_and_matching_backup_files(self):
        self.interrupt()
        for arg in ("before_sha256", "archive_sha256"):
            with self.subTest(pin=arg), self.assertRaises(ValueError):
                self.resume(**{arg: "0" * 64})
        for path in (self.source, self.saved):
            raw = path.read_bytes()
            path.chmod(0o600)
            path.write_bytes(raw + b" ")
            path.chmod(0o400)
            with self.subTest(path=path.name), self.assertRaises(ValueError):
                self.resume()
            path.unlink()
            with self.assertRaises(ValueError):
                self.resume()
            path.write_bytes(raw)
            path.chmod(0o400)
        self.assertEqual(list(self.receipts.iterdir()), [])

    def test_failed_delete_rolls_back_work_file_and_does_not_create_receipt(self):
        with (patch.object(self.migration, "_DELETE", self.migration._DELETE + " AND rowid<>1070"),
              self.assertRaisesRegex(ValueError, "unexpected_removal")):
            self.first()
        self.assertEqual(self.work.read_bytes(), self.before)
        self.assertEqual(list(self.work.parent.iterdir()), [self.work])
        with self.assertRaisesRegex(ValueError, "recovery_requires_changed_image"):
            self.resume()
        self.assertEqual(list(self.receipts.iterdir()), [])

    def test_source_must_be_pinned_and_eligible_before_creating_files(self):
        for args in (dict(before_sha256="0" * 64), dict(before=bytearray(self.before)),
                     dict(before=self.cleaned, before_sha256=pin(self.cleaned))):
            with self.assertRaises(ValueError):
                self.first(**args)
        self.assertFalse(any(self.store.glob("*/*")))

    def test_only_owned_private_scratch_root_on_every_entry_point(self):
        with patch.object(Path, "lstat", side_effect=AssertionError("unexpected path access")):
            for root in (Path("/var/lib/schrott-mcp"), Path("/etc"), Path("/tmp/opencode/..")):
                with self.assertRaises(ValueError):
                    self.files.prepare_private_store(root)
                for fn in (self.first, self.resume):
                    with self.assertRaises(ValueError):
                        fn(store=root / self.store.name)
        self.root.chmod(0o755)
        with self.assertRaises(ValueError):
            self.files.prepare_private_store(self.root)
        for fn in (self.first, self.resume):
            with self.assertRaises(ValueError):
                fn()

    def test_reject_directory_aliases_and_links_to_other_files(self):
        with TemporaryDirectory(dir="/tmp/opencode") as other:
            alias = self.root.with_name(self.root.name + "-alias")
            alias.symlink_to(self.root, target_is_directory=True)
            self.addCleanup(alias.unlink)
            with self.assertRaises(ValueError):
                self.files.prepare_private_store(alias)
            self.work.parent.rmdir()
            self.work.parent.symlink_to(Path(other), target_is_directory=True)
            with self.assertRaises(ValueError):
                self.first()
            self.work.parent.unlink()
            self.work.parent.mkdir(mode=0o700)
            self.interrupt()
            saved = Path(other) / "saved"
            self.work.rename(saved)
            for link in (self.work.symlink_to, self.work.hardlink_to):
                link(saved)
                with self.assertRaises(ValueError):
                    self.resume()
                self.work.unlink()
            self.assertEqual(list(self.receipts.iterdir()), [])

    def test_sidecars_fragments_and_foreign_entries_fail_closed(self):
        extra = self.work.parent / "public.db-journal"
        extra.touch()
        with self.assertRaises(ValueError):
            self.first()
        extra.unlink()
        self.interrupt()
        for path in (extra, self.work.parent / "public.db-wal", self.work.parent / "public.db-shm",
                     self.receipts / "receipt.json", self.receipts / "recovery.json", self.store / "other"):
            path.touch()
            with self.subTest(name=path.name), self.assertRaises(ValueError):
                self.resume()
            self.assertEqual(path.read_bytes(), b"")
            path.unlink()

    def test_backup_drift_prevents_work_creation(self):
        def change(name):
            if name == "after_backup":
                self.saved.chmod(0o600)
                self.saved.write_bytes(self.archive + b" ")
                self.saved.chmod(0o400)

        with self.assertRaisesRegex(ValueError, "backup_changed"):
            self.first(checkpoint=change)
        self.assertFalse(self.work.exists())

    def test_recheck_before_receipt_observes_changed_work_file(self):
        def change(name):
            if name == "before_receipt":
                self.work.write_bytes(changed_header(self.work.read_bytes()))

        with self.assertRaisesRegex(ValueError, "work_changed"):
            self.first(checkpoint=change)
        self.assertEqual(list(self.receipts.iterdir()), [])

    def test_fsync_order_around_backup_commit_and_receipt(self):
        sync = os.fsync
        events = []

        def record(fd):
            events.append(Path(os.readlink(f"/proc/self/fd/{fd}")))
            sync(fd)

        with patch.object(os, "fsync", record):
            self.first(checkpoint=events.append)
        self.assertEqual(events, [self.source, self.source.parent, self.saved, self.saved.parent, "after_backup",
                                  self.work, self.work.parent, self.work, self.work.parent, "after_commit",
                                  "before_receipt", self.receipts / "receipt.json", self.receipts])

    def test_failed_post_commit_sync_cannot_report_success(self):
        real_sync = os.fsync
        seen = []

        def fail(fd):
            if Path(os.readlink(f"/proc/self/fd/{fd}")) == self.work:
                seen.append(fd)
                if len(seen) == 2:
                    raise OSError("sync failed")
            real_sync(fd)

        checkpoints = []
        with patch.object(os, "fsync", fail), self.assertRaisesRegex(OSError, "sync failed"):
            self.first(checkpoint=checkpoints.append)
        self.assertEqual(checkpoints, ["after_backup"])
        self.assertEqual(list(self.receipts.iterdir()), [])

    def test_receipt_fsync_failure_leaves_readable_receipt_and_blocks_reentry(self):
        real_sync = os.fsync

        def snapshot(path):
            info = path.lstat()
            return pin(path.read_bytes()), info.st_ino, info.st_mtime_ns, info.st_ctime_ns, info.st_mode

        def exercise(name, run, failure=None):
            store = self.files.prepare_private_store(self.root)
            work = store / "work/public.db"
            proof = store / "receipts" / name
            if name == "recovery.json":
                # Stage a receipt-less layout from the same synthetic images and pins.
                for path, data, mode in ((store / "backup/source.db", self.before, 0o400),
                                         (store / "backup/orphan-rows.json", self.archive, 0o400),
                                         (work, self.cleaned, 0o600)):
                    path.write_bytes(data)
                    path.chmod(mode)

            seen = []
            injected = OSError(errno.EIO, "injected receipt fsync failure")

            def sync(fd):
                path = Path(os.readlink(f"/proc/self/fd/{fd}"))
                if path in (proof, proof.parent):
                    point = "file" if path == proof else "directory"
                    seen.append(point)
                    if point == failure and seen.count(point) == 1:
                        raise injected
                real_sync(fd)

            with patch.object(os, "fsync", sync):
                if failure is None:
                    result = run(store=store)
                else:
                    with self.assertRaises(OSError) as caught:
                        run(store=store)
                    self.assertIs(caught.exception, injected)

            self.assertEqual(seen, ["file"] if failure == "file" else ["file", "directory"])
            self.assertEqual(list(proof.parent.iterdir()), [proof])
            self.assertEqual(stat.S_IMODE(proof.lstat().st_mode), 0o400)
            content = proof.read_bytes()  # Visibility now, not crash durability.
            if failure is None:
                if name == "receipt.json":
                    digest = receipt(self.before, self.archive, work.read_bytes())
                    self.assertEqual(result["receipt_sha256"], digest)
                else:
                    self.assertEqual(content, canonical(result["recovery_receipt"]))
                    digest = result["recovery_receipt_sha256"]
                self.assertEqual(pin(content), digest)

            before_retry = snapshot(work), snapshot(proof)
            # First run needs an empty store; resume needs work but no receipt.
            for retry in (self.first, self.resume):
                with self.subTest(retry=retry.__name__):
                    with self.assertRaisesRegex(ValueError, "^unexpected_store_contents$"):
                        retry(store=store)
                    self.assertEqual((snapshot(work), snapshot(proof)), before_retry)
                    self.assertEqual(list(proof.parent.iterdir()), [proof])
            return content

        for name, run in (("receipt.json", self.first), ("recovery.json", self.resume)):
            with self.subTest(receipt=name):
                control = exercise(name, run)
                for failure in ("file", "directory"):
                    with self.subTest(fsync_failure=failure):
                        self.assertEqual(exercise(name, run, failure), control)


if __name__ == "__main__":
    unittest.main()
