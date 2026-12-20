"""Read-only check of one proposed *private* v19 transition, before any boot.

Inputs are trusted, committed, self-contained SQLite backup images in rollback
format, never live files, paths, or connections. The caller must independently
pin the private images. No writer, CLI, automatic exception to the seed probe,
production authorization or proof of historical trader identity.
"""

from contextlib import closing, contextmanager
from datetime import datetime
import hashlib
from itertools import zip_longest
import json
import re
import sqlite3


# Full ordered SELECT rowid,* from the 16 October provenance investigation.
_ORPHANS = "46d926ee52be0571775a9cbfbf6a7d0dde62e37e315fa0940baa99c4b68c3d29"
# 20 December: the corresponding (material ID, slug) pairs and the complete
# legacy schema (including the old staging table). Tests reconstruct the DDL
# from the Store sources. A migration or a different layout needs new review.
_MATERIALS = "61a03796eeddc3e74b4f86f385eafac6aa64deda38bc8d793f3d35700fdd1224"
_SCHEMA = "4e6a7b9ccdf0caa3285770fa1f07bc3252932d8eed5914b903856a1b9a495f8d"
_ORPHAN_TIME = "2026-09-29T13:16:25.493609987+00:00"
_CANONICAL = (434, "bb-schoneiche-hein-schrotthandel", "2026-09-27T12:34:13.488753536+00:00")
_OLD_SLUG = "be-sitz-schoneiche-hein-schrotthandel"
_REFERENCES = ("prices", "current_prices", "current_prices_new", "hofmann_tin_cutovers",
               "source_article_snapshots", "article_acceptance_owners")
_ROWID_TABLES = (*_REFERENCES, "trader_materials", "traders", "materials", "sqlite_sequence",
                 "traders_fts_data", "traders_fts_docsize")
_WITHOUT_ROWID = {"traders_fts_config": "k", "traders_fts_idx": "segid, term"}


def _require(condition, code):
    if not condition:
        raise ValueError(code)


def _digest(rows):
    try:
        raw = json.dumps(rows, ensure_ascii=False, separators=(",", ":")).encode()
    except (TypeError, UnicodeError):
        raise ValueError("unexpected_storage_class") from None
    return hashlib.sha256(raw).hexdigest()


@contextmanager
def _private_image(raw, pin):
    _require(type(raw) is bytes and 100 <= len(raw) <= 256 * 1024**2, "unsupported_image")
    _require(type(pin) is str and hashlib.sha256(raw).hexdigest() == pin, "image_pin_mismatch")
    page_size = int.from_bytes(raw[16:18], "big")
    if page_size == 1:
        page_size = 65536
    _require(raw[:16] == b"SQLite format 3\0" and raw[18:20] == b"\x01\x01"
             and 512 <= page_size <= 65536 and not page_size & (page_size - 1)
             and page_size * int.from_bytes(raw[28:32], "big") == len(raw), "unsupported_image")
    try:
        with closing(sqlite3.connect(":memory:", isolation_level=None)) as db:
            db.execute("PRAGMA trusted_schema=OFF")
            db.execute("PRAGMA temp_store=MEMORY")
            db.deserialize(raw)
            db.execute("PRAGMA query_only=ON")
            db.execute("BEGIN")
            _require(db.execute("PRAGMA query_only").fetchone() == (1,)
                     and db.execute("PRAGMA main.user_version").fetchone() == (19,)
                     and db.execute("PRAGMA main.application_id").fetchone() == (0,)
                     and db.execute("PRAGMA main.encoding").fetchone() == ("UTF-8",), "unsupported_catalog")
            schema = db.execute("SELECT type,name,tbl_name,sql FROM main.sqlite_schema ORDER BY type,name").fetchall()
            _require(_digest(schema) == _SCHEMA, "unexpected_schema")
            stored = {name for _, name, kind, *_ in db.execute("PRAGMA main.table_list")
                      if kind in ("table", "shadow") and name != "sqlite_schema"}
            _require(stored == set(_ROWID_TABLES) | _WITHOUT_ROWID.keys(), "incomplete_table_scope")
            _require(db.execute("PRAGMA main.integrity_check").fetchall() == [("ok",)], "integrity_check_failed")
            yield db
    except (sqlite3.Error, UnicodeError):
        raise ValueError("private_image_read_failed") from None


def _newer(value):
    # Compare only calendar-valid, fixed-width nanosecond UTC text. Truncating
    # to Python datetime precision would lose the final three digits.
    if type(value) is not str or not re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{9}\+00:00", value, re.ASCII):
        return False
    try:
        datetime.fromisoformat(value)
    except ValueError:
        return False
    return value > _ORPHAN_TIME


def _check_source(db):
    rows = db.execute("SELECT rowid,* FROM main.trader_materials NOT INDEXED "
                      "WHERE trader_id=15757 ORDER BY rowid").fetchall()
    _require(len(rows) == 24 and _digest(rows) == _ORPHANS, "historical_rows_changed")
    expected = [("trader_materials", n, "traders", 1) for n in range(1070, 1094)]
    _require(sorted(db.execute("PRAGMA main.foreign_key_check")) == expected, "unexpected_foreign_keys")
    identities = db.execute("SELECT id,slug,first_seen_at FROM main.traders NOT INDEXED "
                            "WHERE id IN (434,15757) OR slug IN (?,?)", (_CANONICAL[1], _OLD_SLUG)).fetchall()
    _require(identities == [_CANONICAL], "identity_changed")
    for table in _REFERENCES:
        linked = db.execute(f"SELECT 1 FROM main.{table} NOT INDEXED "
                            "WHERE trader_id=15757 OR typeof(trader_id)!='integer' LIMIT 1").fetchone()
        _require(linked is None, "unexpected_trader_reference")

    covered = db.execute("""
        SELECT m.id, m.slug, n.accepts, n.observed_at, n.updated_at, n.valid_from, n.valid_to,
               typeof(n.conditions), owner.trader_id
        FROM main.trader_materials AS old NOT INDEXED
        JOIN main.materials AS m ON m.id=old.material_id
        JOIN main.trader_materials AS n ON n.trader_id=434 AND n.material_id=m.id
        LEFT JOIN main.article_acceptance_owners AS owner ON owner.trader_id=434 AND owner.material_id=m.id
        WHERE old.trader_id=15757 ORDER BY m.id
    """).fetchall()
    _require(len(covered) == 24 and _digest([r[:2] for r in covered]) == _MATERIALS, "material_coverage_changed")
    for _, _, accepts, observed, updated, start, end, conditions_type, owner in covered:
        _require(type(accepts) is int and accepts == 1 and _newer(observed) and observed == updated
                 and start is None and end is None and conditions_type == "text" and owner is None,
                 "canonical_acceptance_changed")
    return {"orphan_acceptances": len(rows), "covered_by_newer_acceptances": len(covered)}


def _compare_rows(before, after, table):
    # All table names and ordering keys are constants from the reviewed layout.
    projection, order = ("*", _WITHOUT_ROWID[table]) if table in _WITHOUT_ROWID else ("rowid,*", "rowid")
    sql = f"SELECT {projection} FROM main.{table} NOT INDEXED"
    # Only after pinning the complete old set, not just its IDs or row count.
    keep = " WHERE trader_id IS NOT 15757" if table == "trader_materials" else ""
    left = before.execute(f"{sql}{keep} ORDER BY {order}")
    right = after.execute(f"{sql} ORDER BY {order}")
    count = 0
    for a, b in zip_longest(left, right):
        _require(a is not None and b is not None and a == b and all(
            type(x) is type(y) and (type(x) is not float or x.hex() == y.hex())
            for x, y in zip(a, b, strict=True)), f"unexpected_delta:{table}")
        count += 1
    return count


def _typed(value):
    # Python's default SQLite mapping preserves the five storage classes.
    if value is None:
        return ["null"]
    if type(value) is int:
        return ["integer", str(value)]
    if type(value) is float:
        return ["real", value.hex()]
    if type(value) is str:
        return ["text", value]
    if type(value) is bytes:
        return ["blob", value.hex()]
    raise ValueError("unexpected_storage_class")


def logical_state_digest(raw, *, sha256):
    """Digest a pinned legacy image's logical state, not its physical layout.

    Includes schema text, all stored tables, types/rowids and catalog PRAGMAs.
    Excludes schema_version, header counters, root pages and free space. This
    neither checks source eligibility nor proves a migration or FTS semantics.
    """
    with _private_image(raw, sha256) as db:
        digest = hashlib.sha256()

        def add(record):
            digest.update(json.dumps(record, ensure_ascii=False, separators=(",", ":")).encode())
            digest.update(b"\n")

        add(["format", "schrott-mcp/orphan-acceptances/logical-state/v1"])
        for pragma in ("user_version", "application_id", "encoding"):
            add(["pragma", pragma, db.execute(f"PRAGMA main.{pragma}").fetchone()[0]])
        add(["schema", db.execute("SELECT type,name,tbl_name,sql FROM main.sqlite_schema "
                                 "ORDER BY type,name").fetchall()])
        for table in (*_ROWID_TABLES, *_WITHOUT_ROWID):
            projection, order = ("*", _WITHOUT_ROWID[table]) if table in _WITHOUT_ROWID else ("rowid,*", "rowid")
            cursor = db.execute(f"SELECT {projection} FROM main.{table} NOT INDEXED ORDER BY {order}")
            # Cursor labels for INTEGER PRIMARY KEY aliases depend on SQLite's
            # short_column_names setting. Bind the fixed projection instead;
            # column definitions are already bound by the exact schema text.
            add(["table", table, projection])
            count = 0
            for row in cursor:
                add(["row", [_typed(value) for value in row]])
                count += 1
            add(["end", count])
        return digest.hexdigest()


def verify_private_source(raw, *, sha256):
    """Check eligibility of a pinned legacy backup for the private simulation only."""
    with _private_image(raw, sha256) as db:
        return {**_check_source(db), "before_sha256": sha256, "release_authorized": False}


def verify_private_transition(before, after, *, before_sha256, after_sha256):
    """Recheck the source, then require exactly the proposed 24-row logical delta."""
    with _private_image(before, before_sha256) as old, _private_image(after, after_sha256) as new:
        source = _check_source(old)
        _require(new.execute("PRAGMA main.foreign_key_check").fetchone() is None, "foreign_keys_after")
        counts = {table: _compare_rows(old, new, table) for table in (*_ROWID_TABLES, *_WITHOUT_ROWID)}
        return {**source, "removed_acceptances": source["orphan_acceptances"],
                "foreign_key_violations_after": 0, "rows_after": counts,
                "before_sha256": before_sha256, "after_sha256": after_sha256, "release_authorized": False}
