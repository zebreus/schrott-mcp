"""Typed read-only projection of one trusted synthetic v19 SQLite snapshot.

The caller supplies immutable rollback-format image bytes of a self-created
synthetic database (never a production file, never a path) together with a
SHA-256 pin. The image is deserialized into a module-owned :memory: database;
the caller's bytes are never opened, checkpointed or written. This path is
intentionally separate from vhm_private_images: the 8 MiB image limit and the
blanket trigger refusal there and in vhm_private_sqlite.extract_projection are
unchanged. Here a larger bounded image is accepted only after
vhm_private_fts has pinned, in the same query-only read transaction, the exact
FTS5 declaration, the three persistent triggers and the ledger role for the
phase; the typed projection then runs with the adapter's unchanged
schema/type/scope/text/row limits (the adapter's private entry point
re-validates the inventory itself before reading), and the FTS inventory is
re-checked before returning. Within that transaction, SQLite's serialization
of ``main`` must equal the entire pinned input byte-for-byte both before the
inventory/projection reads and after the final inventory check. Equal scoped
projections cannot hide a substituted image, including foreign-row changes.
The fresh owned connection must also report zero DML changes at both points:
serialization alone can miss uncommitted dirty pager pages. The counter
reports counted row changes, not all mutations (for example DDL or incremental
BLOB writes). This adds two bounded full-image copies, not a SQLite
working-memory limit.

``extract_pager_projection`` additionally compares every page returned by
SQLite's optional sqlite_dbpage module to the pinned image at both points.
These are explicit SQL reads of the pager view, which can differ from the
serialization for dirty pages. They do not trace the pages used by other
SELECTs or detect changes undone between checks. No fallback to the original
serialization-only reader if the module is absent or a scan fails.

Only the legacy v19 roles are in scope: phase ``before`` requires the ledger
and index absent, phase ``after`` requires both pinned objects.
``rust-fresh`` is not accepted. Passing identifies the supplied bytes by pin;
it does not authenticate their origin, trace which pages SQLite read, prove
file-backed snapshot identity or continuous writer exclusivity, validate FTS
index contents, or prove any Rust handler/recording, capture, activation or
release step. Serialization equality and zero counted row changes are point
observations, not proof of which pages the projection read, absence of all
mutations, or evidence about inodes, aliases or sidecars. No CLI,
paths, caller connections, sidecars, DDL execution from the image, or release
integration.
"""

from contextlib import closing
import hashlib
import sqlite3

from . import vhm_private_fts as fts_contract
from . import vhm_private_sqlite as adapter


class SnapshotError(ValueError):
    """Fixed refusal code; a failed check returns no partial projection."""


_MAX_IMAGE = 64 * 1024 * 1024
_PHASES = {"before": "legacy-v19-before", "after": "legacy-v19-initialized"}


def _require(condition, code):
    if not condition:
        raise SnapshotError(code) from None


def _check_image(raw):
    # Only ordinary rollback-format SQLite pages, as in vhm_private_images.
    if len(raw) < 100 or raw[:16] != b"SQLite format 3\0" or raw[18:20] != b"\x01\x01":
        raise SnapshotError("unsupported_image_header")
    page_size = int.from_bytes(raw[16:18], "big")
    if page_size == 1:
        page_size = 65536
    pages = int.from_bytes(raw[28:32], "big")
    if (not 512 <= page_size <= 65536 or page_size & (page_size - 1)
            or page_size * pages != len(raw)):
        raise SnapshotError("unsupported_image_size")
    return page_size


def _check_pager(db, raw, page_size):
    # Use the built-in eponymous table only, never a catalog object. Bound
    # the scan to one excess row, not a prefix that could hide extra pages.
    pages = len(raw) // page_size
    expected = memoryview(raw)
    seen = 0
    try:
        _require(db.in_transaction and db.execute("PRAGMA query_only").fetchone() == (1,),
                 "query_only_transaction_required")
        shadow = db.execute("SELECT 1 FROM main.sqlite_schema "
                            "WHERE name='sqlite_dbpage' COLLATE NOCASE LIMIT 1").fetchone()
        _require(shadow is None, "snapshot_pager_shadowed")
        rows = db.execute("SELECT pgno, data FROM main.sqlite_dbpage('main') "
                          "ORDER BY pgno LIMIT ?", (pages + 1,))
        for row in rows:
            _require(type(row) is tuple and len(row) == 2, "snapshot_pager_mismatch")
            number, data = row
            offset = seen * page_size
            _require(seen < pages and type(number) is int and number == seen + 1
                     and type(data) is bytes and len(data) == page_size
                     and data == expected[offset:offset + page_size], "snapshot_pager_mismatch")
            seen += 1
        _require(seen == pages, "snapshot_pager_mismatch")
    except sqlite3.Error:
        pass
    else:
        return
    # Raise outside the handler: `from None` alone only hides the SQLite
    # exception in the traceback, but leaves it in __context__.
    raise SnapshotError("snapshot_pager_unavailable") from None


def _check_view(db, raw, page_size, require_pager):
    # Absolute zero on this fresh owned connection. An unchanged counter is
    # not enough, and serialize alone can miss dirty uncommitted pager pages.
    _require(db.total_changes == 0, "snapshot_write_detected")
    _require(db.serialize(name="main") == raw, "snapshot_image_mismatch")
    if require_pager:
        _check_pager(db, raw, page_size)


def extract_snapshot_projection(raw, *, phase, sha256):
    """Return the typed projection of one pinned synthetic snapshot image.

    ``raw`` must be exact ``bytes`` of at most 64 MiB whose SHA-256 equals
    ``sha256``; the header must describe a complete rollback-format database
    of exactly that length. ``phase`` is ``before`` or ``after`` and selects
    the matching legacy v19 role. The image is read in one owned query-only
    transaction: exact SQLite serialization, FTS/ledger inventory, typed
    projection, FTS inventory again, then exact serialization again. Any image
    mismatch raises ``snapshot_image_mismatch``; counted row changes raise
    ``snapshot_write_detected`` first; unavailable serialization raises
    ``sqlite_image_unavailable``. Failures are ``SnapshotError`` with a
    fixed code and no partial result; the input bytes are never modified.
    This original reader does not scan the SQL pager view.
    """
    return _extract_snapshot(raw, phase, sha256, require_pager=False)


def extract_pager_projection(raw, *, phase, sha256):
    """Apply the snapshot contract plus two mandatory SQL pager scans.

    Same trusted synthetic input and typed result as extract_snapshot_projection.
    Both serialization checks are immediately followed by a streaming comparison
    of every numbered main page in the same transaction. A missing or failed
    sqlite_dbpage query raises SnapshotError(``snapshot_pager_unavailable``);
    shadowing or unequal pages raise ``snapshot_pager_shadowed`` or
    ``snapshot_pager_mismatch``. No extensions are loaded or fallback attempted.
    This observes the pager at the checks, not all intervening reads or writes.
    """
    return _extract_snapshot(raw, phase, sha256, require_pager=True)


def _extract_snapshot(raw, phase, sha256, *, require_pager):
    _require(type(raw) is bytes and 0 < len(raw) <= _MAX_IMAGE, "unsupported_input")
    _require(type(sha256) is str and hashlib.sha256(raw).hexdigest() == sha256,
             "input_digest_mismatch")
    _require(type(phase) is str and phase in _PHASES, "unsupported_phase")
    page_size = _check_image(raw)
    try:
        with closing(sqlite3.connect(
                ":memory:", isolation_level=None, detect_types=0)) as db:
            if not all(hasattr(db, name) for name in (
                    "deserialize", "serialize", "enable_load_extension")):
                raise SnapshotError("sqlite_image_unavailable")
            db.enable_load_extension(False)
            db.execute("PRAGMA trusted_schema=OFF")
            db.execute("PRAGMA temp_store=MEMORY")
            db.deserialize(raw, name="main")
            db.execute("PRAGMA main.locking_mode=EXCLUSIVE")
            db.execute("PRAGMA query_only=ON")
            db.execute("BEGIN")
            _check_view(db, raw, page_size, require_pager)
            fts_contract.check_synthetic_fts_schema(db, phase=phase)
            projection = adapter._extract(
                db, phase, _PHASES[phase], allow_validated_pinned_triggers=True)
            fts_contract.check_synthetic_fts_schema(db, phase=phase)
            _check_view(db, raw, page_size, require_pager)
            return projection
    except SnapshotError:
        raise
    except fts_contract.FtsSchemaError as error:
        raise SnapshotError(str(error)) from None
    except adapter.ProjectionError as error:
        raise SnapshotError(str(error)) from None
    except sqlite3.Error:
        raise SnapshotError("sqlite_image_unavailable") from None
