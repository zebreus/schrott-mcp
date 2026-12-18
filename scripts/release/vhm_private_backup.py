"""Linux-only WAL-backup experiment on trusted synthetic VHM fixtures.

A synchronous fixture writer receives a module-owned SQLite connection in
SQLite autocommit mode. ``checkpoint`` prepares a complete fixture, ``committed``
changes its VHM projection in the WAL, and ``pending`` leaves another change
in an open write transaction. No other connections, retained handles, file
operations, checkpoints, hooks or background work by the writer. It is trusted
Python, NOT a sandbox. The checks distinguish the pending main image, not which
rows the writer changed or whether any particular frames spilled into the WAL.

One fresh owned 0700 directory under /tmp/opencode per attempt, never reused
or cleaned up here. SQLite opens files by name. Descriptor and sidecar checks
are point checks, not continuous monitoring or proof of the VFS identity. SQLite
may create transient sidecars when inspecting the private WAL-format backup.
Only that copy is switched to DELETE. Limits bound the images inspected here,
not the resources a trusted writer can consume. Assumes a trusted OS, fixed
parent directory, interpreter and SQLite build.

No caller paths, production inputs, CLI, release integration, transition check,
Rust runner or handler/recording proof. Hashes identify bytes, not provenance.
"""

from contextlib import ExitStack, closing
import hashlib
import os
from pathlib import Path
import re
import secrets
import sqlite3
import stat

from . import vhm_private_oracle as oracle
from . import vhm_private_sqlite as adapter


class BackupError(ValueError):
    """Fixed refusal code; a failed probe returns no partial diagnosis."""


_ROOT = "/tmp/opencode"
_SOURCE = "source.db"
_COPY = "backup.db"
_SIDECARS = {_SOURCE + "-wal", _SOURCE + "-shm"}
_PHASES = {"before": "legacy-v19-before", "after": "legacy-v19-initialized"}
_MAX_IMAGE = 8 * 1024 * 1024
_MAX_EXPECTED = oracle.MAX_JSON_BYTES


def _require(condition, code):
    if not condition:
        raise BackupError(code) from None


def _sha256(raw):
    return hashlib.sha256(raw).hexdigest()


def _stamp(info):
    return (info.st_dev, info.st_ino, info.st_mode, info.st_uid, info.st_gid,
            info.st_nlink, info.st_size, info.st_mtime_ns, info.st_ctime_ns)


def _regular(info, mode):
    return (stat.S_ISREG(info.st_mode) and info.st_uid == os.geteuid()
            and stat.S_IMODE(info.st_mode) == mode and info.st_nlink == 1)


class _Attempt:
    def __init__(self, stack):
        flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC
        self.stack = stack
        self.parent = os.open(_ROOT, flags)
        stack.callback(os.close, self.parent)
        self.parent_id = self._parent_id(os.fstat(self.parent))
        self.name = "vhm-backup-" + secrets.token_hex(16)
        os.mkdir(self.name, 0o700, dir_fd=self.parent)
        self.directory = os.open(self.name, flags, dir_fd=self.parent)
        stack.callback(os.close, self.directory)
        os.fchmod(self.directory, 0o700)
        self.files = {}
        self.check(active=False)

    @staticmethod
    def _parent_id(info):
        _require(stat.S_ISDIR(info.st_mode) and info.st_uid == os.geteuid()
                 and not info.st_mode & 0o022, "unsupported_parent")
        return info.st_dev, info.st_ino, info.st_mode, info.st_uid, info.st_gid

    def create(self, role):
        flags = os.O_RDWR | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC
        fd = os.open(role, flags, 0o600, dir_fd=self.directory)
        self.stack.callback(os.close, fd)
        os.fchmod(fd, 0o600)
        self.files[role] = fd
        self.check(active=role == _COPY)
        return Path(_ROOT, self.name, role)

    def check(self, *, active=True, mode=0o600):
        _require(self._parent_id(os.fstat(self.parent)) == self.parent_id
                 and self._parent_id(os.stat(_ROOT, follow_symlinks=False)) == self.parent_id,
                 "parent_changed")
        directory = os.fstat(self.directory)
        _require(stat.S_ISDIR(directory.st_mode) and directory.st_uid == os.geteuid()
                 and stat.S_IMODE(directory.st_mode) == 0o700, "unsupported_attempt")
        entry = os.stat(self.name, dir_fd=self.parent, follow_symlinks=False)
        _require(_stamp(entry) == _stamp(directory), "attempt_changed")
        stamps = [_stamp(directory)]
        for role, fd in self.files.items():
            info = os.fstat(fd)
            _require(_regular(info, mode), "unsupported_fixture_file")
            named = os.stat(role, dir_fd=self.directory, follow_symlinks=False)
            _require(_stamp(named) == _stamp(info), "fixture_identity_changed")
            stamps.append(_stamp(info))
        names = set(os.listdir(self.directory))
        _require(not any(n.startswith(_COPY + "-") for n in names), "backup_sidecars_present")
        expected = set(self.files)
        if active:
            expected.update(_SIDECARS)
            for sidecar in _SIDECARS:
                info = os.stat(sidecar, dir_fd=self.directory, follow_symlinks=False)
                _require(_regular(info, 0o600), "unsupported_wal_sidecar")
        _require(names == expected, "unexpected_attempt_entry")
        return stamps

    def read(self, role):
        # Do not open/close a second raw handle while SQLite owns POSIX locks.
        fd = self.files[role]
        size = os.fstat(fd).st_size
        _require(0 < size <= _MAX_IMAGE, "image_size_limit")
        data = bytearray()
        while len(data) <= size:
            part = os.pread(fd, min(65536, size + 1 - len(data)), len(data))
            if not part:
                break
            data.extend(part)
        _require(len(data) == size, "image_read_changed")
        return bytes(data)

    def freeze(self, after):
        self.check(active=False)
        for fd in self.files.values():
            os.fchmod(fd, 0o400)
        frozen = self.check(active=False, mode=0o400)
        source = self.read(_SOURCE)  # Closing the writer may checkpoint later commits.
        _check_image(source, wal=True)
        _require(self.read(_COPY) == after, "copy_image_changed")
        _require(self.check(active=False, mode=0o400) == frozen, "fixture_changed")
        return _sha256(source)


def _check_image(raw, *, wal):
    version = b"\x02\x02" if wal else b"\x01\x01"
    _require(len(raw) >= 100 and raw[:16] == b"SQLite format 3\0" and raw[18:20] == version,
             "unsupported_wal_image" if wal else "unsupported_image_header")
    page_size = int.from_bytes(raw[16:18], "big")
    if page_size == 1:
        page_size = 65536
    pages = int.from_bytes(raw[28:32], "big")
    _require(512 <= page_size <= 65536 and not page_size & (page_size - 1)
             and page_size * pages == len(raw), "unsupported_image_size")


def _view(db):
    size = (db.execute("PRAGMA main.page_size").fetchone()[0]
            * db.execute("PRAGMA main.page_count").fetchone()[0])
    _require(0 < size <= _MAX_IMAGE, "image_size_limit")
    raw = db.serialize()
    _require(len(raw) == size, "image_read_changed")
    return raw


def _configure(db):
    db.enable_load_extension(False)
    db.execute("PRAGMA trusted_schema=OFF")
    db.execute("PRAGMA temp_store=MEMORY")


def _connect(stack, path, mode):
    db = sqlite3.connect(path.as_uri() + "?mode=" + mode, uri=True, isolation_level=None)
    stack.callback(db.close)
    _configure(db)
    return db


def _check_writer(writer, transaction):
    _require(writer.in_transaction is transaction, "fixture_transaction_state")
    _require(writer.execute("PRAGMA journal_mode").fetchone() == ("wal",)
             and writer.execute("PRAGMA wal_autocheckpoint").fetchone() == (0,)
             and writer.execute("PRAGMA query_only").fetchone() == (0,), "fixture_wal_state")


def _prepare(attempt, writer, write_fixture, phase):
    def stage(name):
        try:
            write_fixture(name, writer)
        except Exception:
            raise BackupError("fixture_writer_failed") from None
        _check_writer(writer, name == "pending")
        attempt.check()

    _require(writer.execute("PRAGMA journal_mode=WAL").fetchone() == ("wal",),
             "fixture_wal_state")
    writer.execute("PRAGMA wal_autocheckpoint=0")
    stage("checkpoint")
    _require(writer.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchall() == [(0, 0, 0)],
             "checkpoint_failed")
    checkpoint = attempt.read(_SOURCE)
    _check_image(checkpoint, wal=True)
    _require(_view(writer) == checkpoint, "source_checkpoint_changed")
    baseline = _projection(writer, phase)

    stage("committed")
    wal = os.stat(_SOURCE + "-wal", dir_fd=attempt.directory, follow_symlinks=False)
    _require(wal.st_size > 32, "committed_wal_missing")
    _require(wal.st_size <= _MAX_IMAGE, "unsupported_wal_sidecar")
    _require(attempt.read(_SOURCE) == checkpoint, "source_checkpoint_changed")
    committed = _view(writer)
    _require(committed != checkpoint and _projection(writer, phase) != baseline,
             "committed_projection_unchanged")

    stage("pending")
    _require(_view(writer) != committed, "pending_image_unchanged")
    return checkpoint, committed


def _begin_snapshot(reader):
    reader.execute("PRAGMA query_only=ON")
    _require(reader.execute("PRAGMA query_only").fetchone() == (1,), "query_only_required")
    _require(reader.execute("PRAGMA journal_mode").fetchone() == ("wal",), "source_wal_required")
    reader.execute("BEGIN")
    # BEGIN alone is deferred. Pin the snapshot before creating the destination.
    _require(reader.execute("SELECT count(*) FROM main.sqlite_schema").fetchone()[0] > 0
             and reader.in_transaction, "reader_snapshot_failed")


def _progress(status, remaining, total):
    # Python's backup loop otherwise retries SQLITE_BUSY/LOCKED indefinitely.
    _require(status in (sqlite3.SQLITE_OK, sqlite3.SQLITE_DONE), "sqlite_backup_failed")


def _backup(reader, destination):
    reader.backup(destination, progress=_progress)


def _projection(source, phase):
    with closing(sqlite3.connect(":memory:", isolation_level=None)) as memory:
        _configure(memory)
        if type(source) is bytes:
            memory.deserialize(source)  # Only the checked rollback image.
        else:
            source.backup(memory, progress=_progress)
        memory.execute("PRAGMA main.locking_mode=EXCLUSIVE")
        memory.execute("PRAGMA query_only=ON")
        memory.execute("BEGIN")
        doc = adapter.extract_projection(memory, phase=phase, schema_mode=_PHASES[phase])
        return oracle.canonical_json_bytes(doc)


def _delete_journal_mode(db):
    return db.execute("PRAGMA journal_mode=DELETE").fetchone()


def _inspect_copy(attempt, db, phase, expected, *, wal):
    raw = attempt.read(_COPY)
    _check_image(raw, wal=wal)
    _require(_view(db) == raw, "copy_serialization_mismatch")
    _require(db.execute("PRAGMA integrity_check").fetchall() == [("ok",)],
             "backup_integrity_failed")
    projection = _projection(db if wal else raw, phase)
    _require(projection == expected,
             "before_projection_mismatch" if wal else "after_projection_mismatch")
    return raw, _sha256(projection)


def _probe(attempt, write_fixture, phase, expected):
    with ExitStack() as connections:
        source = attempt.create(_SOURCE)
        writer = _connect(connections, source, "rw")
        checkpoint, committed = _prepare(attempt, writer, write_fixture, phase)
        reader = _connect(connections, source, "ro")
        _begin_snapshot(reader)
        destination = _connect(connections, attempt.create(_COPY), "rw")

        def check_source():
            _check_writer(writer, True)
            _require(reader.in_transaction and reader.execute("PRAGMA query_only").fetchone() == (1,),
                     "reader_transaction_lost")
            attempt.check()
            main = attempt.read(_SOURCE)
            _require(main == checkpoint, "source_checkpoint_changed")
            return _sha256(main)

        before_backup = check_source()
        _backup(reader, destination)
        after_backup = check_source()
        # SQLite can change the schema cookie in a backup. Compare the reader
        # to the committed writer view, not to the destination's file hash.
        snapshot = _view(reader)
        _require(snapshot == committed, "reader_snapshot_mismatch")
        projection = _projection(reader, phase)
        _require(projection == expected, "snapshot_projection_mismatch")
        before, pre_hash = _inspect_copy(attempt, destination, phase, expected, wal=True)
        _require(_delete_journal_mode(destination) == ("delete",)
                 and destination.execute("PRAGMA journal_mode").fetchone() == ("delete",),
                 "journal_mode_switch_failed")
        check_source()
        after, post_hash = _inspect_copy(attempt, destination, phase, expected, wal=False)
        check_source()
        reader.rollback()
        writer.rollback()
        _require(not reader.in_transaction and not writer.in_transaction, "rollback_failed")

    final_hash = attempt.freeze(after)
    return {
        "schema": "vhm-private-backup-probe-v1",
        "diagnostic_ok": True,
        "scope": "synthetic_legacy_sqlite_backup_projection_only",
        "phase": phase,
        "source_checkpoint_sha256": _sha256(checkpoint),
        "source_before_backup_sha256": before_backup,
        "source_after_backup_sha256": after_backup,
        "source_snapshot_sha256": _sha256(snapshot),
        "source_final_sha256": final_hash,
        "copy_before_switch_sha256": _sha256(before),
        "copy_after_switch_sha256": _sha256(after),
        "copy_before_switch_header_18_19": before[18:20].hex(),
        "copy_after_switch_header_18_19": after[18:20].hex(),
        "copy_before_switch_bytes": len(before),
        "copy_after_switch_bytes": len(after),
        "copy_before_switch_integrity_ok": True,
        "copy_after_switch_integrity_ok": True,
        "projection_snapshot_sha256": _sha256(projection),
        "projection_before_switch_sha256": pre_hash,
        "projection_after_switch_sha256": post_hash,
        "expected_projection_sha256": _sha256(expected),
        "fingerprint_byte_parity_proved": False,
        "authenticated_capture": False,
        "rust_transaction_proved": False,
        "handler_proved": False,
        "writer_exclusivity_proved": False,
        "scheduler_proved": False,
        "binary_proved": False,
        "rollout_proved": False,
        "release_approved": False,
    }


def probe_synthetic_backup(write_fixture, *, phase, expected, expected_sha256):
    """Check one synthetic WAL snapshot and two formats of its private copy.

    ``phase`` selects legacy-v19-before or legacy-v19-initialized. Supply the
    independently expected canonical projection bytes for that committed state
    (up to 4 MiB) and their SHA-256 pin before writing. Each inspected database
    image is limited to 8 MiB. No partial result on failure.
    """
    _require(callable(write_fixture), "fixture_writer_required")
    _require(type(phase) is str and phase in _PHASES, "unsupported_phase")
    _require(type(expected) is bytes and 0 < len(expected) <= _MAX_EXPECTED,
             "unsupported_expected")
    _require(type(expected_sha256) is str and re.fullmatch("[0-9a-f]{64}", expected_sha256),
             "invalid_digest")
    _require(_sha256(expected) == expected_sha256, "input_digest_mismatch")
    _require(all(hasattr(sqlite3.Connection, method) for method in
                 ("backup", "deserialize", "serialize", "enable_load_extension")),
             "sqlite_backup_unavailable")
    try:
        document = oracle.decode_canonical_projection(expected)
        _require(document.get("phase") == phase, "wrong_projection_phase")
        with ExitStack() as stack:
            return _probe(_Attempt(stack), write_fixture, phase, expected)
    except (oracle.OracleError, adapter.ProjectionError) as error:
        raise BackupError(str(error)) from None
    except sqlite3.Error:
        raise BackupError("sqlite_backup_failed") from None
    except OSError:
        raise BackupError("backup_io_failed") from None
