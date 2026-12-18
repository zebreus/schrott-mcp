#!/usr/bin/env python3
"""Read-only, public-only POSTROLLOUT evidence; never a predeploy approval.

Run only after an authorized rollout, supplying its actual UTC start time:
  python3 scripts/verify-pur-bonn-cutover.py --before-db <frozen-public-backup> \
      --rollout-at <UTC-RFC3339>

Old schemas/uncorrected populations are expected to fail before rollout. This
gate is separate from build, binary, private-upgrade, seed and operational gates.
No application opener, migrations, repairs, network or private database access.
"""

import argparse
import datetime
import json
import math
from pathlib import Path
import re
import sqlite3
import sys


DEFAULT_DB = "/var/lib/schrott-mcp/public.db"
BONN = "nw-bonn-pur-umwelt-p-u-richter"
HANNOVER = "ni-hannover-p-u-richter-umweltdienste-rheinland"
URL = "https://pur-umwelt.com/metallankauf"
OLD_URL = "https://www.pur-umwelt.com/schrottpreise/"
EXTRA = '{"map_v":2,"published_at_basis":"page_stated"}'
BONN_AT = "2026-12-05T15:36:12.410879310+00:00"
LEGACY_TIMES = {
    "pur-bonn-20261209-v1": "2026-12-08T21:13:30.566058965+00:00",
    "pur-bonn-20261209-v2": "2026-12-09T03:16:39.003801808+00:00",
    "pur-bonn-20261209-v3": "2026-12-09T09:19:55.610677740+00:00",
    "pur-bonn-20261209-v4": "2026-12-09T15:22:55.445469146+00:00",
    "pur-bonn-20261209-v5": "2026-12-09T21:25:51.358612688+00:00",
    "pur-bonn-20261217-v6": "2026-12-17T23:22:39.930298563+00:00",
    "pur-bonn-20261218-v7": "2026-12-18T05:26:32.853012100+00:00",
}
DISPOSITION = (
    "latest site-specific price-derived claim unsupported; withdrawn to unknown, "
    "not false; no statement never previously accepted; independent earlier "
    "evidence not found in bounded historical search, exclusivity not proved"
)
REASONS = {
    "misattributed_branch": (
        "Bonn delivery tariff attributed to Hannover without site-specific support; "
        "historical observation, not a validated Hannover quote"
    ),
    "superseded_mapping": (
        "Legacy Bonn material/variant classification superseded by the validated "
        "source mapping; not evidence of operator withdrawal"
    ),
}

# Independent, pinned public manifest, matching crates/store/src/public/pur_bonn.rs.
# These are the captured 51 CURRENT observations, not invented older history.
# id, material_id, material_slug, variant, original price, unit, source label.
MAPPING = [
    (188083, 3, "eisenschrott-gussbruch", "", 170.0, "EUR/t", "FE-Guss"),
    (188081, 4, "mischschrott", "Händler", 160.0, "EUR/t", "FE-Schrott gemischt Händler"),
    (188082, 4, "mischschrott", "Privat, ab 100 kg", 120.0, "EUR/t", "FE-Schrott gemischt Privat, ab 100 kg"),
    (188084, 5, "kupfer-millberry", "", 8.8, "EUR/kg", "Kupfer blank (Millberry)"),
    (188087, 7, "messing", "", 4.8, "EUR/kg", "Messing"),
    (188088, 7, "messing", "Späne", 4.5, "EUR/kg", "Messingspäne"),
    (188092, 10, "aluminium-guss", "ohne Eisen", 1.3, "EUR/kg", "Alu-Guss ohne Eisen"),
    (188089, 11, "aluminium-blech", "rein/alt", 1.4, "EUR/kg", "Aluminium Bleche rein/alt"),
    (188102, 12, "zink", "", 1.7, "EUR/kg", "Zink"),
    (188100, 13, "blei", "", 1.0, "EUR/kg", "Blei"),
    (188097, 15, "edelstahl-v2a", "", 0.7, "EUR/kg", "V2A"),
    (188099, 15, "edelstahl-v2a", "Späne", 0.5, "EUR/kg", "V2A-Späne"),
    (188098, 16, "edelstahl-v4a", "", 1.3, "EUR/kg", "V4A"),
    (188094, 18, "kabel-alu", "", 0.8, "EUR/kg", "Alu-Kabel"),
    (188103, 19, "elektromotoren", "klein", 0.65, "EUR/kg", "E-Motoren klein"),
    (188085, 532, "kupfer-gemischt", "Raff 95%", 7.0, "EUR/kg", "Kupfer raffiniert 95 %"),
    (188105, 1376, "hartmetall", "", 25.0, "EUR/kg", "Hartmetall / Widia"),
    (188086, 4939, "kupfer-spaene", "", 6.5, "EUR/kg", "Kupferspäne"),
    (188090, 4942, "aluminium-felgen", "unsauber", 1.7, "EUR/kg", "Alu-Felgen unsauber"),
    (188096, 4945, "kabel-mit-stecker", "", 1.2, "EUR/kg", "Kabel mit Stecker"),
    (188104, 8000, "zinn-geschirr", "", 13.0, "EUR/kg", "Zinngeschirr"),
    (188101, 67204, "batterien-blei", "", 0.29, "EUR/kg", "Blei-Akku"),
    (188093, 107762, "aluminium-spaene", "", 0.7, "EUR/kg", "Alu-Späne"),
    (188091, 107764, "aluminium-isoprofile", "", 1.5, "EUR/kg", "Alu-Isoprofile"),
    (188095, 107811, "kabel-ohne-stecker", "", 3.0, "EUR/kg", "Kabel ohne Stecker"),
]
# id, material_id, variant, exact original f64 value, unit, original notes.
LEGACY_BONN = [
    (123553, 3, "", 170.0, "EUR/t", "FE-Guss"),
    (123554, 3, "Bremsscheiben", 200.0, "EUR/t", "Bremsscheiben"),
    (123551, 4, "Händler", 160.0, "EUR/t", "FE-Schrott gemischt Händler"),
    (123552, 4, "Privat ab 100 kg", 120.0, "EUR/t", "FE-Schrott gemischt Privat, ab 100 kg"),
    (123555, 5, "", 8.8, "EUR/kg", "Kupfer blank (Millberry)"),
    (123558, 7, "", 4.8, "EUR/kg", "Messing"),
    (123559, 7, "Späne", 4.5, "EUR/kg", "Messingspäne"),
    (123562, 9, "Iso", 1.5, "EUR/kg", "Alu-Isoprofile"),
    (123561, 10, "Felgen unsauber", 1.7, "EUR/kg", "Alu-Felgen unsauber"),
    (123564, 10, "ohne Fe", 1.3, "EUR/kg", "Alu-Guss ohne Eisen"),
    (123563, 11, "Geschirr", 1.2, "EUR/kg", "Alu-Geschirr"),
    (123560, 11, "rein alt", 1.4000000000000001, "EUR/kg", "Aluminium Bleche rein/alt"),
    (91853, 12, "", 1.7, "EUR/kg", "Zink"),
    (91851, 13, "", 1.0, "EUR/kg", "Blei"),
    (91852, 13, "Akku", 0.29, "EUR/kg", "Blei-Akku"),
    (123568, 15, "", 0.7000000000000001, "EUR/kg", "V2A"),
    (91850, 15, "Späne", 0.5, "EUR/kg", "V2A-Späne"),
    (123569, 16, "", 1.3, "EUR/kg", "V4A"),
    (123567, 17, "mit Stecker", 1.2, "EUR/kg", "Kabel mit Stecker"),
    (123566, 17, "ohne Stecker", 3.0, "EUR/kg", "Kabel ohne Stecker"),
    (123565, 18, "", 0.8, "EUR/kg", "Alu-Kabel"),
    (91854, 19, "klein", 0.65, "EUR/kg", "E-Motoren klein"),
    (123556, 532, "Raff 95%", 7.0, "EUR/kg", "Kupfer raffiniert 95 %"),
    (123557, 532, "Späne", 6.5, "EUR/kg", "Kupferspäne"),
    (91856, 1376, "", 25.0, "EUR/kg", "Hartmetall / Widia"),
    (91855, 8000, "Geschirr", 13.0, "EUR/kg", "Zinngeschirr"),
]
SLUGS = {p[1]: p[2] for p in MAPPING}
SLUGS.update({2: "stahlschrott-scheren", 9: "aluminium-profile",
              14: "zinn", 17: "kabel-kupfer", 544: "edelstahl-gemischt"})
CONDITIONS = {
    2: "Annahme via eisenschrott-gussbruch-Ankauf",
    544: "Annahme via edelstahl-v2a-Ankauf",
    532: "Annahme via kupfer-spaene-Ankauf",
}
ACCEPTANCE_IDS = sorted({p[1] for p in MAPPING} | {2, 544})
LEGACY_ACCEPTANCE_IDS = [2, 3, 4, 5, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 532, 544, 1376, 8000]
RETAINED_IDS = {123554, 123563}
PRICE_COLUMNS = set(
    "id trader_id material_id variant price currency unit price_kind price_min "
    "price_max confidence source_type published source_url observed_at published_at "
    "valid_from valid_to notes extra_json ingested_at".split()
)
POINTER_COLUMNS = set("trader_id material_id variant price_id updated_at".split())
ACCEPTANCE_COLUMNS = set(
    "trader_id material_id accepts conditions valid_from valid_to observed_at updated_at".split()
)
SCHEMA_COLUMNS = {
    "prices": PRICE_COLUMNS,
    "current_prices": POINTER_COLUMNS,
    "trader_materials": ACCEPTANCE_COLUMNS,
    "pur_bonn_cutovers": set(
        "id bonn_trader_id hannover_trader_id manifest_id decided_at disposition "
        "preimage_json latest_observed_at latest_batch_json current_state_json".split()
    ),
    "pur_bonn_price_corrections": set(
        "price_id cutover_id correction_kind reason preimage_json".split()
    ),
    "traders": {"id", "slug"},
    "materials": {"id", "slug"},
    "article_acceptance_owners": {"trader_id"},
    "source_article_snapshots": {"trader_id"},
}
MAX_HISTORY_ROWS = 10000
MAX_JSON_BYTES = 1024 * 1024
UTC_RE = re.compile(
    r"([0-9]{4}-[0-9]{2}-[0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})"
    r"(?:\.([0-9]{1,9}))?(?:Z|\+00:00)\Z"
)


class Rejected(Exception):
    """Only fixed, non-data-bearing error codes may cross the CLI boundary."""


def require(condition, code):
    if not condition:
        raise Rejected(code)


def utc_key(raw):
    """Exact order key: never datetime's microsecond truncation or SQL julianday."""
    require(type(raw) is str, "invalid_utc_timestamp")
    match = UTC_RE.fullmatch(raw)
    require(match is not None, "invalid_utc_timestamp")
    try:
        date = datetime.date.fromisoformat(match[1])
        hour, minute, second = (int(match[i]) for i in (2, 3, 4))
        datetime.time(hour, minute, second)
    except ValueError:
        raise Rejected("invalid_utc_timestamp") from None
    return date.toordinal(), hour, minute, second, int((match[5] or "").ljust(9, "0"))


def canonical_utc(raw):
    day, hour, minute, second, nano = utc_key(raw)
    return f"{datetime.date.fromordinal(day).isoformat()}T{hour:02}:{minute:02}:{second:02}.{nano:09}+00:00"


def same(a, b):
    """Compare full SQL/JSON images, including nulls, numeric types and f64 bits."""
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    if isinstance(a, float):
        return math.isfinite(a) and math.isfinite(b) and a.hex() == b.hex()
    return a == b


def json_image(raw):
    require(type(raw) is str and len(raw.encode("utf-8")) <= MAX_JSON_BYTES,
            "invalid_ledger_json")

    def object_pairs(pairs):
        obj = {}
        for key, value in pairs:
            require(key not in obj, "invalid_ledger_json")
            obj[key] = value
        return obj

    def constant(_):
        raise Rejected("invalid_ledger_json")

    try:
        return json.loads(raw, object_pairs_hook=object_pairs, parse_constant=constant)
    except (ValueError, RecursionError):
        raise Rejected("invalid_ledger_json") from None


def price_image(price_id, trader, material, variant, value, unit, notes, observed, published, pointer_at):
    return {
        "pointer_trader_id": trader, "pointer_material_id": material,
        "pointer_variant": variant, "price_id": price_id,
        "pointer_updated_at": pointer_at, "material_slug": SLUGS[material],
        "id": price_id, "trader_id": trader, "material_id": material, "variant": variant,
        "price": value, "currency": "EUR", "unit": unit, "price_kind": "exact",
        "price_min": None, "price_max": None, "confidence": 1.0,
        "source_type": "haendler_angabe", "published": 1, "source_url": URL,
        "observed_at": observed, "ingested_at": observed, "published_at": published,
        "valid_from": None, "valid_to": None, "notes": notes, "extra_json": EXTRA,
    }


def acceptance(trader, material, conditions, at):
    return dict(trader_id=trader, material_id=material, accepts=1, conditions=conditions,
                valid_from=None, valid_to=None, observed_at=at, updated_at=at)


def source_note(label, value, unit, date):
    raw = value if unit == "EUR/t" else value * 1000.0
    conversion = "" if unit == "EUR/t" else f" = {value:.2f} EUR/kg"
    return f"{label} ({raw:.3f} EUR/t{conversion}; Stand {date})"


def expected_legacy(manifest):
    """Complete known preimage; older 65 Bonn observations are represented by COUNT only."""
    at = LEGACY_TIMES[manifest]
    h = [
        price_image(pid, 1096, mid, variant, value, unit,
                    source_note(label, value, unit, "23.11.2026"), at,
                    "2026-12-08T00:00:00+00:00", "2026-12-05T20:37:19.279892432+00:00")
        for pid, mid, slug, variant, value, unit, label in MAPPING
    ]
    b = [
        price_image(pid, 1438, mid, variant, value, unit, notes, BONN_AT,
                    "2026-11-23T00:00:00+00:00",
                    "2026-11-17T10:09:12.345463653+00:00" if pid < 100000
                    else "2026-11-23T18:18:18.764675207+00:00")
        for pid, mid, variant, value, unit, notes in LEGACY_BONN
    ]
    return {
        "bonn": dict(
            trader_id=1438, price_count=91, article_owners=0, article_snapshots=0, current=b,
            acceptances=[
                acceptance(1438, mid, CONDITIONS.get(mid, "") if mid in (2, 544) else "",
                           "2026-09-29T11:45:47.086321717+00:00" if mid == 14 else BONN_AT)
                for mid in LEGACY_ACCEPTANCE_IDS
            ]),
        "hannover": dict(
            trader_id=1096, price_count=25, article_owners=0, article_snapshots=0, current=h,
            acceptances=[acceptance(1096, mid, CONDITIONS.get(mid, ""), at)
                         for mid in ACCEPTANCE_IDS]),
    }


def authorizer(action, arg1, arg2, database, origin):
    """Defense in depth: no writes, private tables, arbitrary functions or views."""
    if action == sqlite3.SQLITE_SELECT:
        return sqlite3.SQLITE_OK
    if action == sqlite3.SQLITE_READ and database in {"main", None}:
        allowed = SCHEMA_COLUMNS.get(arg1, set())
        if arg1 == "sqlite_master":
            allowed = {"name", "type"}
        # SQLite's COUNT(*) fast path may report database=None, column="".
        if (database == "main" and arg2 in allowed) or (arg2 == "" and arg1 in SCHEMA_COLUMNS):
            return sqlite3.SQLITE_OK
    if action == sqlite3.SQLITE_FUNCTION and arg2 in {"count", "length"}:
        return sqlite3.SQLITE_OK
    if action == sqlite3.SQLITE_TRANSACTION and arg1 in {"BEGIN", "ROLLBACK"}:
        return sqlite3.SQLITE_OK
    if action == sqlite3.SQLITE_PRAGMA:
        if arg1 == "query_only" and arg2 is None:
            return sqlite3.SQLITE_OK
        if arg1 == "table_info" and arg2 in SCHEMA_COLUMNS:
            return sqlite3.SQLITE_OK
    return sqlite3.SQLITE_DENY


def open_read_only(path):
    path = Path(path)
    require(path.is_file(), "public_database_missing")
    # as_uri escapes ?, # and other URI syntax: caller cannot inject mode=rw.
    conn = sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True,
                           isolation_level=None, timeout=5)
    try:
        conn.row_factory = sqlite3.Row
        conn.setlimit(sqlite3.SQLITE_LIMIT_LENGTH, 2 * MAX_JSON_BYTES)
        conn.enable_load_extension(False)
        conn.execute("PRAGMA query_only=ON")
        require(conn.execute("PRAGMA query_only").fetchone()[0] == 1, "read_only_not_verified")
        conn.set_authorizer(authorizer)
        conn.execute("BEGIN")
        require(conn.in_transaction, "read_transaction_not_verified")
        return conn
    except Exception:
        conn.close()
        raise


def rows(conn, sql, args=()):
    return [dict(row) for row in conn.execute(sql, args)]


def count(conn, table, trader=None):
    # Identifiers here are constants owned by this module, never CLI/DB input.
    require(table in SCHEMA_COLUMNS, "invalid_query_scope")
    where, args = ("", ()) if trader is None else (" WHERE trader_id=?", (trader,))
    return conn.execute(f'SELECT COUNT(*) FROM "{table}"{where}', args).fetchone()[0]


def check_schema(conn, before=False):
    found = {r["name"]: r["type"] for r in conn.execute(
        "SELECT name,type FROM sqlite_master WHERE name IN (" +
        ",".join("?" for _ in SCHEMA_COLUMNS) + ")", tuple(SCHEMA_COLUMNS))}
    ledger_tables = {"pur_bonn_cutovers", "pur_bonn_price_corrections"}
    required = set(SCHEMA_COLUMNS) - (ledger_tables if before else set())
    require(all(found.get(table) == "table" for table in required),
            "postrollout_schema_missing_or_not_table")
    for table, expected in SCHEMA_COLUMNS.items():
        if before and table in ledger_tables and table not in found:
            continue
        require(found.get(table) == "table", "postrollout_schema_missing_or_not_table")
        actual = {r["name"] for r in conn.execute(f'PRAGMA table_info("{table}")')}
        if table in {"traders", "materials", "article_acceptance_owners", "source_article_snapshots"}:
            require(expected <= actual, "unreviewed_public_schema")
        else:
            require(expected == actual, "unreviewed_public_schema")
        if before and table in ledger_tables:
            require(count(conn, table) == 0, "before_database_already_cut_over")


def branch(conn, trader):
    return dict(
        trader_id=trader,
        current=rows(conn, """
            SELECT c.trader_id AS pointer_trader_id,c.material_id AS pointer_material_id,
                   c.variant AS pointer_variant,c.price_id,c.updated_at AS pointer_updated_at,
                   m.slug AS material_slug,p.*
            FROM current_prices c LEFT JOIN prices p ON p.id=c.price_id
            LEFT JOIN materials m ON m.id=c.material_id
            WHERE c.trader_id=? ORDER BY c.material_id,c.variant
        """, (trader,)),
        acceptances=rows(conn, "SELECT * FROM trader_materials WHERE trader_id=? ORDER BY material_id",
                         (trader,)),
        price_count=count(conn, "prices", trader),
        article_owners=count(conn, "article_acceptance_owners", trader),
        article_snapshots=count(conn, "source_article_snapshots", trader),
    )


def price_only(image):
    return {key: value for key, value in image.items() if key in PRICE_COLUMNS}


def validate_observation(p, mapping, decided, latest):
    """Validate contract-created history as well as today's 25 mapped prices."""
    pid, mid, slug, variant, old_value, unit, label = mapping
    require(set(p) == PRICE_COLUMNS, "invalid_contract_observation")
    fixed = {
        "trader_id": 1438, "material_id": mid, "variant": variant, "currency": "EUR",
        "unit": unit, "price_kind": "exact", "price_min": None, "price_max": None,
        "confidence": 1.0, "source_type": "haendler_angabe", "published": 1,
        "source_url": URL, "valid_from": None, "valid_to": None, "extra_json": EXTRA,
    }
    require(same({key: p[key] for key in fixed}, fixed), "invalid_contract_metadata")
    require(type(p["id"]) is int and p["id"] > 188105, "invalid_contract_observation_id")
    value = p["price"]
    require(type(value) is float and math.isfinite(value) and value > 0,
            "invalid_contract_price")
    observed, ingested, published = (utc_key(p[key]) for key in
                                    ("observed_at", "ingested_at", "published_at"))
    require(decided <= observed <= latest and observed == ingested,
            "contract_observation_outside_ledger")
    require(published[1:] == (0, 0, 0, 0) and published <= observed,
            "invalid_contract_publication_date")
    page_date = datetime.date.fromordinal(published[0])
    date = f"{page_date.day:02}.{page_date.month:02}.{page_date.year:04}"
    require(type(p["notes"]) is str, "invalid_contract_source_note")
    match = re.fullmatch(re.escape(label) + r" \(([0-9]+\.[0-9]{3}) EUR/t.*", p["notes"])
    require(match is not None, "invalid_contract_source_note")
    raw = float(match[1])
    normalized = raw if unit == "EUR/t" else raw / 1000.0
    require(math.isfinite(raw) and raw > 0 and same(normalized, value),
            "contract_amount_unit_mismatch")
    conversion = "" if unit == "EUR/t" else f" = {value:.2f} EUR/kg"
    require(p["notes"] == f"{label} ({raw:.3f} EUR/t{conversion}; Stand {date})",
            "contract_note_date_mismatch")
    return observed


def check_identities_and_source(conn):
    require(rows(conn, "SELECT id,slug FROM traders WHERE slug IN (?,?) ORDER BY id",
                 (BONN, HANNOVER)) ==
            [{"id": 1096, "slug": HANNOVER}, {"id": 1438, "slug": BONN}],
            "unexpected_branch_identities")
    placeholders = ",".join("?" for _ in SLUGS)
    materials = rows(conn, f"SELECT id,slug FROM materials WHERE id IN ({placeholders}) ORDER BY id",
                     tuple(SLUGS))
    require(materials == [{"id": mid, "slug": SLUGS[mid]} for mid in sorted(SLUGS)],
            "unexpected_material_identities")
    require(not conn.execute(
        "SELECT EXISTS(SELECT 1 FROM prices WHERE source_url IN (?,?) "
        "AND (trader_id IS NULL OR trader_id NOT IN (1438,1096)))",
        (URL, OLD_URL)).fetchone()[0], "foreign_pur_source_owner")


def baseline_snapshot(conn):
    """A frozen PUBLIC pre-upgrade backup supplies the otherwise uncaptured 65 rows."""
    check_schema(conn, before=True)
    check_identities_and_source(conn)
    require(count(conn, "prices", 1438) == 91 and count(conn, "prices", 1096) == 25,
            "unexpected_before_history_counts")
    require(count(conn, "current_prices", 1438) == 26 and
            count(conn, "current_prices", 1096) == 25 and
            count(conn, "trader_materials", 1438) == 20 and
            count(conn, "trader_materials", 1096) == 24,
            "unexpected_before_scope_counts")
    return (
        {"bonn": branch(conn, 1438), "hannover": branch(conn, 1096)},
        rows(conn, "SELECT * FROM prices WHERE trader_id IN (1438,1096) ORDER BY id"),
    )


def verify_snapshot(conn, before_conn, rollout):
    for db in (conn, before_conn):
        require(db.in_transaction and db.execute("PRAGMA query_only").fetchone()[0] == 1,
                "read_transaction_not_verified")
    check_schema(conn)  # First reads pin one snapshot per DB for ALL later evidence.
    before_scope, before_history = baseline_snapshot(before_conn)
    check_identities_and_source(conn)
    require(count(conn, "pur_bonn_cutovers") == 1, "cutover_ledger_missing_or_ambiguous")
    ledger_rows = rows(conn, "SELECT * FROM pur_bonn_cutovers")
    ledger = ledger_rows[0]
    require((ledger["id"], ledger["bonn_trader_id"], ledger["hannover_trader_id"]) == (1, 1438, 1096),
            "unexpected_cutover_owners")
    require(ledger["manifest_id"] in LEGACY_TIMES, "legacy_manifest_required")
    require(ledger["disposition"] == DISPOSITION, "unexpected_acceptance_disposition")
    decided, latest = utc_key(ledger["decided_at"]), utc_key(ledger["latest_observed_at"])
    require(ledger["decided_at"] == canonical_utc(ledger["decided_at"]) and
            ledger["latest_observed_at"] == canonical_utc(ledger["latest_observed_at"]),
            "noncanonical_ledger_timestamp")
    require(rollout < decided <= latest, "postrollout_cutoff_not_met")
    preimage = json_image(ledger["preimage_json"])
    require(same(preimage, expected_legacy(ledger["manifest_id"])), "legacy_preimage_mismatch")
    require(same(before_scope, preimage), "before_database_preimage_mismatch")

    require(count(conn, "current_prices", 1438) == 27 and
            count(conn, "current_prices", 1096) == 0, "unexpected_current_price_counts")
    require(count(conn, "trader_materials", 1438) == 27 and
            count(conn, "trader_materials", 1096) == 0, "unexpected_acceptance_counts")
    require(all(count(conn, "prices", t) <= MAX_HISTORY_ROWS for t in (1438, 1096)),
            "history_scope_limit_exceeded")
    current = {"bonn": branch(conn, 1438), "hannover": branch(conn, 1096)}
    require(same(current, json_image(ledger["current_state_json"])),
            "external_public_state_change")
    require(all(current[b]["article_owners"] == 0 and current[b]["article_snapshots"] == 0
                for b in current), "external_article_evidence")

    captured_originals = {p["id"]: p for b in preimage.values() for p in b["current"]}
    originals = {p["id"]: p for p in before_history}
    require(len(originals) == 116, "unexpected_before_history_counts")
    # Query by ID as well as owner: reassignment/deletion cannot evade comparison.
    original_rows = rows(conn, "SELECT * FROM prices WHERE id IN (" +
                         ",".join("?" for _ in originals) + ") ORDER BY id", tuple(originals))
    require(same(original_rows, before_history),
            "original_price_history_changed")
    require(all(utc_key(p["observed_at"]) < decided and utc_key(p["ingested_at"]) < decided
                for p in before_history), "before_history_not_before_cutover")
    mapping = {(p[1], p[3]): p for p in MAPPING}
    retired = {
        p["id"]: ("misattributed_branch", p) for p in preimage["hannover"]["current"]
    }
    retired.update({
        p["id"]: ("superseded_mapping", p) for p in preimage["bonn"]["current"]
        if (p["material_id"], p["variant"]) not in mapping and p["id"] not in RETAINED_IDS
    })
    require(count(conn, "pur_bonn_price_corrections") == 35, "unexpected_correction_count")
    corrections = rows(conn, "SELECT * FROM pur_bonn_price_corrections ORDER BY price_id")
    expected_corrections = []
    for pid in sorted(retired):
        kind, image = retired[pid]
        expected_corrections.append(dict(price_id=pid, cutover_id=1, correction_kind=kind,
                                         reason=REASONS[kind], preimage_json=image))
    for correction in corrections:
        correction["preimage_json"] = json_image(correction["preimage_json"])
    require(same(corrections, expected_corrections), "relational_correction_mismatch")

    prices = current["bonn"]["current"]
    retained = [p for p in preimage["bonn"]["current"] if p["id"] in RETAINED_IDS]
    require(same([p for p in prices if p["id"] in RETAINED_IDS], retained),
            "retained_old_pointers_changed")
    emitted = [p for p in prices if p["id"] not in RETAINED_IDS]
    require(len(emitted) == 25 and
            {(p["material_id"], p["variant"]) for p in emitted} == set(mapping),
            "incomplete_current_mapping")
    for p in emitted:
        require(same(p["pointer_trader_id"], 1438) and
                same(p["pointer_material_id"], p["material_id"]) and
                same(p["pointer_variant"], p["variant"]) and
                same(p["price_id"], p["id"]) and p["material_slug"] == SLUGS[p["material_id"]],
                "current_pointer_identity_mismatch")
        require(validate_observation(price_only(p), mapping[(p["material_id"], p["variant"])],
                                     decided, latest) == latest,
                "current_batch_not_latest")
        require(decided <= utc_key(p["pointer_updated_at"]) <= latest,
                "current_pointer_time_outside_cutover")
    # The ledger only sees the branch's own pointers. Match the Store's final
    # reverse-link check for all 27 Bonn Current prices, including both retained.
    require(not conn.execute("""
        SELECT EXISTS(SELECT 1 FROM current_prices c WHERE c.trader_id=1438 AND
            (SELECT COUNT(*) FROM current_prices other WHERE other.price_id=c.price_id) <> 1)
    """).fetchone()[0], "shared_bonn_current_price")
    publications = {canonical_utc(p["published_at"]) for p in emitted}
    require(len(publications) == 1, "inconsistent_current_page_dates")

    a = current["bonn"]["acceptances"]
    legacy_acceptances = [p for p in preimage["bonn"]["acceptances"] if p["material_id"] in (9, 14, 17)]
    require(same([p for p in a if p["material_id"] in (9, 14, 17)], legacy_acceptances),
            "legacy_acceptance_keys_changed")
    typed = [p for p in a if p["material_id"] not in (9, 14, 17)]
    require(len(typed) == 24, "incomplete_typed_acceptances")
    acceptance_at = typed[0]["observed_at"]
    require(utc_key(acceptance_at) == latest and
            same(typed, [acceptance(1438, mid, CONDITIONS.get(mid, ""), acceptance_at)
                         for mid in ACCEPTANCE_IDS]), "typed_acceptance_payload_mismatch")
    fingerprint = {
        "at": ledger["latest_observed_at"], "published": next(iter(publications)),
        "prices": [[p["material_id"], p["price"], p["notes"]]
                   for p in sorted(emitted, key=lambda p: (p["material_slug"], p["variant"]))],
        "acceptances": [[mid, CONDITIONS.get(mid, "")] for mid in ACCEPTANCE_IDS],
    }
    require(same(json_image(ledger["latest_batch_json"]), fingerprint), "latest_batch_fingerprint_mismatch")

    # ALL 116 originals come from the frozen backup, not fabricated reconstruction
    # of the ledger's 65 uncaptured older rows. Every remaining row must be a
    # valid contract-created Bonn observation, including superseded new history.
    history = rows(conn, "SELECT * FROM prices WHERE trader_id IN (1438,1096) ORDER BY id")
    new = []
    for p in history:
        if p["id"] in originals:
            continue
        require(p["trader_id"] == 1438, "unexpected_hannover_history")
        require(p["id"] > max(originals), "invalid_contract_observation_id")
        key = (p["material_id"], p["variant"])
        require(key in mapping, "external_history_key")
        validate_observation(p, mapping[key], decided, latest)
        new.append(p)
    require(len(new) >= 25 and
            current["bonn"]["price_count"] == preimage["bonn"]["price_count"] + len(new) and
            current["hannover"]["price_count"] == preimage["hannover"]["price_count"],
            "history_count_not_preserved")
    new_keys = {(p["material_id"], p["variant"], utc_key(p["observed_at"])) for p in new}
    require(len(new_keys) == len(new), "duplicate_contract_observation")
    for p in emitted:
        key = (p["material_id"], p["variant"])
        candidates = [h for h in new if (h["material_id"], h["variant"]) == key]
        require(candidates and max(candidates, key=lambda h: utc_key(h["observed_at"]))["id"] == p["id"],
                "current_pointer_not_latest_history")
    return {
        "branches": 2, "bonn_current_prices": 27, "hannover_current_prices": 0,
        "bonn_typed_acceptances": 24, "bonn_retained_legacy_acceptances": 3,
        "hannover_acceptances": 0, "misattributed_branch_corrections": 25,
        "superseded_mapping_corrections": 10, "unchanged_captured_price_rows": len(captured_originals),
        "unchanged_original_price_rows": len(originals),
        "retained_old_pointers": 2, "baseline_bonn_history": 91,
        "baseline_hannover_history": 25, "older_bonn_rows_verified_from_backup": 65,
        "new_contract_observations": len(new), "bonn_history": current["bonn"]["price_count"],
        "hannover_history": current["hannover"]["price_count"],
    }


def verify(path, before_path, rollout_at):
    rollout = utc_key(rollout_at)
    after_path, before_path = Path(path), Path(before_path)
    require(after_path.is_file(), "public_database_missing")
    require(before_path.is_file(), "before_database_missing")
    # samefile catches relative paths, symlinks AND hard links to the live DB.
    require(not after_path.samefile(before_path), "before_database_is_after_database")
    before_conn = open_read_only(before_path)
    try:
        conn = open_read_only(after_path)
        try:
            return verify_snapshot(conn, before_conn, rollout)
        finally:
            if conn.in_transaction:
                conn.rollback()
            conn.close()
    finally:
        if before_conn.in_transaction:
            before_conn.rollback()
        before_conn.close()


class JsonArgumentParser(argparse.ArgumentParser):
    def error(self, message):
        raise Rejected("invalid_arguments")


def main(argv=None):
    result = {"purpose": "postrollout_public_data_evidence_only", "predeploy_approval": False}
    try:
        parser = JsonArgumentParser(description=__doc__)
        parser.add_argument("--db", default=DEFAULT_DB, help="existing public SQLite DB (opened mode=ro)")
        parser.add_argument("--before-db", required=True,
                            help="actual frozen pre-upgrade PUBLIC SQLite backup; never an internal DB")
        parser.add_argument("--rollout-at", required=True, help="actual rollout UTC RFC3339 time, up to 9 fractional digits")
        args = parser.parse_args(argv)
        try:
            utc_key(args.rollout_at)
        except Rejected:
            raise Rejected("invalid_rollout_at") from None
        result.update(status="pass", read_only=True, single_snapshot_per_database=True,
                      counts=verify(args.db, args.before_db, args.rollout_at))
        code = 0
    except Rejected as error:
        result.update(status="fail", error=str(error))
        code = 1
    except (sqlite3.Error, OSError):
        result.update(status="fail", error="public_database_read_failed")
        code = 1
    except (TypeError, ValueError, KeyError, IndexError, OverflowError, RecursionError):
        result.update(status="fail", error="invalid_public_evidence")
        code = 1
    print(json.dumps(result, sort_keys=True, allow_nan=False))
    return code


if __name__ == "__main__":
    sys.exit(main())
