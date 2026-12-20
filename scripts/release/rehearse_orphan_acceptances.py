"""Private, in-memory rehearsal of the isolated v19 pre-seed step.

Only trusted self-contained backup images as in probe_orphan_acceptances.
The caller must separately retain the original, save and read back the row
archive before rehearsal, and retain the first receipt pin for a repeat.
No paths, caller connections, production writer, CLI or release integration.
The pins identify bytes, not their origin, durability or approval.
"""

from contextlib import closing
import hashlib
import json
import sqlite3

from . import probe_orphan_acceptances as probe


_COLUMNS = ("rowid", "trader_id", "material_id", "accepts", "conditions", "valid_from",
            "valid_to", "observed_at", "updated_at")
_SELECT = "SELECT rowid,* FROM main.trader_materials NOT INDEXED WHERE trader_id=15757 ORDER BY rowid"
_DELETE = """
    DELETE FROM main.trader_materials
    WHERE rowid=? AND trader_id=? AND material_id=? AND accepts=? AND conditions=?
      AND valid_from IS ? AND valid_to IS ? AND observed_at=? AND updated_at=?
      AND trader_id=15757 AND NOT EXISTS (SELECT 1 FROM main.traders WHERE id=15757)
"""


def _encode(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def _sha(raw):
    return hashlib.sha256(raw).hexdigest()


def _archive(rows, before_sha256):
    return _encode({"format": "schrott-mcp/orphan-acceptances/rows/v1",
                    "before_sha256": before_sha256, "columns": _COLUMNS, "rows": rows})


def prepare_private_archive(before, *, before_sha256):
    """Return private archive bytes, never just a list of IDs or a checksum."""
    # Capture in the very same query-only transaction as the eligibility check.
    with probe._private_image(before, before_sha256) as db:
        probe._check_source(db)
        cursor = db.execute(_SELECT)
        if tuple(col[0] for col in cursor.description) != _COLUMNS:
            raise ValueError("unexpected_archive_layout")
        return _archive(cursor.fetchall(), before_sha256)


def _remove_archived_rows(db, before, before_sha256, archive):
    # Both private rehearsals hold BEGIN IMMEDIATE on their own working copy.
    rows = db.execute(_SELECT).fetchall()
    if (db.serialize() != before or len(rows) != 24
            or _archive(rows, before_sha256) != archive):
        raise ValueError("private_source_changed")
    start = db.total_changes
    removed = db.executemany(_DELETE, rows).rowcount
    if (removed != 24 or db.total_changes - start != 24
            or db.execute("PRAGMA main.foreign_key_check").fetchone() is not None):
        raise ValueError("unexpected_removal")
    return removed


def _completed_receipt(before_sha256, archive_sha256, after_sha256):
    return _encode({"format": "schrott-mcp/orphan-acceptances/receipt/v1",
                    "before_sha256": before_sha256, "archive_sha256": archive_sha256,
                    "after_sha256": after_sha256})


def _simulate(before, before_sha256, archive):
    # Only called with the already verified, immutable source and archive.
    try:
        with closing(sqlite3.connect(":memory:", isolation_level=None)) as db:
            db.execute("PRAGMA trusted_schema=OFF")
            db.execute("PRAGMA temp_store=MEMORY")
            db.deserialize(before)
            db.execute("PRAGMA foreign_keys=ON")
            if (db.execute("PRAGMA foreign_keys").fetchone() != (1,)
                    or db.execute("PRAGMA main.journal_mode").fetchone() != ("memory",)
                    or db.execute("PRAGMA database_list").fetchall() != [(0, "main", "")]):
                raise ValueError("unsupported_private_copy")

            for rollback in (True, False):
                with db:
                    db.execute("BEGIN IMMEDIATE")
                    _remove_archived_rows(db, before, before_sha256, archive)
                    if rollback:
                        db.rollback()
                if db.in_transaction or (rollback and db.serialize() != before):
                    raise ValueError("transaction_control_failed")
            return db.serialize()
    except sqlite3.Error:
        raise ValueError("private_rehearsal_failed") from None


def rehearse_private_migration(before, current, *, before_sha256, archive, archive_sha256,
                               completed_receipt_sha256=None):
    """Return (private image, evidence); accept only first run or exact pre-boot replay.

    On first run current must equal before. On repeat supply the *original*
    before and archive, the first result image as current, and the independently
    retained first receipt digest. Missing rows alone never establish success.
    """
    if (type(archive) is not bytes or not 0 < len(archive) <= 64 * 1024
            or type(archive_sha256) is not str or _sha(archive) != archive_sha256):
        raise ValueError("archive_pin_mismatch")
    if prepare_private_archive(before, before_sha256=before_sha256) != archive:
        raise ValueError("archive_source_mismatch")
    if type(current) is not bytes or not 0 < len(current) <= 256 * 1024**2:
        raise ValueError("unsupported_current_image")

    repeat = completed_receipt_sha256 is not None
    if repeat:
        after = current  # No writable connection on this branch.
    else:
        if current != before:
            raise ValueError("first_run_requires_original")
        after = _simulate(before, before_sha256, archive)

    after_sha256 = _sha(after)
    receipt = _sha(_completed_receipt(before_sha256, archive_sha256, after_sha256))
    if repeat and (type(completed_receipt_sha256) is not str or completed_receipt_sha256 != receipt):
        raise ValueError("completed_receipt_mismatch")
    # Even a matching receipt never replaces the full check of both images.
    transition = probe.verify_private_transition(
        before, after, before_sha256=before_sha256, after_sha256=after_sha256)
    return after, {"transition": transition, "archive_sha256": archive_sha256,
                   "receipt_sha256": receipt, "removed_this_run": 0 if repeat else 24,
                   "rollback_verified_this_run": not repeat, "release_authorized": False}


def resume_private_migration(before, current, *, before_sha256, archive, archive_sha256):
    """Re-establish a private pre-boot transition when its byte receipt was lost.

    This is an explicit, read-only recovery check, never a fallback from the
    strict receipt/v1 path. Original and pre-saved archive remain mandatory.
    A recovery/v1 digest binds logical state, NOT the committed image bytes,
    actual transaction, durable storage, writer exclusion or release approval.
    """
    if (type(archive) is not bytes or not 0 < len(archive) <= 64 * 1024
            or type(archive_sha256) is not str or _sha(archive) != archive_sha256):
        raise ValueError("archive_pin_mismatch")
    if prepare_private_archive(before, before_sha256=before_sha256) != archive:
        raise ValueError("archive_source_mismatch")
    if type(current) is not bytes or not 0 < len(current) <= 256 * 1024**2:
        raise ValueError("unsupported_current_image")
    if current == before:
        raise ValueError("recovery_requires_changed_image")

    current_sha256 = _sha(current)
    transition = probe.verify_private_transition(
        before, current, before_sha256=before_sha256, after_sha256=current_sha256)
    logical = probe.logical_state_digest(current, sha256=current_sha256)
    receipt = {"format": "schrott-mcp/orphan-acceptances/recovery/v1",
               "before_sha256": before_sha256, "archive_sha256": archive_sha256,
               "after_logical_sha256": logical}
    return current, {"transition": transition, "archive_sha256": archive_sha256,
                     "recovery_receipt": receipt, "recovery_receipt_sha256": _sha(_encode(receipt)),
                     "removed_this_run": 0, "rollback_verified_this_run": False,
                     "release_authorized": False}
