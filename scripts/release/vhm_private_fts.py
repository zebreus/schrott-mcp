"""Check the FTS and ledger object inventory of a synthetic VHM v19 catalog.

Only trusted caller-owned UTF-8 :memory: fixtures in a query-only read
transaction with default conversions and no attached databases or TEMP objects
are in scope. This reads schema metadata only; it does not open or modify a
DB, execute its DDL, read FTS shadow data, extract a projection or run any
writer. The connection checks catch accidental misuse, not a deliberately
reconfigured temporary DB, caller hooks or a hostile SQLite input.

Passing does not validate the rest of the catalog, the FTS index contents,
snapshot identity or any actual Rust handler/recording or release. No CLI,
caller-supplied DDL or pins, or integration with other verifiers.
"""

import hashlib
import sqlite3


class FtsSchemaError(ValueError):
    """Fixed refusal code; no database content is returned."""


# (type, tbl_name, SHA-256 of exact stored UTF-8 sqlite_schema.sql bytes).
# Derived by applying the versioned SCHEMA and TRIGGERS in
# crates/store/src/public/traders.rs to a blank fixture, not from an observed DB.
_FTS_OBJECTS = {
    "traders_fts": ("table", "traders_fts",
                    "eb66e1d5e815623741cae64a9a0f20f591f038950510d073ebb9577dda60c9c1"),
    "traders_ai": ("trigger", "traders",
                   "e6370e0977ecd28f104d48f475d1597f30c861696ef444219345c9356032b772"),
    "traders_ad": ("trigger", "traders",
                   "8940ae454c0e441bc2b877429a2f2027dc592e3c163ce541cdf23ce698489216"),
    "traders_au": ("trigger", "traders",
                   "0f7bfb67b89f477572a4f445813583a2c4c21c266fb400ab750a6a331c1b10b5"),
}
# The two role markers have their own pins from vhm_hartmetall.rs::SCHEMA.
_LEDGER_OBJECTS = {
    "vhm_hartmetall_snapshots": ("table", "vhm_hartmetall_snapshots",
                                 "249de19315b53c22fa32f1e186dd97ecc5d190c13b2b0790ac053349c7a9b73d"),
    "idx_prices_vhm_history_semantic_owner": ("index", "prices",
                                             "0df571176e7a66e5890a4de9d8354ff27f7a3ea663154a180f44e2bce4927bfa"),
}
_OBJECT_NAMES = (*_FTS_OBJECTS, *_LEDGER_OBJECTS)
_MAX_DDL_BYTES = 4096


def _require(condition, code):
    if not condition:
        raise FtsSchemaError(code) from None


def _check_connection(db):
    _require(db.row_factory is None and db.text_factory is str, "unsupported_conversion")
    _require(db.in_transaction and db.execute("PRAGMA query_only").fetchone() == (1,),
             "query_only_transaction_required")
    databases = db.execute("PRAGMA database_list").fetchall()
    _require((0, "main", "") in databases and all(
        name in ("main", "temp") and path == "" for _, name, path in databases
    ), "memory_fixture_required")
    _require(db.execute("PRAGMA main.journal_mode").fetchone() == ("memory",)
             and db.execute("PRAGMA main.locking_mode").fetchone() == ("exclusive",),
             "memory_fixture_required")
    _require(db.execute("PRAGMA temp_store").fetchone() == (2,), "memory_temp_required")
    _require(db.execute("PRAGMA main.encoding").fetchone() == ("UTF-8",), "utf8_required")
    _require(db.execute("PRAGMA trusted_schema").fetchone() == (0,)
             and db.execute("PRAGMA writable_schema").fetchone() == (0,), "schema_settings")
    _require(db.execute("SELECT 1 FROM temp.sqlite_schema LIMIT 1").fetchone() is None,
             "temp_objects_present")
    _require(db.execute("PRAGMA main.user_version").fetchone() == (19,),
             "unsupported_user_version")


def _check_objects(db, phase):
    expected = _FTS_OBJECTS if phase == "before" else _FTS_OBJECTS | _LEDGER_OBJECTS
    placeholders = ",".join("?" for _ in _OBJECT_NAMES)
    # Include every persistent trigger, not just ones on traders. Include every
    # reserved name regardless of type or case, even if it should be absent.
    # Select one excess row so a limit cannot hide a disallowed object.
    rows = db.execute(
        "SELECT name, type, tbl_name, CASE WHEN length(CAST(sql AS BLOB)) <= ? "
        "THEN CAST(sql AS BLOB) END FROM main.sqlite_schema "
        f"WHERE type='trigger' OR name COLLATE NOCASE IN ({placeholders}) LIMIT ?",
        (_MAX_DDL_BYTES, *_OBJECT_NAMES, len(expected) + 1),
    ).fetchall()
    _require(len(rows) == len(expected), "unexpected_schema_objects")
    seen = set()
    for name, kind, table, ddl in rows:
        _require(name in expected and name not in seen and type(ddl) is bytes
                 and (kind, table, hashlib.sha256(ddl).hexdigest()) == expected[name],
                 "unexpected_schema_objects")
        seen.add(name)


def check_synthetic_fts_schema(db, *, phase):
    """Return None on the exact inventory, or raise FtsSchemaError.

    ``before`` requires both ledger objects absent; ``after`` requires both
    pinned objects. Both require user_version 19, the pinned FTS5 declaration
    and exactly the three pinned persistent triggers. The caller retains the
    connection and its transaction. The catalog query limits matching rows
    and returned DDL sizes, not SQLite's CPU or working memory.
    """
    _require(type(db) is sqlite3.Connection, "connection_required")
    _require(type(phase) is str and phase in ("before", "after"), "unsupported_phase")
    try:
        _check_connection(db)
        _check_objects(db, phase)
    except (sqlite3.Error, UnicodeError):
        raise FtsSchemaError("sqlite_schema_check_failed") from None
