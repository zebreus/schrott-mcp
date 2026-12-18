"""Offline VHM diagnostic for two trusted synthetic SQLite serialize() images.

Only legacy-v19-before -> legacy-v19-initialized. The caller supplies immutable
images of committed, self-contained synthetic databases and canonical JSON
expectations, with a SHA-256 pin per role. Matching pins identify the supplied
bytes, not their origin. No paths, caller connections, sidecar acquisition,
manifest, Rust writer, CLI or release integration. Never pass database files or
untrusted SQLite inputs: header checks do not prove integrity, cleanliness or
absence of an external journal. Assumes a trusted interpreter and SQLite build.
"""

from contextlib import closing
import hashlib
import sqlite3

from . import vhm_private_oracle as oracle
from . import vhm_private_sqlite as adapter


class ImageError(ValueError):
    """Fixed refusal code; a failed check returns no partial projections."""


_MAX_IMAGE = 8 * 1024 * 1024
_MAX_EXPECTED = 4096


def _check_pin(data, digest, limit):
    if type(data) is not bytes or not 0 < len(data) <= limit:
        raise ImageError("unsupported_input")
    if type(digest) is not str or hashlib.sha256(data).hexdigest() != digest:
        raise ImageError("input_digest_mismatch")


def _check_image(raw):
    # Only ordinary rollback-format SQLite pages, not WAL-mode main files.
    if len(raw) < 100 or raw[:16] != b"SQLite format 3\0" or raw[18:20] != b"\x01\x01":
        raise ImageError("unsupported_image_header")
    page_size = int.from_bytes(raw[16:18], "big")
    if page_size == 1:
        page_size = 65536
    pages = int.from_bytes(raw[28:32], "big")
    if (not 512 <= page_size <= 65536 or page_size & (page_size - 1)
            or page_size * pages != len(raw)):
        raise ImageError("unsupported_image_size")


def _projection(raw, phase, schema_mode):
    with closing(sqlite3.connect(":memory:", isolation_level=None, detect_types=0)) as db:
        if not hasattr(db, "deserialize") or not hasattr(db, "enable_load_extension"):
            raise ImageError("sqlite_image_unavailable")
        db.enable_load_extension(False)
        db.execute("PRAGMA trusted_schema=OFF")
        db.execute("PRAGMA temp_store=MEMORY")
        db.deserialize(raw)
        db.execute("PRAGMA main.locking_mode=EXCLUSIVE")
        db.execute("PRAGMA query_only=ON")
        db.execute("BEGIN")
        return adapter.extract_projection(db, phase=phase, schema_mode=schema_mode)


def verify_legacy_images(before, after, expected, *, before_sha256, after_sha256, expected_sha256):
    """Check a synthetic image pair, returning only the oracle's diagnostic.

    Both images are bounded at 8 MiB each; the expected canonical UTF-8 JSON
    object is bounded at 4 KiB. Requires sqlite3 deserialize and extension
    control support. No caller-supplied SQL, paths, schema modes or connections.
    """
    _check_pin(before, before_sha256, _MAX_IMAGE)
    _check_pin(after, after_sha256, _MAX_IMAGE)
    _check_pin(expected, expected_sha256, _MAX_EXPECTED)
    _check_image(before)
    _check_image(after)
    try:
        # The decoder checks canonical object bytes; verify_transition checks
        # the distinct expected-quotes schema, not a projection schema here.
        quotes = oracle.decode_canonical_projection(expected)
        old = _projection(before, "before", "legacy-v19-before")
        new = _projection(after, "after", "legacy-v19-initialized")
        return oracle.verify_transition(old, new, quotes)
    except (oracle.OracleError, adapter.ProjectionError) as error:
        raise ImageError(str(error)) from None
    except sqlite3.Error:
        raise ImageError("sqlite_image_unavailable") from None
