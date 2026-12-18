"""Synthetic WAL-backup and journal-mode-switch probe tests.

All database contents are self-created VHM fixtures. Expected projections are
derived independently from the in-memory fixture documents, never from the
backup. No production path, network, helper process or release artifact is
used.
"""

import copy
from contextlib import closing
import hashlib
import os
from pathlib import Path
import sqlite3
import sys
import tempfile
import unittest
from unittest.mock import patch

from test_vhm_private_sqlite import (
    LEGACY_BEFORE, LEGACY_INITIALIZED, make_fixture, oracle, sample)

# The probe imports the local scripts.release package under python -I.
sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
try:
    from scripts.release import vhm_private_backup as backup
finally:
    sys.path.pop(0)


ROW_ID = 900007
CHECKPOINT = (6.5, "checkpoint-only")
COMMITTED = (7.25, "committed-wal-only")
PENDING = (8.75, "pending-only")
FALSE_FLAGS = (
    "fingerprint_byte_parity_proved",
    "authenticated_capture",
    "rust_transaction_proved",
    "handler_proved",
    "writer_exclusivity_proved",
    "scheduler_proved",
    "binary_proved",
    "rollout_proved",
    "release_approved",
)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def mutate_price(db, value):
    cursor = db.execute("UPDATE prices SET price=?, notes=? WHERE id=?",
                        (*value, ROW_ID))
    if cursor.rowcount != 1:
        raise RuntimeError("synthetic fixture row missing")


class BackupTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="vhm-backup-test-", dir="/tmp/opencode")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        root_patch = patch.object(backup, "_ROOT", str(self.root))
        root_patch.start()
        self.addCleanup(root_patch.stop)

    def make_case(self, phase="before", request=True, expected_value=COMMITTED,
                  committed_value=COMMITTED, transform=None, after_stage=None,
                  source_phase=None):
        before, after, _ = make_fixture(request)
        source_phase = phase if source_phase is None else source_phase
        base_doc = copy.deepcopy(before if source_phase == "before" else after)
        expected_doc = copy.deepcopy(before if phase == "before" else after)
        row = next(item for item in expected_doc["prices"] if item["id"] == ROW_ID)
        row["price"], row["notes"] = expected_value
        if transform is not None:
            transform(expected_doc)
        expected = oracle.canonical_json_bytes(expected_doc)
        events = []

        def writer(stage, db):
            events.append(stage)
            if stage == "checkpoint":
                mode = LEGACY_BEFORE if source_phase == "before" else LEGACY_INITIALIZED
                with sample(base_doc, mode) as fixture:
                    fixture.backup(db)
                mutate_price(db, CHECKPOINT)
            elif stage == "committed":
                if committed_value is not None:
                    mutate_price(db, committed_value)
            elif stage == "pending":
                db.execute("BEGIN IMMEDIATE")
                mutate_price(db, PENDING)
                if not db.in_transaction:
                    raise RuntimeError("pending stage did not open a transaction")
            else:
                raise RuntimeError("unexpected fixture stage")
            if after_stage is not None:
                after_stage(stage, db)

        return {
            "writer": writer,
            "phase": phase,
            "expected": expected,
            "pin": sha(expected),
            "events": events,
        }

    def probe(self, case):
        return backup.probe_synthetic_backup(case["writer"], phase=case["phase"],
                                             expected=case["expected"], expected_sha256=case["pin"])

    def assert_no_open_fds_delta(self, before):
        self.assertEqual(len(os.listdir("/proc/self/fd")), before)

    def test_both_phases_and_sludge_variants_produce_separate_hashes(self):
        for phase in ("before", "after"):
            for request in (True, False):
                with self.subTest(phase=phase, request=request):
                    before_dirs = set(self.root.iterdir())
                    views = {}

                    def observe(stage, db):
                        views[stage] = sha(db.serialize())

                    case = self.make_case(phase=phase, request=request, after_stage=observe)
                    fds = len(os.listdir("/proc/self/fd"))
                    result = self.probe(case)
                    self.assert_no_open_fds_delta(fds)
                    self.assertEqual(case["events"], ["checkpoint", "committed", "pending"])
                    self.assertEqual(result["schema"], "vhm-private-backup-probe-v1")
                    self.assertEqual(result["scope"],
                                     "synthetic_legacy_sqlite_backup_projection_only")
                    self.assertEqual(result["phase"], phase)
                    self.assertIs(result["diagnostic_ok"], True)
                    self.assertEqual(len(set(views.values())), 3)
                    for key in ("source_checkpoint_sha256", "source_before_backup_sha256",
                                "source_after_backup_sha256"):
                        self.assertEqual(result[key], views["checkpoint"])
                    self.assertEqual(result["source_snapshot_sha256"], views["committed"])
                    self.assertEqual(result["source_final_sha256"], views["committed"])
                    self.assertEqual(result["projection_snapshot_sha256"], case["pin"])
                    self.assertRegex(result["copy_before_switch_sha256"], "^[0-9a-f]{64}$")
                    self.assertNotEqual(result["copy_before_switch_sha256"],
                                        result["copy_after_switch_sha256"])
                    self.assertEqual(result["copy_before_switch_header_18_19"], "0202")
                    self.assertEqual(result["copy_after_switch_header_18_19"], "0101")
                    self.assertEqual(result["copy_before_switch_bytes"],
                                     result["copy_after_switch_bytes"])
                    self.assertIs(result["copy_before_switch_integrity_ok"], True)
                    self.assertIs(result["copy_after_switch_integrity_ok"], True)
                    self.assertEqual(result["projection_before_switch_sha256"],
                                     case["pin"])
                    self.assertEqual(result["projection_after_switch_sha256"],
                                     case["pin"])
                    self.assertEqual(result["expected_projection_sha256"], case["pin"])
                    for flag in FALSE_FLAGS:
                        self.assertIs(result[flag], False)
                    new_dirs = set(self.root.iterdir()) - before_dirs
                    self.assertEqual(len(new_dirs), 1)
                    attempt = new_dirs.pop()
                    self.assertRegex(attempt.name, r"^vhm-backup-[0-9a-f]{32}$")
                    self.assertEqual(attempt.stat().st_mode & 0o777, 0o700)
                    source_path = attempt / "source.db"
                    copy_path = attempt / "backup.db"
                    self.assertEqual({item.name for item in attempt.iterdir()},
                                     {"source.db", "backup.db"})
                    self.assertEqual(source_path.stat().st_mode & 0o777, 0o400)
                    self.assertEqual(copy_path.stat().st_mode & 0o777, 0o400)
                    self.assertEqual(sha(source_path.read_bytes()),
                                     result["source_final_sha256"])
                    self.assertEqual(sha(copy_path.read_bytes()),
                                     result["copy_after_switch_sha256"])
                    self.assertEqual(copy_path.read_bytes()[18:20], b"\x01\x01")
                    self.assertEqual(source_path.read_bytes()[18:20], b"\x02\x02")

    def test_invalid_inputs_are_refused_before_any_attempt(self):
        case = self.make_case()
        called = []

        def writer(stage, db):
            called.append(stage)

        expected = case["expected"]
        noncanonical = expected + b"\n"
        invalid = (
            ({"write_fixture": None}, "fixture_writer_required"),
            ({"write_fixture": writer, "phase": "middle"}, "unsupported_phase"),
            ({"write_fixture": writer, "phase": 1}, "unsupported_phase"),
            ({"write_fixture": writer, "expected": bytearray(expected)},
             "unsupported_expected"),
            ({"write_fixture": writer, "expected": b""}, "unsupported_expected"),
            ({"write_fixture": writer, "expected": noncanonical,
              "expected_sha256": sha(noncanonical)}, "projection_not_canonical"),
            ({"write_fixture": writer, "expected_sha256": "0" * 63},
             "invalid_digest"),
            ({"write_fixture": writer, "expected_sha256": "A" * 64}, "invalid_digest"),
            ({"write_fixture": writer, "expected_sha256": "0" * 64},
             "input_digest_mismatch"),
        )
        for kwargs, code in invalid:
            arguments = {
                "write_fixture": writer,
                "phase": case["phase"],
                "expected": expected,
                "expected_sha256": case["pin"],
            }
            arguments.update(kwargs)
            with self.subTest(code=code, kwargs=kwargs):
                with self.assertRaisesRegex(backup.BackupError, f"^{code}$"):
                    backup.probe_synthetic_backup(**arguments)
        with patch.object(backup, "_MAX_EXPECTED", len(expected) - 1):
            with self.assertRaisesRegex(backup.BackupError, "^unsupported_expected$"):
                self.probe(case)
        wrong_phase = self.make_case("after")
        with self.assertRaisesRegex(backup.BackupError, "^wrong_projection_phase$"):
            backup.probe_synthetic_backup(wrong_phase["writer"], phase="before",
                                          expected=wrong_phase["expected"],
                                          expected_sha256=wrong_phase["pin"])
        # Duplicate JSON key is not canonical projection input either.
        duplicate = b'{"phase":"before","phase":"after"}'
        with self.assertRaisesRegex(backup.BackupError, "^duplicate_json_key$"):
            backup.probe_synthetic_backup(writer, phase="before", expected=duplicate,
                                          expected_sha256=sha(duplicate))
        self.assertEqual(called, [])
        self.assertEqual(list(self.root.iterdir()), [])

    def test_wrong_role_schema_is_refused_without_partial_diagnosis(self):
        for phase, source_phase in (("after", "before"), ("before", "after")):
            with self.subTest(phase=phase, source_phase=source_phase):
                case = self.make_case(phase=phase, source_phase=source_phase)
                with self.assertRaisesRegex(backup.BackupError, "^unsupported_schema$"):
                    self.probe(case)
                self.assertEqual(case["events"], ["checkpoint"])

    def test_writer_failure_at_each_stage_maps_fixed_code_and_closes_fds(self):
        for failing in ("checkpoint", "committed", "pending"):
            with self.subTest(stage=failing):
                applied = []

                def fail(stage, db):
                    if stage == failing:
                        applied.append(stage)
                        raise RuntimeError("private writer detail")

                case = self.make_case(after_stage=fail)
                fds = len(os.listdir("/proc/self/fd"))
                with self.assertRaisesRegex(backup.BackupError, "^fixture_writer_failed$"):
                    self.probe(case)
                self.assert_no_open_fds_delta(fds)
                self.assertEqual(applied, [failing])

    def test_writer_transaction_wal_and_checkpoint_violations_are_refused(self):
        def leave_transaction(stage, db):
            if stage == "checkpoint":
                db.execute("BEGIN")
                if not db.in_transaction:
                    raise RuntimeError("transaction mutation did not apply")
                return True

        def commit_pending(stage, db):
            if stage == "pending":
                db.commit()
                if db.in_transaction:
                    raise RuntimeError("commit mutation did not apply")
                return True

        def change_autocheckpoint(stage, db):
            if stage == "checkpoint":
                db.execute("PRAGMA wal_autocheckpoint=1000")
                if db.execute("PRAGMA wal_autocheckpoint").fetchone() != (1000,):
                    raise RuntimeError("autocheckpoint mutation did not apply")
                return True

        def change_journal_mode(stage, db):
            if stage == "checkpoint":
                if db.execute("PRAGMA journal_mode=DELETE").fetchone() != ("delete",):
                    raise RuntimeError("journal mutation did not apply")
                return True

        def checkpoint_committed(stage, db):
            if stage == "committed":
                busy, frames, done = db.execute("PRAGMA wal_checkpoint(FULL)").fetchone()
                if busy or not frames or done != frames:
                    raise RuntimeError("checkpoint mutation did not apply")
                return True

        applied = []
        for change, code, mutation_stage in (
                (leave_transaction, "fixture_transaction_state", "checkpoint"),
                (commit_pending, "fixture_transaction_state", "pending"),
                (change_autocheckpoint, "fixture_wal_state", "checkpoint"),
                (change_journal_mode, "fixture_wal_state", "checkpoint"),
                (checkpoint_committed, "source_checkpoint_changed", "committed")):
            with self.subTest(change=change.__name__):
                applied.clear()
                case = self.make_case(
                    after_stage=lambda stage, db, change=change: (
                        applied.append(stage) if change(stage, db) else None))
                fds = len(os.listdir("/proc/self/fd"))
                with self.assertRaisesRegex(backup.BackupError, f"^{code}$"):
                    self.probe(case)
                self.assert_no_open_fds_delta(fds)
                self.assertEqual(applied, [mutation_stage])
        case = self.make_case(committed_value=None)
        with self.assertRaisesRegex(backup.BackupError, "^committed_wal_missing$"):
            self.probe(case)
        self.assertEqual(case["events"], ["checkpoint", "committed"])

    def test_unrelated_commit_or_empty_pending_main_image_is_not_evidence(self):
        def unrelated(stage, db):
            if stage == "committed":
                db.execute("CREATE TABLE unrelated(x)")
                applied.append(stage)

        applied = []
        case = self.make_case(expected_value=CHECKPOINT, committed_value=None,
                              after_stage=unrelated)
        with self.assertRaisesRegex(backup.BackupError, "^committed_projection_unchanged$"):
            self.probe(case)
        self.assertEqual(applied, ["committed"])

        for statement in ("SELECT count(*) FROM prices", "UPDATE prices SET price=price",
                          "CREATE TEMP TABLE pending(x)"):
            with self.subTest(statement=statement):
                applied.clear()

                def replace_pending(stage, db):
                    if stage == "pending":
                        db.rollback()
                        db.execute("BEGIN")
                        db.execute(statement).fetchall()
                        applied.append(stage)

                case = self.make_case(after_stage=replace_pending)
                with self.assertRaisesRegex(backup.BackupError, "^pending_image_unchanged$"):
                    self.probe(case)
                self.assertEqual(applied, ["pending"])

    def test_pending_stage_cannot_silently_change_the_committed_snapshot(self):
        def advance(stage, db):
            if stage == "pending":
                db.commit()
                db.execute("BEGIN IMMEDIATE")
                mutate_price(db, (15.25, "new pending"))
                applied.append(stage)

        applied = []
        case = self.make_case(expected_value=PENDING, after_stage=advance)
        with self.assertRaisesRegex(backup.BackupError, "^reader_snapshot_mismatch$"):
            self.probe(case)
        self.assertEqual(applied, ["pending"])

    def test_source_identity_extra_entries_and_size_limit_are_refused(self):
        applied = []

        def extra_entry(stage, db):
            if stage == "checkpoint":
                path = Path(db.execute("PRAGMA database_list").fetchone()[2])
                (path.parent / "extra").touch()
                applied.append("extra_entry")

        def hardlink_source(stage, db):
            if stage == "checkpoint":
                path = Path(db.execute("PRAGMA database_list").fetchone()[2])
                os.link(path, path.parent / "extra-link")
                applied.append("hardlink_source")

        def replace_source(stage, db):
            if stage == "checkpoint":
                path = Path(db.execute("PRAGMA database_list").fetchone()[2])
                path.rename(path.parent / "moved")
                path.touch(mode=0o600)
                applied.append("replace_source")

        def chmod_source(stage, db):
            if stage == "checkpoint":
                path = Path(db.execute("PRAGMA database_list").fetchone()[2])
                path.chmod(0o644)
                applied.append("chmod_source")

        for change, code in (
                (extra_entry, "unexpected_attempt_entry"),
                (hardlink_source, "unsupported_fixture_file"),
                (replace_source, "fixture_identity_changed"),
                (chmod_source, "unsupported_fixture_file")):
            with self.subTest(change=change.__name__):
                applied.clear()
                case = self.make_case(after_stage=change)
                with self.assertRaisesRegex(backup.BackupError, f"^{code}$"):
                    self.probe(case)
                self.assertEqual(applied, [change.__name__])
                self.assertEqual(case["events"], ["checkpoint"])
        with patch.object(backup, "_MAX_IMAGE", 100):
            case = self.make_case()
            with self.assertRaisesRegex(backup.BackupError, "^image_size_limit$"):
                self.probe(case)
            self.assertEqual(case["events"], ["checkpoint"])

    def test_stale_checkpoint_and_pending_values_do_not_match_expected(self):
        saved = self.root / "stale.db"
        applied = []

        def save_checkpoint(stage, db):
            if stage == "checkpoint":
                saved.write_bytes(db.serialize())

        def stale_checkpoint(reader, destination):
            uri = saved.as_uri() + "?mode=ro&immutable=1"
            with closing(sqlite3.connect(uri, uri=True, isolation_level=None)) as stale:
                stale.backup(destination)
                applied.append(stale.execute("SELECT price,notes FROM prices WHERE id=?",
                                             (ROW_ID,)).fetchone())

        case = self.make_case(after_stage=save_checkpoint)
        with patch.object(backup, "_backup", stale_checkpoint):
            with self.assertRaisesRegex(backup.BackupError, "^before_projection_mismatch$"):
                self.probe(case)
        self.assertEqual(applied, [CHECKPOINT])
        self.assertEqual(case["events"], ["checkpoint", "committed", "pending"])

        for expected_value in (CHECKPOINT, PENDING):
            with self.subTest(expected=expected_value):
                case = self.make_case(expected_value=expected_value)
                with self.assertRaisesRegex(backup.BackupError,
                                            "^snapshot_projection_mismatch$"):
                    self.probe(case)

    def test_extra_or_missing_expected_values_are_refused(self):
        def add_price(doc):
            extra = copy.deepcopy(next(item for item in doc["prices"]
                                       if item["id"] == ROW_ID))
            extra["id"] = 900999
            doc["prices"].append(extra)
            doc["prices"].sort(key=lambda item: item["id"])

        def remove_price(doc):
            doc["prices"] = [item for item in doc["prices"] if item["id"] != 900006]

        for transform in (add_price, remove_price):
            with self.subTest(transform=transform.__name__):
                case = self.make_case(transform=transform)
                with self.assertRaisesRegex(backup.BackupError,
                                            "^snapshot_projection_mismatch$"):
                    self.probe(case)
                self.assertEqual(case["events"], ["checkpoint", "committed", "pending"])

    def test_later_commit_after_reader_snapshot_does_not_enter_backup(self):
        original = backup._backup
        saved = []
        later = []

        def save_writer(stage, db):
            if stage == "pending":
                saved.append(db)  # Deliberately break the no-retention contract for this control.

        def later_commit(reader, destination):
            writer = saved.pop()
            writer.commit()
            later.append(sha(writer.serialize()))
            writer.execute("BEGIN IMMEDIATE")
            mutate_price(writer, (11.5, "later-pending"))
            original(reader, destination)

        case = self.make_case(after_stage=save_writer)
        with patch.object(backup, "_backup", later_commit):
            result = self.probe(case)
        self.assertEqual(later, [result["source_final_sha256"]])
        self.assertNotEqual(result["source_snapshot_sha256"], later[0])
        self.assertIs(result["diagnostic_ok"], True)
        self.assertEqual(result["projection_after_switch_sha256"], case["pin"])
        self.assertEqual(result["source_checkpoint_sha256"],
                         result["source_after_backup_sha256"])

    def test_reader_mode_pinned_transaction_copy_hash_and_connection_cleanup(self):
        connect = sqlite3.connect
        switch = backup._delete_journal_mode
        files, handles, trace, hashes = [], [], [], []

        def observe_open(path, *args, **kwargs):
            db = connect(path, *args, **kwargs)
            handles.append(db)
            if path != ":memory:":
                self.assertIs(kwargs.get("uri"), True)
                files.append(path.rsplit("/", 1)[-1])
                if path.endswith("?mode=ro"):
                    db.set_trace_callback(trace.append)
            return db

        def observe_switch(db):
            self.assertEqual(db.execute("PRAGMA journal_mode").fetchone(), ("wal",))
            hashes.append(sha(db.serialize()))
            return switch(db)

        with patch.object(backup.sqlite3, "connect", observe_open), \
                patch.object(backup, "_delete_journal_mode", observe_switch):
            result = self.probe(self.make_case())
        self.assertEqual(files, ["source.db?mode=rw", "source.db?mode=ro", "backup.db?mode=rw"])
        self.assertLess(trace.index("PRAGMA query_only=ON"), trace.index("BEGIN"))
        self.assertLess(trace.index("BEGIN"), trace.index("SELECT count(*) FROM main.sqlite_schema"))
        self.assertIn("ROLLBACK", trace)
        self.assertEqual(hashes, [result["copy_before_switch_sha256"]])
        for db in handles:
            with self.assertRaises(sqlite3.ProgrammingError):
                db.execute("SELECT 1")

    def test_late_copy_change_after_sqlite_close_is_refused(self):
        chmod = os.fchmod
        applied = []

        def mutate(fd, mode):
            if mode == 0o400 and os.pread(fd, 2, 18) == b"\x01\x01":
                applied.append(os.pwrite(fd, b"X", 0))
            chmod(fd, mode)

        with patch.object(backup.os, "fchmod", mutate):
            with self.assertRaisesRegex(backup.BackupError, "^copy_image_changed$"):
                self.probe(self.make_case())
        self.assertEqual(applied, [1])

    def test_journal_switch_and_after_projection_mutations_are_refused(self):
        original_switch = backup._delete_journal_mode

        def no_switch(db):
            applied.append(True)
            return ("wal",)

        def leave_sidecar(db):
            result = original_switch(db)
            path = Path(db.execute("PRAGMA database_list").fetchone()[2])
            (path.parent / "backup.db-wal").touch(exist_ok=False)
            applied.append(True)
            return result

        def corrupt_copy(db):
            result = original_switch(db)
            mutate_price(db, (12.25, "after-switch-only"))
            applied.append(True)
            return result

        for change, code in (
                (no_switch, "journal_mode_switch_failed"),
                (leave_sidecar, "backup_sidecars_present"),
                (corrupt_copy, "after_projection_mismatch")):
            with self.subTest(change=change.__name__):
                applied = []
                case = self.make_case()
                with patch.object(backup, "_delete_journal_mode", change):
                    with self.assertRaisesRegex(backup.BackupError, f"^{code}$"):
                        self.probe(case)
                self.assertEqual(applied, [True])

    def test_backup_error_is_fixed_and_sqlite_connections_close(self):
        case = self.make_case()
        applied = []

        def failing(reader, destination):
            applied.append(True)
            raise sqlite3.OperationalError("private sqlite message")

        fds = len(os.listdir("/proc/self/fd"))
        with patch.object(backup, "_backup", failing):
            with self.assertRaises(backup.BackupError) as caught:
                self.probe(case)
        self.assertEqual(str(caught.exception), "sqlite_backup_failed")
        self.assertEqual(applied, [True])
        self.assert_no_open_fds_delta(fds)

    def test_file_creation_flags_and_parent_safety(self):
        opened = []
        original_open = os.open

        def track_open(path, flags, *args, **kwargs):
            fd = original_open(path, flags, *args, **kwargs)
            if path in ("source.db", "backup.db"):
                opened.append((path, flags))
            return fd

        case = self.make_case()
        with patch.object(backup.os, "open", track_open):
            self.assertIs(self.probe(case)["diagnostic_ok"], True)
        self.assertEqual([path for path, _ in opened], ["source.db", "backup.db"])
        for _, flags in opened:
            required = os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC
            self.assertEqual(flags & required, required)

        called = []
        for name in ("missing", "link", "writable"):
            path = self.root / name
            if name == "link":
                path.symlink_to(self.root, target_is_directory=True)
            if name == "writable":
                path.mkdir()
                path.chmod(0o777)
            code = "unsupported_parent" if name == "writable" else "backup_io_failed"
            with self.subTest(root=name), patch.object(backup, "_ROOT", str(path)):
                with self.assertRaisesRegex(backup.BackupError, f"^{code}$"):
                    backup.probe_synthetic_backup(
                        lambda stage, db: called.append(stage),
                        phase=case["phase"], expected=case["expected"],
                        expected_sha256=case["pin"])
        self.assertEqual(called, [])

    def test_attempt_collision_and_wrong_attempt_mode_are_refused(self):
        case = self.make_case()
        name = "vhm-backup-" + "ab" * 16
        scope = self.root / name
        scope.mkdir(mode=0o700)
        (scope / "keep").write_bytes(b"not this attempt")
        called = []
        with patch.object(backup.secrets, "token_hex", return_value="ab" * 16):
            with self.assertRaisesRegex(backup.BackupError, "^backup_io_failed$"):
                backup.probe_synthetic_backup(
                    lambda stage, db: called.append(stage), phase=case["phase"],
                    expected=case["expected"], expected_sha256=case["pin"])
        self.assertEqual(called, [])
        self.assertEqual((scope / "keep").read_bytes(), b"not this attempt")

        chmod = os.fchmod
        with patch.object(backup.os, "fchmod",
                          lambda fd, mode: chmod(fd, 0o750 if mode == 0o700 else mode)):
            with self.assertRaisesRegex(backup.BackupError, "^unsupported_attempt$"):
                self.probe(case)


if __name__ == "__main__":
    unittest.main()
