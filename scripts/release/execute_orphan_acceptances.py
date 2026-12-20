"""Linux file rehearsal of the private, isolated v19 pre-seed step.

Only trusted self-contained backup bytes and a fresh private scratch store.
No production paths, CLI, automatic retries or integration with release gates.
The caller retains both pins independently and owns cleanup, even on failure.

Assumes a trusted local filesystem, fixed mounts, no other writers and a
trusted test checkpoint (observe or stop the process, never change the store).
SQLite opens by name; layout checks are point checks, not a sandbox or proof
of writer exclusion. Successful fsync calls do not prove crash durability.
"""

from contextlib import closing
import os
from pathlib import Path
import re
import secrets
import sqlite3
import stat

from . import probe_orphan_acceptances as probe
from . import rehearse_orphan_acceptances as rehearsal


_BASE = Path("/tmp/opencode")
_DIRS = {"backup", "work", "receipts"}
_SOURCE = "backup/source.db"
_ARCHIVE = "backup/orphan-rows.json"
_WORK = "work/public.db"
_RECEIPT = "receipts/receipt.json"
_RECOVERY = "receipts/recovery.json"
_SAVED = {_SOURCE, _ARCHIVE}
_WITH_WORK = _SAVED | {_WORK}


def _require(condition, code):
    if not condition:
        raise ValueError(code)


def _private_dir(path):
    info = path.lstat()
    return (stat.S_ISDIR(info.st_mode) and info.st_uid == os.geteuid()
            and stat.S_IMODE(info.st_mode) == 0o700)


def _check_root(root):
    # Only an owned, direct child of the fixed scratch directory. In particular
    # reject paths outside it before inspecting any caller-selected directory.
    _require(root.parent == _BASE and root.name != "..", "unsupported_store_root")
    base = _BASE.lstat()
    _require(stat.S_ISDIR(base.st_mode) and base.st_uid == os.geteuid() and not base.st_mode & 0o022
             and _private_dir(root) and root.resolve(strict=True) == root, "unsupported_store_root")


def _check_layout(store, expected):
    _check_root(store.parent)
    _require(re.fullmatch(r"orphan-store-[0-9a-f]{32}", store.name) and _private_dir(store)
             and set(os.listdir(store)) == _DIRS, "unsupported_store")
    found = set()
    for name in _DIRS:
        part = store / name
        _require(_private_dir(part), "unsupported_store_directory")
        found.update(f"{name}/{entry}" for entry in os.listdir(part))
    # In particular, never open a work file with a journal, WAL or SHM sidecar,
    # or infer an interrupted run in the presence of *any* receipt fragments.
    _require(found == expected, "unexpected_store_contents")
    for role in expected:
        info = (store / role).lstat()
        mode = 0o600 if role == _WORK else 0o400
        limit = 256 * 1024**2 if role in (_WORK, _SOURCE) else 64 * 1024
        _require(stat.S_ISREG(info.st_mode) and info.st_uid == os.geteuid() and info.st_nlink == 1
                 and stat.S_IMODE(info.st_mode) == mode and 0 < info.st_size <= limit,
                 "unsupported_store_file")


def _sync(path, flags=os.O_DIRECTORY):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | flags)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def _create(store, role, data):
    path = store / role
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "wb") as out:
        out.write(data)
        out.flush()
        os.fchmod(fd, 0o600 if role == _WORK else 0o400)
        os.fsync(fd)
    _sync(path.parent)
    _require(path.read_bytes() == data, "store_readback_failed")


def prepare_private_store(root):
    """Allocate one new store under an owned 0700 directory in /tmp/opencode."""
    root = Path(root)
    _check_root(root)
    store = root / ("orphan-store-" + secrets.token_hex(16))
    store.mkdir(mode=0o700)
    for name in _DIRS:
        (store / name).mkdir(mode=0o700)
    _sync(store)
    _sync(root)
    _check_layout(store, set())
    return store


def _commit(work, before, before_sha256, archive):
    with closing(sqlite3.connect(work.as_uri() + "?mode=rw", uri=True, isolation_level=None)) as db:
        db.execute("PRAGMA trusted_schema=OFF")
        db.execute("PRAGMA temp_store=MEMORY")
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("PRAGMA synchronous=FULL")
        _require(db.execute("PRAGMA main.journal_mode=DELETE").fetchone() == ("delete",)
                 and db.execute("PRAGMA main.synchronous").fetchone() == (2,)
                 and db.execute("PRAGMA foreign_keys").fetchone() == (1,)
                 and db.execute("PRAGMA database_list").fetchall() == [(0, "main", str(work))],
                 "unsupported_work_database")
        with db:
            db.execute("BEGIN IMMEDIATE")
            removed = rehearsal._remove_archived_rows(db, before, before_sha256, archive)
        _require(not db.in_transaction and db.total_changes == removed, "transaction_control_failed")
    _sync(work, flags=0)
    _sync(work.parent)
    return removed


def _check_files(store, before, archive, after=None):
    _check_layout(store, _SAVED if after is None else _WITH_WORK)
    _require((store / _SOURCE).read_bytes() == before and (store / _ARCHIVE).read_bytes() == archive,
             "backup_changed")
    if after is not None:
        _require((store / _WORK).read_bytes() == after, "work_changed")


def run_private_file_migration(store, *, before, before_sha256, checkpoint=None):
    """Migrate only a new work file. Checkpoints may terminate the test process."""
    store = Path(store)
    _check_layout(store, set())
    archive = rehearsal.prepare_private_archive(before, before_sha256=before_sha256)
    archive_sha256 = rehearsal._sha(archive)
    _create(store, _SOURCE, before)
    _create(store, _ARCHIVE, archive)
    if checkpoint is not None:
        checkpoint("after_backup")
    _check_files(store, before, archive)

    work = store / _WORK
    _create(store, _WORK, before)
    _check_layout(store, _WITH_WORK)
    removed = _commit(work, before, before_sha256, archive)
    _check_layout(store, _WITH_WORK)
    after = work.read_bytes()
    if checkpoint is not None:
        checkpoint("after_commit")
    after_sha256 = rehearsal._sha(after)
    transition = probe.verify_private_transition(
        before, after, before_sha256=before_sha256, after_sha256=after_sha256)
    receipt = rehearsal._completed_receipt(before_sha256, archive_sha256, after_sha256)
    if checkpoint is not None:
        checkpoint("before_receipt")
    _check_files(store, before, archive, after)
    _create(store, _RECEIPT, receipt)
    _check_layout(store, _WITH_WORK | {_RECEIPT})
    return {"transition": transition, "archive_sha256": archive_sha256,
            "receipt_sha256": rehearsal._sha(receipt), "removed_this_run": removed,
            "rollback_verified_this_run": False, "writer_exclusion_proved": False,
            "durability_proved": False, "release_authorized": False}


def resume_private_file_migration(store, *, before_sha256, archive_sha256):
    """Verify a receipt-less pre-boot state against independently retained pins.

    Only the new logical recovery receipt is written. Never open a SQLite
    connection to the work file, re-run the migration or replace any receipt.
    """
    store = Path(store)
    _check_layout(store, _WITH_WORK)
    before = (store / _SOURCE).read_bytes()
    archive = (store / _ARCHIVE).read_bytes()
    after, evidence = rehearsal.resume_private_migration(
        before, (store / _WORK).read_bytes(), before_sha256=before_sha256,
        archive=archive, archive_sha256=archive_sha256)
    _check_files(store, before, archive, after)
    _create(store, _RECOVERY, rehearsal._encode(evidence["recovery_receipt"]))
    _check_layout(store, _WITH_WORK | {_RECOVERY})
    return {**evidence, "writer_exclusion_proved": False, "durability_proved": False}
