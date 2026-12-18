"""Typed SQLite adapter for the private VHM legacy-adoption oracle.

Only trusted caller-owned, UTF-8 :memory: fixtures with default row/text
conversion, memory temp storage, memory journal/exclusive locking and a
query-only read transaction are in scope. ``database_list`` reports an empty
path for both :memory: and an empty-name temporary main database; the
journal/locking checks reject the latter's default file-backed settings.
No database/file opening, CLI, PRAGMA changes, network or transaction
control. Connection checks catch accidental misuse; they cannot authenticate
how a connection was opened (a deliberately reconfigured empty-name
temporary database can mimic those settings through the public sqlite3 API)
or rule out caller-registered SQLite functions, collations, hooks or
converters. No capture, Rust migration, allocator, transaction,
identity-of-source or release proof. No callers in rollout code.

The result has the oracle's projection shape, with raw SQL types preserved.
Neither semantic transition validation nor rejection of unsupported historical
values is done here: pass both complete projections to the separate oracle.
Result limits cause refusal, not truncation. They are not a CPU, SQLite working
memory or hostile database sandbox.
"""

import hashlib
import math
import sqlite3


class ProjectionError(ValueError):
    """Fixed, non-data-bearing refusal code."""


# Exact sqlite_schema.sql hashes for the relevant projection objects only.
# Fresh layouts: crates/store/src/public/{traders,materials,prices,vhm_hartmetall}.rs.
# Legacy layouts: v19 Public schema metadata seen 2026-12-18; prices/traders
# use additive ALTER order. See research/checkin-20261218-1222-owner.md.
_FRESH_SCHEMA = {
    "traders": "18cc415fd4da952bdad10218e61081ec99e0b3e48afeb8e3a29f7321f1bdc2cb",
    "materials": "779c594f7b6bcdc8decf8745bfc4f2e91c3084d49f2cc82c65f66be97c6a36c9",
    "prices": "1f9906dee6c6ca8e18f972b73c5d8bc2e1aefa53a31e90b0fbff381037123360",
    "current_prices": "79b29ac597d0ada7f0fab2b767c570c695b23029683d8d4a48f71a39f2526768",
    "trader_materials": "f60a65d786c45a698e92b46de044b2da7f0358741613b3440f587f04f5706dd5",
    "article_acceptance_owners": "8982b45d997629556162facf801b9a1ced0cbdabfb317683163ab21041a87aaf",
    "vhm_hartmetall_snapshots": "249de19315b53c22fa32f1e186dd97ecc5d190c13b2b0790ac053349c7a9b73d",
    "idx_prices_vhm_history_semantic_owner": "0df571176e7a66e5890a4de9d8354ff27f7a3ea663154a180f44e2bce4927bfa",
}
_LEGACY_SCHEMA = dict(
    _FRESH_SCHEMA,
    traders="d7374e14b4622f2452e7258bb123d1901c4ae68565b06b664cd100e517efee6c",
    prices="a197d48e1e17c7f6dd79181adbeff868b6fe452ffb23e9ee3b91662ed02f3f2b",
)
_LEDGER = "vhm_hartmetall_snapshots"
_INDEX = "idx_prices_vhm_history_semantic_owner"
_UNINITIALIZED_SCHEMA = {name: digest for name, digest in _LEGACY_SCHEMA.items()
                         if name not in (_LEDGER, _INDEX)}
_SCHEMAS = {
    "legacy-v19-before": _UNINITIALIZED_SCHEMA,
    "legacy-v19-initialized": _LEGACY_SCHEMA,
    "rust-fresh": _FRESH_SCHEMA,
}

_PAIR = (10408, 1376)
_TRADER_SLUG = "nw-remscheid-vhm-hartmetall-ankauf"
_MATERIAL_SLUG = "hartmetall"
_API_URL = "https://www.vhm-hartmetall.de/vhm-preise-aktuell.php"
_OWNER = "vhm-hartmetall-v1"
_PAIR_SQL = "trader_id=?1 AND material_id=?2"
# Same union and SQLite JSON semantics as the Store's VHM_PRICE_IDS. Keep
# invalid JSON on pair/URL rows in scope. Never reproduce the marker test in
# Python, and never let parsing the output hide rows SQLite included.
_SCOPE_SQL = """
    SELECT id FROM main.prices WHERE trader_id=?1 AND material_id=?2
    UNION
    SELECT id FROM main.prices WHERE source_url=?3
       OR CASE WHEN json_valid(extra_json) THEN
           json_extract(json_patch('{}',extra_json),'$.snapshot_owner') END=?4
"""
_PRICE_COLUMNS = (
    "id trader_id material_id variant price currency unit price_kind price_min "
    "price_max confidence source_type published source_url observed_at "
    "published_at valid_from valid_to notes extra_json ingested_at"
).split()
_CURRENT_COLUMNS = "trader_id material_id variant price_id updated_at".split()
_ACCEPTANCE_COLUMNS = (
    "trader_id material_id accepts conditions valid_from valid_to observed_at updated_at"
).split()
_LEDGER_COLUMNS = "trader_id material_id observed_at published_at sludge_request current_json".split()
_ARTICLE_COLUMNS = "trader_id material_id source_url owner conditions observed_at".split()
_INT_COLUMNS = frozenset("id trader_id material_id price_id published accepts sludge_request".split())
_REAL_COLUMNS = frozenset("price price_min price_max confidence".split())
# published_at is nullable in prices, but not the ledger.
_NULLABLE_PRICE_COLUMNS = frozenset("price_min price_max confidence published_at valid_from valid_to".split())
_NULLABLE_ACCEPTANCE_COLUMNS = frozenset(("valid_from", "valid_to"))
_CURRENT_ORDER = "trader_id, material_id, variant COLLATE BINARY, price_id, updated_at COLLATE BINARY"
_PAIR_ORDER = "trader_id, material_id"
_MAX_ROWS = 4096
_MAX_FIELD_BYTES = 1024 * 1024
_MAX_TEXT_BYTES = 4 * 1024 * 1024


def _require(condition, code):
    if not condition:
        raise ProjectionError(code) from None


def _check_connection(db, *, allow_validated_pinned_triggers=False):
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
    # Only the private snapshot entry point in _extract may set this; it
    # re-validates the exact pinned-trigger inventory itself before any
    # projection read. The public extractor never sets it.
    if not allow_validated_pinned_triggers:
        _require(db.execute("SELECT 1 FROM main.sqlite_schema WHERE type='trigger' LIMIT 1").fetchone() is None,
                 "triggers_present")


def _check_schema(db, schema_mode):
    if schema_mode != "rust-fresh":
        _require(db.execute("PRAGMA main.user_version").fetchone() == (19,), "unsupported_user_version")
    expected = _SCHEMAS[schema_mode]
    placeholders = ",".join("?" for _ in _FRESH_SCHEMA)
    rows = db.execute(
        "SELECT name, type, tbl_name, sql FROM main.sqlite_schema "
        f"WHERE name COLLATE NOCASE IN ({placeholders})", tuple(_FRESH_SCHEMA),
    )
    seen = set()
    for name, kind, table, ddl in rows:
        expected_kind, expected_table = ("index", "prices") if name == _INDEX else ("table", name)
        _require(name in expected and name not in seen and kind == expected_kind
                 and table == expected_table and type(ddl) is str
                 and hashlib.sha256(ddl.encode("utf-8")).hexdigest() == expected[name],
                 "unsupported_schema")
        seen.add(name)
    _require(seen == expected.keys(), "unsupported_schema")


def _extract(db, phase, schema_mode, *, allow_validated_pinned_triggers=False):
    _check_connection(db, allow_validated_pinned_triggers=allow_validated_pinned_triggers)
    if allow_validated_pinned_triggers:
        # Self-validating private entry point: never trust a caller's claim
        # that triggers were checked. Re-pin the exact FTS/ledger inventory
        # for this legacy role in this transaction before reading any row.
        _require(schema_mode in ("legacy-v19-before", "legacy-v19-initialized"),
                 "unsupported_schema_mode")
        from . import vhm_private_fts as fts_contract

        try:
            fts_contract.check_synthetic_fts_schema(
                db, phase="before" if schema_mode == "legacy-v19-before" else "after")
        except fts_contract.FtsSchemaError as error:
            raise ProjectionError(str(error)) from None
    _check_schema(db, schema_mode)
    identity = db.execute(
        "SELECT t.id, m.id, t.slug, m.slug FROM main.traders t CROSS JOIN main.materials m "
        "WHERE t.slug=? AND m.slug=? AND m.unit='EUR/kg'", (_TRADER_SLUG, _MATERIAL_SLUG),
    ).fetchall()
    _require(identity == [(*_PAIR, _TRADER_SLUG, _MATERIAL_SLUG)], "unexpected_pair_identity")
    remaining_rows, remaining_text = _MAX_ROWS, _MAX_TEXT_BYTES

    def select(table, columns, predicate, args, order, nullable=()):
        nonlocal remaining_rows, remaining_text
        cursor = db.execute(
            f"SELECT {','.join(columns)} FROM main.{table} WHERE {predicate} ORDER BY {order} LIMIT ?",
            (*args, remaining_rows + 1),
        )
        result = []
        for row in cursor:
            _require(remaining_rows > 0, "row_limit")
            remaining_rows -= 1
            for key, value in zip(columns, row, strict=True):
                if value is None and key in nullable:
                    continue
                if key in _INT_COLUMNS:
                    _require(type(value) is int, "unexpected_column_type")
                elif key in _REAL_COLUMNS:
                    _require(type(value) is float and math.isfinite(value), "unexpected_column_type")
                else:
                    _require(type(value) is str, "unexpected_column_type")
                    _require(len(value) <= _MAX_FIELD_BYTES, "text_limit")
                    size = len(value.encode("utf-8"))
                    _require(size <= _MAX_FIELD_BYTES and size <= remaining_text, "text_limit")
                    remaining_text -= size
            result.append(dict(zip(columns, row, strict=True)))
        return result

    scoped_args = (*_PAIR, _API_URL, _OWNER)
    prices = select("prices", _PRICE_COLUMNS, f"id IN ({_SCOPE_SQL})", scoped_args, "id",
                    _NULLABLE_PRICE_COLUMNS)
    currents = select("current_prices", _CURRENT_COLUMNS,
                      f"({_PAIR_SQL}) OR price_id IN ({_SCOPE_SQL})", scoped_args, _CURRENT_ORDER)
    orphans = select("current_prices", _CURRENT_COLUMNS,
                     "NOT EXISTS (SELECT 1 FROM main.prices p WHERE p.id=current_prices.price_id)",
                     (), _CURRENT_ORDER)
    acceptance = select("trader_materials", _ACCEPTANCE_COLUMNS, _PAIR_SQL, _PAIR, _PAIR_ORDER,
                        _NULLABLE_ACCEPTANCE_COLUMNS)
    _require(len(acceptance) <= 1, "unexpected_acceptance_count")
    owners = select("article_acceptance_owners", _ARTICLE_COLUMNS, _PAIR_SQL, _PAIR, _PAIR_ORDER)
    ledgers = [] if schema_mode == "legacy-v19-before" else select(
        _LEDGER, _LEDGER_COLUMNS, "1", (), _PAIR_ORDER)
    return {
        "schema": "vhm-private-projection-v1",
        "phase": phase,
        "identity": dict(trader_id=_PAIR[0], material_id=_PAIR[1],
                         trader_slug=_TRADER_SLUG, material_slug=_MATERIAL_SLUG),
        "prices": prices,
        "currents": currents,
        "global_orphan_currents": orphans,
        "acceptance": acceptance[0] if acceptance else None,
        "article_owners_for_pair": owners,
        "ledger_rows": ledgers,
    }


def extract_projection(db, *, phase, schema_mode):
    """Read a complete typed projection from a supported synthetic fixture.

    ``phase`` is ``before`` or ``after``. ``schema_mode`` must be explicit:
    ``legacy-v19-before`` allows the absent VHM table/index only for before;
    ``legacy-v19-initialized`` requires both objects; ``rust-fresh`` uses the
    fresh projection-table layout but still pins the legacy trader/material.
    Both legacy modes require user_version 19. This reads the caller's snapshot
    without changing its transaction or read settings. Failures are
    ``ProjectionError``; no partial result is returned.
    """
    _require(type(db) is sqlite3.Connection, "connection_required")
    _require(type(phase) is str and phase in ("before", "after"), "unsupported_phase")
    _require(type(schema_mode) is str and schema_mode in _SCHEMAS, "unsupported_schema_mode")
    _require(schema_mode != "legacy-v19-before" or phase == "before", "after_requires_ledger")
    try:
        return _extract(db, phase, schema_mode)
    except (sqlite3.Error, UnicodeError):
        raise ProjectionError("sqlite_projection_failed") from None
