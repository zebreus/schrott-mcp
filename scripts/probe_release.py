#!/usr/bin/env python3
"""Private, read-only-first release probe for a candidate commit.

Rules honoured here:
  * production databases are opened read-only (SQLite URI mode=ro) with
    PRAGMA query_only=ON and copied through the SQLite backup API;
  * no production write, no service restart, no deployment;
  * every candidate write happens in a private copy under target/;
  * the post-seed digest binds the main database file *and* its WAL sidecar;
  * all v19 trader and material columns are compared across both boots;
  * material contents are separately matched to the exact commit's Rust
    catalog; this source comparison does not attest the compiled binary;
  * selected trader values are separately cross-checked against generated
    seed JSON. None of these checks is a full audit or release authorization.
"""

import hashlib
import http.client
import json
import os
import re
import shutil
import signal
import sqlite3
import subprocess
import sys
import time
from collections import Counter
from contextlib import ExitStack, closing, contextmanager
from datetime import datetime, timezone
from itertools import zip_longest
from pathlib import Path

ROOT = Path("/root/Documents/schrott-mcp")
PROBE = Path(os.environ.get("PROBE_DIR", ROOT / "target/probe"))
SRC = PROBE / "src"
BUILD = PROBE / "build"
PRISTINE = PROBE / "source"
DATA = PROBE / "data"
PROD = Path("/var/lib/schrott-mcp")
SERVER = BUILD / "release/schrott-mcp-server"
WORKER = BUILD / "release/schrott-mcp-query-worker"

TRADER_COLUMNS = [
    "slug", "name", "trader_type", "state", "city", "street", "postcode",
    "phone", "email", "opening_hours", "website", "website_status", "status",
    "description", "lat", "lon", "dropoff_json", "pickup_json",
    "certifications", "notes",
]

CLEAR_DEFAULTS = {
    "phone": "",
    "email": "",
    "website": "",
    "opening_hours": "",
    "description": "",
    "website_status": "unbekannt",
    "certifications": "[]",
    "dropoff_json": "{}",
    "pickup_json": "{}",
}

# The partial projection counts these fields but cannot explain their contents.
# The separate raw comparison checks timestamp and second-boot invariants.
DELTA_IGNORED_FIELDS = {"notes", "extra_json", "updated_at"}
DELTA_CLEAR_TOKENS = set(CLEAR_DEFAULTS) | {"geo"}
DELTA_PRESERVE_TOKENS = {"street", "postcode"}
DELTA_PARTIAL_SCOPE = (
    "partial projected seed check only: change counts cover selected trader "
    "snapshot columns only; notes, extra_json and updated_at are counted but "
    "not audited; other columns and all other tables are outside this check"
)

# The nine dossier corrections this release carries; their production values
# must stay untouched while the probe runs.
DEFAULT_PROBE_TARGET_SLUGS = [
    "mv-wismar-alba-metall-nord",
    "rp-hanhofen-romerberg-hanhofen-romerberg-cluster-zebe-rohstoff",
    "sl-losheim-bachem-schrotthandel-bachem-name-unsicher-evtl",
    "sl-neunkirchen-wellesweiler-665-goldwirt",
    "sl-saarlouis-66740-hahn-schrott-metalle",
    "sn-freiberg-arm-abfall-rohstoff-management",
    "sn-rochlitz-db-recycling-denis-blum",
    "st-kalbe-rilei",
    "th-erfurt-altstadt-99084-an-und-verkauf-computer-und-haushaltsger",
]


def probe_target_slugs() -> list:
    """Target rows of the release; overridable per release with a JSON file."""
    path = os.environ.get("PROBE_TARGET_SLUGS_FILE")
    if not path:
        return list(DEFAULT_PROBE_TARGET_SLUGS)
    slugs = json.loads(Path(path).read_text())
    if not isinstance(slugs, list) or not slugs or not all(isinstance(s, str) for s in slugs):
        raise SystemExit("invalid PROBE_TARGET_SLUGS_FILE")
    return slugs


def now() -> str:
    return datetime.now(timezone.utc).isoformat()


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def digest_sidecars(db: Path) -> dict:
    """Digest a SQLite database together with its WAL sidecar."""
    out = {}
    for suffix in ("", "-wal", "-shm"):
        p = Path(str(db) + suffix)
        out[p.name] = {
            "present": p.exists(),
            "size_bytes": p.stat().st_size if p.exists() else 0,
            "sha256": sha256(p) if p.exists() else None,
        }
    combined = hashlib.sha256()
    for suffix in ("", "-wal"):
        p = Path(str(db) + suffix)
        combined.update(p.name.encode())
        combined.update((sha256(p) if p.exists() else "-").encode())
    out["combined_db_wal_sha256"] = combined.hexdigest()
    return out


@contextmanager
def checked_reader(db: Path):
    """Open a SQLite source read-only and verify query_only before use."""
    with closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)) as conn:
        conn.execute("PRAGMA query_only=ON")
        query_only = conn.execute("PRAGMA query_only").fetchone()
        if type(query_only) is not tuple or query_only != (1,) or type(query_only[0]) is not int:
            raise RuntimeError("SQLite query_only is not enabled")
        yield conn


def snapshot_production() -> dict:
    """Copy production DBs into private pristine copies (read-only source)."""
    PRISTINE.mkdir(parents=True, exist_ok=True)
    manifest = {"private_only": True, "production_write": False, "files": {}}
    for name in ("public.db", "internal.db"):
        with checked_reader(PROD / name) as src:
            dst_path = PRISTINE / name
            if dst_path.exists():
                dst_path.unlink()
            with closing(sqlite3.connect(dst_path)) as dst:
                src.backup(dst)
        manifest["files"][name] = {
            "source_mode": "SQLite URI mode=ro; PRAGMA query_only=ON; backup API",
            "source_opened_utc": now(),
            "private_size_bytes": dst_path.stat().st_size,
            "private_sha256": sha256(dst_path),
        }
    return manifest


def copy_to_data_dir(target: Path) -> None:
    """Fresh private copy of the pristine snapshot for one boot."""
    if target.exists():
        shutil.rmtree(target)
    target.mkdir(parents=True)
    for name in ("public.db", "internal.db"):
        shutil.copy2(PRISTINE / name, target / name)


# Snapshot columns for the before/after comparison.  extra_json and
# updated_at are outside TRADER_COLUMNS (the projected seed check does not
# explain them), but a real snapshot must still carry them so that changes
# touching only those fields are counted as changed rows.
SNAPSHOT_COLUMNS = TRADER_COLUMNS + ["extra_json", "updated_at"]


def rows_of(db: Path, slugs=None) -> dict:
    with checked_reader(db) as conn:
        conn.row_factory = sqlite3.Row
        if slugs is None:
            cur = conn.execute(f"SELECT {','.join(SNAPSHOT_COLUMNS)} FROM traders")
        else:
            marks = ",".join("?" * len(slugs))
            cur = conn.execute(
                f"SELECT {','.join(SNAPSHOT_COLUMNS)} FROM traders WHERE slug IN ({marks})",
                list(slugs),
            )
        return {r["slug"]: {c: r[c] for c in SNAPSHOT_COLUMNS} for r in cur.fetchall()}


@contextmanager
def private_snapshots(source: Path, first_boot: Path, second_boot: Path):
    seen_files = set()
    snapshots = []
    with ExitStack() as stack:
        for phase, db in (("source", source), ("first boot", first_boot), ("second boot", second_boot)):
            stat = db.stat()
            file_key = (stat.st_dev, stat.st_ino)
            if file_key in seen_files:
                raise ValueError(f"{phase}: expected a separate private snapshot")
            seen_files.add(file_key)
            conn = stack.enter_context(closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)))
            conn.execute("PRAGMA query_only=ON")
            conn.execute("BEGIN")
            snapshots.append((phase, conn))
        yield snapshots


def verify_trader_identities(source: Path, first_boot: Path, second_boot: Path) -> int:
    """Require the entire slug → integer ID map to survive each private boot."""
    baseline = {}
    with private_snapshots(source, first_boot, second_boot) as snapshots:
        for phase, conn in snapshots:
            identities = {}
            ids = set()
            for slug, trader_id in conn.execute("SELECT slug, id FROM main.traders"):
                if (not isinstance(slug, str) or not slug.strip() or type(trader_id) is not int
                        or slug in identities or trader_id in ids):
                    raise ValueError(f"{phase}: invalid or duplicate trader identity")
                identities[slug] = trader_id
                ids.add(trader_id)
            if not identities:
                raise ValueError(f"{phase}: no trader identities found")
            if phase == "source":
                baseline = identities
            elif identities != baseline:
                raise ValueError(f"{phase}: trader slug/ID mapping changed")
    return len(baseline)


# The reviewed v19 price history. Do not silently drop fields added by a migration.
PRICE_COLUMNS = ("id", "trader_id", "material_id", "variant", "price", "currency", "unit",
                 "price_kind", "price_min", "price_max", "confidence", "source_type", "published",
                 "source_url", "observed_at", "published_at", "valid_from", "valid_to", "notes",
                 "extra_json", "ingested_at")


def _same_sqlite_value(a, b):
    # Python equality alone equates 1 with 1.0 and both signs of floating zero.
    return type(a) is type(b) and a == b and not (type(a) is float and a == 0 and a.hex() != b.hex())


def same_price_row(before, after):
    return before == after and all(_same_sqlite_value(a, b) for a, b in zip(before, after))


def verify_price_history(source: Path, first_boot: Path, second_boot: Path) -> int:
    """For a populated v19 seed-only boot, compare every stored price by ID.

    This checks logical SQLite values and their storage classes, not database
    file bytes, current-price pointers, acceptance rows or scheduler output.
    Stream the three histories in lockstep; only counts leave the private probe.
    """
    with private_snapshots(source, first_boot, second_boot) as snapshots:
        cursors = []
        for phase, conn in snapshots:
            version = conn.execute("PRAGMA main.user_version").fetchone()[0]
            table = conn.execute("PRAGMA main.table_list('prices')").fetchone()
            columns = conn.execute("PRAGMA main.table_xinfo('prices')").fetchall()
            primary = [(row[1], row[2].upper()) for row in columns if row[5]]
            if (version != 19 or not table or table[:3] != ("main", "prices", "table")
                    or {row[1] for row in columns} != set(PRICE_COLUMNS) or any(row[6] for row in columns)
                    or primary != [("id", "INTEGER")]):
                raise ValueError(f"{phase}: unreviewed price history schema")
            cursors.append(conn.execute(f"SELECT {','.join(PRICE_COLUMNS)} FROM main.prices ORDER BY id"))

        count = 0
        previous_id = None
        for before, first, second in zip_longest(*cursors):
            if before is None:
                phase = "first boot" if first is not None else "second boot"
                raise ValueError(f"{phase}: additional price history")
            if type(before[0]) is not int or (previous_id is not None and before[0] <= previous_id):
                raise ValueError("source: invalid or duplicate price ID")
            previous_id = before[0]
            for phase, after in (("first boot", first), ("second boot", second)):
                if after is None:
                    raise ValueError(f"{phase}: missing price history")
                if not same_price_row(before, after):
                    raise ValueError(f"{phase}: price history changed at source ID {before[0]}")
            count += 1
    if count == 0:
        raise ValueError("source: no price history to verify")
    return count


# v19: declared type, NOT NULL, primary-key position. Keys lead each projection
# in PK order, independently of the physical column order in any snapshot.
PRICE_REFERENCE_SCHEMA = {
    "current_prices": {
        "trader_id": ("INTEGER", 1, 1), "material_id": ("INTEGER", 1, 2),
        "variant": ("TEXT", 1, 3), "price_id": ("INTEGER", 1, 0), "updated_at": ("TEXT", 1, 0),
    },
    "trader_materials": {
        "trader_id": ("INTEGER", 1, 1), "material_id": ("INTEGER", 1, 2),
        "accepts": ("INTEGER", 1, 0), "conditions": ("TEXT", 1, 0),
        "valid_from": ("TEXT", 0, 0), "valid_to": ("TEXT", 0, 0),
        "observed_at": ("TEXT", 1, 0), "updated_at": ("TEXT", 1, 0),
    },
}


def _price_reference_rows(phase, conn, table, schema):
    info = conn.execute(f"PRAGMA main.table_list('{table}')").fetchone()
    if not info or info[:3] != ("main", table, "table") or info[4]:
        raise ValueError(f"{phase}: expected v19 rowid table main.{table}")
    fields = conn.execute(f"PRAGMA main.table_xinfo('{table}')").fetchall()
    actual = {row[1]: (row[2].upper(), row[3], row[5]) for row in fields}
    if actual != schema or any(row[6] for row in fields):
        raise ValueError(f"{phase}: unreviewed {table} schema")

    keys = [name for name, (_, _, pk) in schema.items() if pk]
    key_types = tuple(int if schema[name][0] == "INTEGER" else str for name in keys)
    # Built-in BINARY compares bytes in each database's encoding. Use Unicode
    # scalar order (= UTF-8 byte order) for text, without folding or normalizing.
    order = ", ".join(f"{name} COLLATE probe_utf8_binary" if schema[name][0] == "TEXT" else name
                      for name in keys)
    # Read the stored table rows; a covering/PK index is not evidence of their contents.
    sql = f"SELECT {','.join(schema)} FROM main.{table} NOT INDEXED ORDER BY {order}"
    previous_key = None
    for row in conn.execute(sql):
        key = row[:len(keys)]
        if tuple(map(type, key)) != key_types or (previous_key is not None and key <= previous_key):
            raise ValueError(f"{phase}: invalid or duplicate {table} key or unexpected key order")
        previous_key = key
        yield row
    if previous_key is None:
        raise ValueError(f"{phase}: no {table} rows to verify")


def verify_price_references(source: Path, first_boot: Path, second_boot: Path) -> dict:
    """Compare raw rows keyed by integer IDs (and text variant for pointers).

    Unexpected key storage classes fail closed, even if all snapshots match.
    No parent joins or claim of referential integrity.
    """
    verified = {}
    with private_snapshots(source, first_boot, second_boot) as snapshots:
        for phase, conn in snapshots:
            if conn.execute("PRAGMA main.user_version").fetchone()[0] != 19:
                raise ValueError(f"{phase}: expected v19 price references")
            conn.create_collation("probe_utf8_binary", lambda a, b: (a > b) - (a < b))
        for table, schema in PRICE_REFERENCE_SCHEMA.items():
            rows = [_price_reference_rows(phase, conn, table, schema) for phase, conn in snapshots]
            count = 0
            for before, first, second in zip_longest(*rows):
                if before is None:
                    phase = "first boot" if first is not None else "second boot"
                    raise ValueError(f"{phase}: additional {table} row")
                for phase, after in (("first boot", first), ("second boot", second)):
                    if after is None or not same_price_row(before, after):
                        raise ValueError(f"{phase}: {table} changed")
                count += 1
            verified[table] = count
    return verified


def verify_price_relations(source: Path, first_boot: Path, second_boot: Path) -> dict:
    """Check logical price/acceptance links inside each already schema-checked v19 snapshot.

    Equal rows across boots can still contain the same broken link. Every price
    and acceptance needs both parents; only current pointers must select a price.
    No ordering by time, expectation of a latest price, or full FK audit here.
    """
    verified = {}
    with private_snapshots(source, first_boot, second_boot) as snapshots:
        for phase, conn in snapshots:
            if conn.execute("PRAGMA main.user_version").fetchone() != (19,):
                raise ValueError(f"{phase}: expected v19 price relations")
            checked = {}
            for table in ("prices", "trader_materials"):
                count, invalid = conn.execute(f"""
                    SELECT count(*), count(*) FILTER (WHERE
                        typeof(child.trader_id) != 'integer' OR t.id IS NULL OR
                        typeof(child.material_id) != 'integer' OR m.id IS NULL)
                    FROM main.{table} AS child NOT INDEXED
                    LEFT JOIN main.traders AS t NOT INDEXED ON t.id = child.trader_id
                    LEFT JOIN main.materials AS m NOT INDEXED ON m.id = child.material_id
                """).fetchone()
                if invalid:
                    raise ValueError(f"{phase}: {table} has {invalid} rows with invalid parent links")
                checked[table] = count
            count, invalid = conn.execute("""
                SELECT count(*), count(*) FILTER (WHERE
                    typeof(c.price_id) != 'integer' OR p.id IS NULL OR
                    typeof(c.trader_id) != 'integer' OR c.trader_id IS NOT p.trader_id OR
                    typeof(c.material_id) != 'integer' OR c.material_id IS NOT p.material_id OR
                    typeof(c.variant) != 'text' OR typeof(p.variant) != 'text' OR
                    c.variant COLLATE BINARY IS NOT p.variant)
                FROM main.current_prices AS c NOT INDEXED
                LEFT JOIN main.prices AS p NOT INDEXED ON p.id = c.price_id
            """).fetchone()
            if invalid:
                raise ValueError(f"{phase}: current_prices has {invalid} missing or mismatched price links")
            checked['current_prices'] = count
            verified[phase] = checked
    return verified


# Populated v19, no intentional catalog or identity change. Legacy trader
# flags are not seed-owned; when present they are compared like other columns.
SEED_TRADER_COLUMNS = (
    "id", "slug", "name", "trader_type", "description", "street", "postcode",
    "city", "state", "country", "lat", "lon", "phone", "email", "website",
    "website_status", "website_checked_at", "opening_hours", "dropoff_json",
    "pickup_json", "min_quantity_kg", "max_quantity_kg", "certifications",
    "status", "notes", "extra_json", "first_seen_at", "updated_at",
)
LEGACY_TRADER_COLUMNS = ("accepts_dropoff", "accepts_pickup")
SEED_MATERIAL_COLUMNS = ("id", "slug", "name_de", "category", "unit", "description",
                         "extra_json", "updated_at")
MATERIAL_CATALOG_FIELDS = ("name_de", "category", "unit", "description")
MATERIAL_CATALOG_SOURCE = "crates/ingestion/src/pipeline.rs"


def _parse_material_catalog(text):
    """Read the reviewed literal-array grammar, never evaluate Rust or guess escapes.

    This is deliberately not a Rust parser. Only top-level imports/line comments
    may precede the constant; attributes, macros, raw/escaped strings, block
    comments and changed tuple types need review rather than partial extraction.
    Code after the declaration (including the seed writer) is not interpreted.
    """
    declarations = list(re.finditer(r"(?m)^[ \t]*const[ \t]+MATERIAL_CATALOG\b", text))
    if (len(declarations) != 1
            or len(re.findall(r"\bconst[ \t\r\n]+MATERIAL_CATALOG\b", text)) != 1
            or re.search(r"\r(?!\n)", text)):
        raise ValueError("expected one literal MATERIAL_CATALOG declaration")
    position = declarations[0].start()
    prefix = re.compile(r"[ \t\r\n]+|//[^\r\n]*|use[ \t]+[A-Za-z0-9_:{} ,]+;")
    preamble, offset = text[:position], 0
    while offset < len(preamble):
        match = prefix.match(preamble, offset)
        if not match:
            raise ValueError("unreviewed material catalog declaration context")
        offset = match.end()
    trivia = re.compile(r"(?:[ \t\r\n]+|//[^\r\n]*)*")
    token = re.compile(r'"[^"\\\x00-\x1f]*"|[A-Za-z_][A-Za-z_0-9]*|[&:()[\],;=]')

    def take():
        nonlocal position
        position = trivia.match(text, position).end()
        match = token.match(text, position)
        if not match:
            raise ValueError("unsupported material catalog syntax")
        position = match.end()
        return match[0]

    def require(expected):
        if take() != expected:
            raise ValueError("unexpected material catalog literal structure")

    header = "const MATERIAL_CATALOG : & [ ( & str , & str , & str , & str , & str ) ] = & ["
    for expected in header.split():
        require(expected)
    catalog = {}
    next_token = take()
    while next_token != "]":
        if next_token != "(":
            raise ValueError("expected a material catalog tuple")
        values = []
        for i in range(5):
            if i:
                require(",")
            value = take()
            if not value.startswith('"'):
                raise ValueError("expected an unescaped material catalog string")
            values.append(value[1:-1])
        next_token = take()
        if next_token == ",":
            next_token = take()
        if next_token != ")":
            raise ValueError("expected exactly five material catalog fields")
        slug, *fields = values
        if not slug.strip() or slug in catalog:
            raise ValueError("empty or duplicate material catalog slug")
        catalog[slug] = dict(zip(MATERIAL_CATALOG_FIELDS, fields))
        next_token = take()
        if next_token == ",":
            next_token = take()
        elif next_token != "]":
            raise ValueError("expected a material catalog tuple separator")
    require(";")
    if not catalog:
        raise ValueError("empty material catalog")
    return catalog


def load_material_catalog(commit: str, source_tree: Path):
    """Return expected rows plus source provenance, not binary attestation.

    Use the immutable Git object, not HEAD, generated trader JSON, or a caller's
    catalog file. The exported source must also match byte for byte. Disable
    replacement objects so a local replace ref cannot supply different content.
    """
    if not isinstance(commit, str) or not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", commit):
        raise ValueError("material catalog requires a full commit object ID")
    git = ["git", "--no-replace-objects", "-C", str(ROOT), "cat-file"]
    try:
        if subprocess.check_output([*git, "-t", commit]) != b"commit\n":
            raise ValueError("material catalog source is not a commit")
        raw = subprocess.check_output([*git, "blob", f"{commit}:{MATERIAL_CATALOG_SOURCE}"])
    except subprocess.CalledProcessError as error:
        raise ValueError("cannot read the committed material catalog") from error
    exported = Path(source_tree)
    for part in ("", *Path(MATERIAL_CATALOG_SOURCE).parts):
        exported /= part
        if exported.is_symlink():
            raise ValueError("material catalog export must not traverse symlinks")
    if not exported.is_file() or exported.read_bytes() != raw:
        raise ValueError("exported material catalog differs from the commit")
    catalog = _parse_material_catalog(raw.decode("utf-8"))
    canonical = json.dumps(catalog, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    return catalog, {
        "commit": commit,
        "source_path": MATERIAL_CATALOG_SOURCE,
        "source_sha256": hashlib.sha256(raw).hexdigest(),
        "exported_source_matches_commit": True,
        "catalog_sha256": hashlib.sha256(canonical).hexdigest(),
        "catalog_digest_definition": "UTF-8 JSON slug map; sort_keys=True, ensure_ascii=False, separators=(',', ':')",
        "binary_catalog_binding_verified": False,
        "scope": "partial versioned-source comparison only; Rust execution, write attribution and "
                 "the compiled binary's embedded catalog are not verified; no full audit or release authorization",
    }


def verify_material_catalog(source: Path, first_boot: Path, second_boot: Path, *, catalog) -> dict:
    """Match every private v19 material row, even unchanged but incorrect contents.

    Slug sets and four seed-owned TEXT fields must match exactly in all phases.
    IDs, extra_json, timestamps and sequences remain the responsibility of the
    separate mandatory verify_seed_table_deltas check; no defaults are invented.
    The caller must obtain catalog through load_material_catalog for provenance.
    """
    if (not isinstance(catalog, dict) or not catalog
            or any(type(slug) is not str or not slug.strip() or not isinstance(row, dict)
                   or set(row) != set(MATERIAL_CATALOG_FIELDS)
                   or any(type(value) is not str for value in row.values())
                   for slug, row in catalog.items())):
        raise ValueError("invalid expected material catalog")
    verified = {}
    with private_snapshots(source, first_boot, second_boot) as snapshots:
        for phase, conn in snapshots:
            if conn.execute("PRAGMA main.user_version").fetchone() != (19,):
                raise ValueError(f"{phase}: expected v19 material catalog snapshot")
            _, _, rows, _ = _seed_table(phase, conn, "materials", SEED_MATERIAL_COLUMNS)
            actual = {row["slug"]: row for row in rows.values()}
            if actual.keys() != catalog.keys():
                raise ValueError(f"{phase}: material catalog slug set differs")
            for slug, expected in catalog.items():
                if any(not _same_sqlite_value(actual[slug][field], expected[field])
                       for field in MATERIAL_CATALOG_FIELDS):
                    raise ValueError(f"{phase}: material contents differ from the expected catalog")
            verified[phase] = len(actual)
    return {"columns": ["slug", *MATERIAL_CATALOG_FIELDS], "rows_by_phase": verified,
            "all_rows_match_expected_catalog": True}


def _seed_column_shape(name):
    # Declared type, NOT NULL, primary-key position (as in table_xinfo).
    if name == "id":
        return "INTEGER", 0, 1
    if name in ("lat", "lon", "min_quantity_kg", "max_quantity_kg"):
        return "REAL", 0, 0
    if name in LEGACY_TRADER_COLUMNS:
        return "INTEGER", 1, 0
    return "TEXT", 1, 0


def _seed_table(phase, conn, table, columns):
    info = conn.execute(f"PRAGMA main.table_list('{table}')").fetchone()
    fields = conn.execute(f"PRAGMA main.table_xinfo('{table}')").fetchall()
    actual = {row[1]: (row[2].upper(), row[3], row[5]) for row in fields}
    if table == "traders":
        columns += tuple(name for name in LEGACY_TRADER_COLUMNS if name in actual)
    if (not info or info[:3] != ("main", table, "table") or info[4] or any(row[6] for row in fields)
            or actual != {name: _seed_column_shape(name) for name in columns}):
        raise ValueError(f"{phase}: unexpected {table} column contract")
    # Old and freshly created databases can have different physical order and
    # defaults. Match by name and require defaults to survive both boots.
    defaults = {row[1]: row[4] for row in fields}
    # table_xinfo does not distinguish an ordinary INTEGER PRIMARY KEY. Require
    # the reviewed declaration in addition to the actual sequence observations.
    ddl, = conn.execute("SELECT sql FROM main.sqlite_schema WHERE type='table' AND name=?", (table,)).fetchone()
    if not re.search(r"[(,]\s*id\s+INTEGER\s+PRIMARY\s+KEY\s+AUTOINCREMENT\s*[,)]", ddl, re.I | re.ASCII):
        raise ValueError(f"{phase}: expected {table} AUTOINCREMENT declaration")

    rows, slugs = {}, set()
    for row in conn.execute(f"SELECT {','.join(columns)} FROM main.{table} NOT INDEXED"):
        key, slug = row[:2]
        if (type(key) is not int or key <= 0 or key in rows
                or type(slug) is not str or not slug.strip() or slug in slugs):
            raise ValueError(f"{phase}: invalid {table} identity")
        rows[key] = dict(zip(columns, row))
        slugs.add(slug)
    if not rows:
        raise ValueError(f"{phase}: empty {table}")
    sequences = conn.execute("SELECT seq FROM main.sqlite_sequence WHERE name=?", (table,)).fetchall()
    if len(sequences) != 1 or type(sequences[0][0]) is not int or sequences[0][0] < max(rows):
        raise ValueError(f"{phase}: invalid {table} sequence")
    return columns, (info[5], defaults), rows, sequences[0][0]


def _seed_changes(columns, before, after):
    changes = {}
    for key, old in before.items():
        new = after[key]
        fields = {name for name in columns if not _same_sqlite_value(old[name], new[name])}
        if fields:
            changes[key] = fields
    return changes


def _change_totals(changes):
    counts = Counter(name for fields in changes.values() for name in fields)
    return {"changed_rows": len(changes), "field_row_counts": dict(sorted(counts.items()))}


def _utc_time_key(stamp, *, seed=False):
    # fromisoformat alone truncates Chrono's nanoseconds at Python's precision.
    match = re.fullmatch(r"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})"
                         r"(?:\.([0-9]{1,9}))?\+00:00", stamp) if isinstance(stamp, str) else None
    if not match or (seed and len(match[2] or "") != 9):
        raise ValueError("expected a UTC seed or boot timestamp")
    return datetime.fromisoformat(match[1]), int((match[2] or "").ljust(9, "0"))


def _material_stamp(phase, rows, changes, window):
    if len(changes) != len(rows) or any(fields != {"updated_at"} for fields in changes.values()):
        raise ValueError(f"{phase}: materials must change only the timestamp on every row")
    clocks = {row["updated_at"] for row in rows.values()}
    if len(clocks) != 1:
        raise ValueError(f"{phase}: materials must share one seed timestamp")
    stamp = next(iter(clocks))
    start, end = window
    if not start <= _utc_time_key(stamp, seed=True) <= end:
        raise ValueError(f"{phase}: materials timestamp outside boot window")
    return stamp


def _check_first_trader_writes(rows, changes, stamp):
    preserved = {"first_seen_at", "website_checked_at", *LEGACY_TRADER_COLUMNS}
    text_fields = [c for c in SEED_TRADER_COLUMNS if c not in preserved and _seed_column_shape(c)[0] == "TEXT"]
    for key, fields in changes.items():
        row = rows[key]
        if fields & preserved:
            raise ValueError("first boot: traders changed a preserved column")
        if "updated_at" not in fields or row["updated_at"] != stamp:
            raise ValueError("first boot: traders changed without the shared seed timestamp")
        if (row["country"], row["min_quantity_kg"], row["max_quantity_kg"]) != ("DE", None, None):
            raise ValueError("first boot: traders did not write the seed-owned country and quantities")
        if (any(type(row[c]) is not str for c in text_fields)
                or any(row[c] is not None and type(row[c]) is not float for c in ("lat", "lon"))):
            raise ValueError("first boot: unexpected trader storage class")
        # A hash change, GEO change or explicit clear drift must be visible.
        # This is necessary but does not prove which condition caused the write.
        if not fields.intersection({"extra_json", "lat", "lon", *CLEAR_DEFAULTS}):
            raise ValueError("first boot: no possible trader seed write trigger")


def verify_seed_table_deltas(source: Path, first_boot: Path, second_boot: Path, *, boot_windows) -> dict:
    """Check both transitions on private v19 copies and return aggregate deltas.

    This is a conservative seed-only profile for an existing catalog: material
    contents must not change, even to another valid catalog. The first trader
    write's content is not attributed to the seed by this comparison.
    """
    windows = [(_utc_time_key(start), _utc_time_key(end)) for start, end in boot_windows]
    first_window, second_window = windows
    if not first_window[0] <= first_window[1] <= second_window[0] <= second_window[1]:
        raise ValueError("seed boot windows are reversed or overlap")

    with private_snapshots(source, first_boot, second_boot) as snapshots:
        for phase, conn in snapshots:
            if conn.execute("PRAGMA main.user_version").fetchone() != (19,):
                raise ValueError(f"{phase}: expected v19 seed snapshot")

        # seed_metadata uses the same timestamp for materials and traders.
        stamps = []
        result = {}
        for table, required in (("materials", SEED_MATERIAL_COLUMNS), ("traders", SEED_TRADER_COLUMNS)):
            columns, schema, before, before_seq = _seed_table(*snapshots[0], table, required)
            summary = {"columns": list(columns), "rows": len(before), "sequence_by_phase": [before_seq]}
            for i, (phase, conn) in enumerate(snapshots[1:]):
                current_columns, current_schema, after, seq = _seed_table(phase, conn, table, required)
                if current_columns != columns or current_schema != schema:
                    raise ValueError(f"{phase}: {table} column contract changed")
                if after.keys() != before.keys() or any(after[k]["slug"] != before[k]["slug"] for k in before):
                    raise ValueError(f"{phase}: {table} identity mapping changed")
                changes = _seed_changes(columns, before, after)
                if table == "materials":
                    stamps.append(_material_stamp(phase, after, changes, windows[i]))
                elif i == 0:
                    _check_first_trader_writes(after, changes, stamps[0])
                elif changes:
                    raise ValueError(f"{phase}: traders changed after the first boot")
                if seq - before_seq != len(changes):
                    raise ValueError(f"{phase}: {table} sequence does not match the row delta")
                summary[("first_vs_source", "second_vs_first")[i]] = _change_totals(changes)
                summary["sequence_by_phase"].append(seq)
                before, before_seq = after, seq
            result[table] = summary
        return result


def _delta_geo_matches(seed_row, new_row, clears) -> bool:
    """On any coordinate change, check both components of the seed contract."""
    if "geo" in clears:
        # Only SQL NULL is the stored empty GEO default, never an empty string.
        return all(key in new_row and new_row[key] is None for key in ("lat", "lon"))
    for key, bound in (("lat", 90), ("lon", 180)):
        raw = seed_row.get(key)
        stored = new_row.get(key)
        # build.rs emits strings parsed by Rust as f64. Python float() alone
        # would also accept underscores, surrounding whitespace and non-ASCII digits.
        if (not isinstance(raw, str) or not raw.isascii() or raw.strip() != raw
                or "_" in raw or type(stored) not in (int, float)):
            return False
        try:
            expected = float(raw)
        except ValueError:
            return False  # Includes absent coordinates without an explicit clear.
        if not (-bound <= expected <= bound and -bound <= stored <= bound):
            return False
        # Match the seed writer's numeric equality, not the decimal spelling.
        if stored != expected:
            return False
    return True


def _delta_enrichment_matches(field, old, new, seed_value) -> bool:
    """Check a changed enrichment field without an explicit clear directive."""
    if not all(isinstance(value, str) for value in (old, new, seed_value)):
        return False
    fallback = CLEAR_DEFAULTS[field]
    if seed_value == "":
        # keep_strict in seed_traders.rs supplies a fallback only if the DB
        # and seed were both empty. A populated DB value must instead survive.
        return old == "" and new == fallback
    if new != seed_value or not new.strip():
        return False
    # The release check is deliberately stricter than literal seed equality:
    # an empty default in the seed cannot authorize withdrawing an old claim.
    if field == "website_status":
        return new in ("aktiv", "tot", "blockiert") or (old == "" and new == fallback)
    if field in ("dropoff_json", "pickup_json", "certifications"):
        try:
            value = json.loads(new)
            previous = json.loads(old or fallback)
        except ValueError:
            return False
        if field == "certifications":
            if not isinstance(value, list) or not all(isinstance(v, str) for v in value):
                return False
            return bool(value) or previous == []
        if not isinstance(value, dict) or not isinstance(previous, dict):
            return False
        if isinstance(previous.get("allowed"), bool) and not isinstance(value.get("allowed"), bool):
            return False
        return bool(value) or previous == {}
    return True


def _delta_parse_directive(raw, allowed_tokens):
    """Return a directive token set, or ``None`` when it is malformed.

    The seed compiler only accepts a comma-separated string with known,
    non-duplicated tokens.  Anything else (including a JSON list) must fail
    closed in this diagnostic instead of being silently coerced.
    """
    if raw is None:
        # An explicit JSON null is not an absent directive: the seed compiler
        # requires a string, so null must fail closed here as malformed.
        return None
    if not isinstance(raw, str):
        return None
    if not raw.strip():
        return set()
    tokens = [token.strip() for token in raw.split(",")]
    if any(not token or token not in allowed_tokens for token in tokens):
        return None
    if len(tokens) != len(set(tokens)):
        return None
    return set(tokens)


def _delta_directives(slug_row):
    """Parse and validate clear/preserve directives for one seed row."""
    clears = _delta_parse_directive(slug_row.get("clear_fields", ""), DELTA_CLEAR_TOKENS)
    preserves = _delta_parse_directive(
        slug_row.get("preserve_fields", ""), DELTA_PRESERVE_TOKENS)
    if clears is None or preserves is None:
        return None, None
    # Mirror the seed compiler: a clear/preserve directive may only accompany
    # an empty seed value.  A populated value makes the directive contradictory.
    empty_fields = (clears - {"geo"}) | preserves
    if "geo" in clears:
        empty_fields.update(("lat", "lon"))
    if any(slug_row.get(field, "") != "" for field in empty_fields):
        return None, None
    return clears, preserves


def evaluate_clear_directives(seed, after):
    """Check every explicit clear, even if the row is missing or unchanged."""
    violations = []
    checked = 0
    for slug, dossier in sorted(seed.items()):
        clears, _ = _delta_directives(dossier)
        if clears is None:
            violations.append({"slug": slug, "reason": "malformed seed directive"})
            continue
        if not clears:
            continue
        if slug not in after:
            violations.append({"slug": slug, "reason": "missing clear target"})
            continue
        row = after[slug]
        checked += 1
        if "geo" in clears and not _delta_geo_matches(dossier, row, clears):
            violations.append({"slug": slug, "clear": "geo"})
        for field in sorted(clears - {"geo"}):
            if row.get(field) != CLEAR_DEFAULTS[field]:
                violations.append({"slug": slug, "clear": field})
    return {"cleared_rows_checked": checked, "violations": violations,
            "all_clears_applied": not violations}


def evaluate_effective_delta(before, after, seed):
    """Evaluate the *partial* projected seed delta between two trader maps.

    This is intentionally not a full audit: ``notes``, ``extra_json`` and
    ``updated_at`` are counted as changed fields when present in the compared
    trader rows, but are never explained by the projection, and no other
    table is inspected.  Therefore ``full_audit_implemented`` and
    ``all_changes_explained_by_seed`` are always ``False`` here.  Downstream
    gates must fail closed on that result until a real full audit exists.

    ``partial_projected_seed_check_ok`` is only a statement about the selected
    projected columns: inserts/deletions, preserved-field changes, blanking
    of enrichment/geo values without an explicit clear directive, malformed
    directives and values differing from the seed projection are unexplained.
    """
    if not all(isinstance(rows, dict) for rows in (before, after, seed)):
        raise ValueError("expected before, after and seed maps")
    changed = []
    field_counts = {}
    unexplained = []

    def note_change(slug, fields):
        changed.append({"slug": slug, "fields": list(fields)})
        for field in fields:
            field_counts[field] = field_counts.get(field, 0) + 1

    def explain_failure(slug, field, reason):
        unexplained.append({"slug": slug, "field": field, "reason": reason})

    for slug in sorted(set(before) | set(after)):
        if slug not in before:
            note_change(slug, ["__new_row__"])
            explain_failure(slug, "__new_row__",
                            "inserted row is outside the projected seed check")
            continue
        if slug not in after:
            note_change(slug, ["__deleted_row__"])
            explain_failure(slug, "__deleted_row__",
                            "deleted row is outside the projected seed check")
            continue

        old_row = before[slug] or {}
        new_row = after[slug] or {}
        # Compare stored types and values as-is, including SQL NULL vs empty text.
        fields = [c for c in SNAPSHOT_COLUMNS
                  if type(old_row.get(c)) is not type(new_row.get(c))
                  or old_row.get(c) != new_row.get(c)]
        if not fields:
            continue
        note_change(slug, fields)

        seed_row = seed.get(slug)
        if not isinstance(seed_row, dict):
            for field in fields:
                if field in DELTA_IGNORED_FIELDS:
                    continue
                explain_failure(slug, field, "no seed row for changed trader")
            continue

        clears, preserves = _delta_directives(seed_row)
        if clears is None or preserves is None:
            for field in fields:
                if field in DELTA_IGNORED_FIELDS:
                    continue
                explain_failure(slug, field, "malformed seed directive")
            continue

        for field in fields:
            if field in DELTA_IGNORED_FIELDS:
                continue
            new_value = new_row.get(field)
            seed_value = seed_row.get(field)
            if field in preserves:
                explain_failure(slug, field, "preserved field changed")
            elif field in ("lat", "lon"):
                if not _delta_geo_matches(seed_row, new_row, clears):
                    explain_failure(slug, field, "coordinate pair differs from seed or clear")
            elif field in clears:
                if new_value != CLEAR_DEFAULTS[field]:
                    explain_failure(slug, field, "clear default not applied")
            elif field in CLEAR_DEFAULTS:
                if not _delta_enrichment_matches(field, old_row.get(field), new_value, seed_value):
                    explain_failure(slug, field, "unproven enrichment change or implicit withdrawal")
            elif not isinstance(seed_value, str) or new_value != seed_value:
                # A blank core field (including an unpreserved address) is a
                # real replacement. A missing or malformed value is not.
                explain_failure(slug, field, "value differs from seed projection")

    return {
        "changed_trader_count": len(changed),
        "changed_field_row_counts": field_counts,
        "changed_rows": changed,
        "seed_rows_total": len(seed),
        "seed_rows_with_clear_fields": sum(
            1 for r in seed.values() if isinstance(r, dict)
            and isinstance(r.get("clear_fields"), str) and r["clear_fields"].strip()),
        "unexplained_changes": unexplained,
        "partial_projected_seed_check_ok": not unexplained,
        "partial_projected_seed_check_scope": DELTA_PARTIAL_SCOPE,
        "full_audit_implemented": False,
        "all_changes_explained_by_seed": False,
    }


def counts(db: Path) -> dict:
    conn = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
    conn.execute("PRAGMA query_only=ON")
    out = {}
    for t in ("traders", "materials", "prices", "current_prices", "trader_materials"):
        try:
            out[t] = conn.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0]
        except sqlite3.Error:
            out[t] = None
    conn.close()
    return out


def parse_boot_json(text: str):
    def reject_constant(value):
        raise ValueError(f"non-standard JSON constant: {value}")

    def unique_object(pairs):
        obj = dict(pairs)
        if len(obj) != len(pairs):
            raise ValueError("duplicate JSON key")
        return obj

    return json.loads(text, object_pairs_hook=unique_object, parse_constant=reject_constant)


def boot_measurements(text: str, address: str):
    """Read the seed completion and successful bind from the candidate's own log."""
    written = None
    listening = False
    for line in text.splitlines():
        try:
            record = parse_boot_json(line)
        except ValueError:
            continue  # Can include an incomplete last line while the process runs.
        if not isinstance(record, dict) or record.get("level") != "INFO":
            continue
        fields = record.get("fields")
        message = fields.get("message") if isinstance(fields, dict) else None
        if not isinstance(message, str):
            continue
        if (record.get("target") == "schrott_mcp_server" and fields.get("listener_bound") is True
                and message == f"schrott-mcp listening on {address}"):
            listening = True
        if record.get("target") == "schrott_mcp_ingestion::pipeline":
            match = re.fullmatch(r"ingestion: trader seed up to date \(([0-9]+) rows written\)", message)
            if match:
                if written is not None:
                    raise ValueError("ambiguous seed measurement")
                written = int(match[1])
    return written, listening


def checked_health(port: int):
    """Contact only the private listener (no proxies or redirects)."""
    with closing(http.client.HTTPConnection("127.0.0.1", port, timeout=0.5)) as client:
        client.request("GET", "/health")
        response = client.getresponse()
        body = response.read(1025)
    if response.status != 200 or len(body) > 1024:
        raise ValueError("unexpected health status or oversized body")
    text = body.decode("utf-8")
    payload = parse_boot_json(text)
    if not isinstance(payload, dict) or payload.get("ok") is not True or payload.get("service") != "schrott-mcp":
        raise ValueError("unexpected health response")
    return response.status, text


def boot(label: str, port: int, data_dir: Path) -> dict:
    """Return measurements only after a healthy private seed boot and an intentional stop."""
    if label not in ("first", "second"):
        raise ValueError("unexpected probe boot label")
    address = f"127.0.0.1:{port}"
    log = PROBE / f"candidate-{label}-boot.log"
    env = dict(os.environ)
    env["RUST_LOG"] = "info"
    started_utc = now()
    with log.open("wb") as fh:
        proc = subprocess.Popen(
            [str(SERVER), "--data-dir", str(data_dir), "--bind", address],
            stdout=fh, stderr=subprocess.STDOUT, env=env, cwd=str(SRC),
        )
        written = health = http_status = None
        listening = healthy = terminated = False
        # One bounded window for seed and health, shorter than the scheduler delay.
        deadline = time.monotonic() + 10
        try:
            while proc.poll() is None and time.monotonic() < deadline:
                written, listening = boot_measurements(log.read_text(errors="replace"), address)
                if written is not None and listening:
                    try:
                        http_status, health = checked_health(port)
                        healthy = time.monotonic() < deadline
                        break
                    except (OSError, http.client.HTTPException):
                        pass  # Retry transient connection errors, not invalid health responses.
                time.sleep(0.1)
        finally:
            if proc.poll() is None:
                proc.send_signal(signal.SIGTERM)
                terminated = True
                try:
                    proc.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=20)
    stopped_utc = now()
    if written is None or (label == "second" and written != 0):
        raise ValueError(f"{label} boot: absent or non-idempotent seed measurement")
    if not listening or not healthy:
        raise ValueError(f"{label} boot: missing successful listener bind or health response")
    if not terminated or proc.returncode != -signal.SIGTERM:
        raise ValueError(f"{label} boot: missing controlled SIGTERM exit")
    final_log = log.read_text(errors="replace")
    if boot_measurements(final_log, address) != (written, True):
        raise ValueError(f"{label} boot: inconsistent final boot log")
    return {
        "label": label,
        "started_utc": started_utc,
        "stopped_utc": stopped_utc,
        "log": str(log.relative_to(ROOT)),
        "seed_rows_written": written,
        "listener_address": address,
        "health_http_status": http_status,
        "health_response": health,
        "health_ok": healthy,
        "terminated_by_probe_sigterm": terminated,
        "exit_code": proc.returncode,
        "exit_meaning": "Probe sent SIGTERM after seed completion, listener bind and health check.",
        "log_sha256": sha256(log),
        "log_lines": final_log.splitlines(),
    }


def worker_query(sql: str) -> dict:
    req = json.dumps({"sql": sql})
    proc = subprocess.run(
        [str(WORKER), str(DATA)], input=req, capture_output=True, text=True,
    )
    if proc.returncode != 0:
        return {"ok": False, "stdout": proc.stdout, "stderr": proc.stderr,
                "exit_code": proc.returncode}
    return json.loads(proc.stdout)


def sql_literal(value: str) -> str:
    return "'" + value.replace("'", "''") + "'"


def tree_binding(head: str) -> dict:
    """Measure the exported tree against the commit's git object hashes."""
    expected = {}
    for line in subprocess.check_output(
            ["git", "-C", str(ROOT), "ls-tree", "-r", head], text=True).splitlines():
        meta, path = line.split("\t", 1)
        expected[path] = meta.split()[2]
    actual = {}
    for path in sorted(Path(SRC).rglob("*")):
        if not path.is_file():
            continue
        rel = str(path.relative_to(SRC))
        actual[rel] = subprocess.check_output(
            ["git", "hash-object", str(path)], text=True).strip()
    listing = "".join(f"{h} {p}\n" for p, h in sorted(actual.items()))
    mismatched = sorted(set(expected) ^ set(actual)) + \
        sorted(p for p in set(expected) & set(actual) if expected[p] != actual[p])
    return {
        "commit": head,
        "expected_files": len(expected),
        "exported_files": len(actual),
        "mismatched_or_missing": mismatched,
        "identical_to_commit": not mismatched,
        "exported_tree_object_list_sha256": hashlib.sha256(listing.encode()).hexdigest(),
    }


def run_format_check() -> dict:
    """Actually run cargo fmt --check in the exported tree and keep its log."""
    log = PROBE / "fmt-check.log"
    env = dict(os.environ)
    env.update({
        "HOME": "/root", "CARGO_HOME": "/root/.cargo", "RUSTUP_HOME": "/root/.rustup",
        "PATH": "/root/.cargo/bin:" + env.get("PATH", ""),
    })
    proc = subprocess.run(
        ["/root/.cargo/bin/cargo", "fmt", "--all", "--", "--check"],
        cwd=str(SRC), env=env, capture_output=True, text=True)
    log.write_text(
        "command: cargo fmt --all -- --check\n"
        f"cwd: {SRC}\n"
        f"exit_code: {proc.returncode}\n"
        f"stdout:\n{proc.stdout}\n"
        f"stderr:\n{proc.stderr}\n")
    return {
        "command": "cargo fmt --all -- --check",
        "cwd": str(SRC),
        "exit_code": proc.returncode,
        "passed": proc.returncode == 0,
        "log": str(log.relative_to(ROOT)),
        "log_sha256": sha256(log),
        "output": (proc.stdout + proc.stderr).strip(),
    }


def production_fingerprint() -> dict:
    """Full read-only fingerprint of every production trader row."""
    rows = rows_of(PROD / "public.db")
    payload = json.dumps(
        {slug: {k: rows[slug][k] for k in ("name", "city", "street", "postcode", "phone",
                                           "email", "website", "website_status", "status",
                                           "lat", "lon", "dropoff_json", "pickup_json")}
         for slug in sorted(rows)},
        sort_keys=True, ensure_ascii=False)
    return {
        "trader_rows": len(rows),
        "sha256": hashlib.sha256(payload.encode()).hexdigest(),
    }


def production_state(target_slugs) -> dict:
    """Measured proof that production is untouched by the probe."""
    installed = {}
    for name in ("schrott-mcp-server", "schrott-mcp-query-worker"):
        path = Path("/usr/local/bin") / name
        installed[name] = sha256(path) if path.exists() else None
    start = subprocess.run(
        ["systemctl", "show", "schrott-mcp.service", "-p", "ExecMainStartTimestamp",
         "--value"], capture_output=True, text=True).stdout.strip()
    rows = rows_of(PROD / "public.db", target_slugs)
    rollout_backups = sorted(
        p.name for p in Path("/root/Documents/schrott-mcp-rollout-backups").glob("rollout-*")
    )
    return {
        "installed_binary_sha256": installed,
        "service_start_timestamp": start,
        "target_rows": {s: {k: rows[s][k] for k in ("name", "lat", "lon", "status", "dropoff_json")}
                        for s in target_slugs if s in rows},
        "rollout_backup_dirs": rollout_backups,
    }


def test_log_block(probe_dir: Path) -> dict:
    """Digest and summarise this release's own workspace test log."""
    import re
    log = probe_dir / "workspace-tests.log"
    block = {
        "log": str(log.relative_to(ROOT)) if log.exists() else None,
        "log_sha256": sha256(log) if log.exists() else None,
        "summary": None,
    }
    if log.exists():
        pattern = re.compile(r"^test result: .*?(\d+) passed; (\d+) failed; (\d+) ignored;")
        passed = failed = ignored = suites = 0
        for line in log.read_text().splitlines():
            match = pattern.match(line.strip())
            if match:
                suites += 1
                passed += int(match.group(1))
                failed += int(match.group(2))
                ignored += int(match.group(3))
        block["summary"] = {"suites": suites, "passed": passed, "failed": failed,
                            "ignored": ignored}
    return block


def target_slug_file_block() -> dict:
    """Keep the release's target-row list inside the evidence bundle."""
    path = os.environ.get("PROBE_TARGET_SLUGS_FILE")
    if not path:
        return {"source": None, "slugs": list(DEFAULT_PROBE_TARGET_SLUGS)}
    src = Path(path)
    if not src.exists():
        return {"source": str(src), "slugs": None}
    dest = PROBE / "probe-target-slugs.json"
    shutil.copy2(src, dest)
    return {
        "source": str(src),
        "bundle_copy": str(dest.relative_to(ROOT)),
        "bundle_copy_sha256": sha256(dest),
        "slugs": json.loads(dest.read_text()),
    }


def _generated_seed(build_dir):
    # Cargo versions differ in the placement of the build hash. Never combine
    # outputs from different builds, even across the two directory layouts.
    directories = [path for crate in ("schrott-mcp-ingestion/*", "schrott-mcp-ingestion-*")
                   for path in build_dir.glob(f"{crate}/out/seed_traders")]
    if len(directories) != 1:
        raise ValueError("expected a single generated seed output directory")
    paths = sorted(directories[0].glob("*.json"))
    # Mirror SEED_FILES in seed_traders.rs and the nonempty states in build.rs.
    if [p.stem for p in paths] != "bb be bw by hb he hh mv ni nw rp sh sl sn st th".split():
        raise ValueError("unexpected state files in generated seed output")
    seed, files = {}, []
    for path in paths:
        raw = path.read_bytes()
        files.append({"path": str(path.relative_to(ROOT)), "sha256": hashlib.sha256(raw).hexdigest()})
        rows = json.loads(raw)
        if not isinstance(rows, list) or not rows:
            raise ValueError("expected a nonempty list in generated seed output")
        for row in rows:
            slug = row.get("slug") if isinstance(row, dict) else None
            if not isinstance(slug, str) or not slug.strip() or slug in seed:
                raise ValueError("invalid or duplicate slug in generated seed output")
            seed[slug] = row
    return seed, files


def main() -> int:
    PROBE.mkdir(parents=True, exist_ok=True)
    release = os.environ.get("RELEASE_COMMIT", "HEAD")
    head = subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", release], text=True).strip()
    tree = subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", release + "^{tree}"], text=True).strip()
    target_slugs = probe_target_slugs()
    material_catalog, material_evidence = load_material_catalog(head, SRC)
    production_before = production_state(target_slugs)
    production_fingerprint_before = production_fingerprint()
    manifest = {
        "private_only": True,
        "captured_utc": now(),
        "repository_head": head,
        "repository_tree": tree,
        "production_source": "read-only SQLite URI + PRAGMA query_only=ON; SQLite backup API",
        "production_write": False,
        "deployment": False,
        "service_restart": False,
    }

    # --- build / binary binding -------------------------------------------------
    build_log = PROBE / "build.log"
    seed, seed_files = _generated_seed(BUILD / "release/build")
    fmt_check = run_format_check()
    manifest["target_rows_scope"] = target_slug_file_block()
    manifest["target_rows_scope"]["note"] = (
        "Die Scope-Datei benennt die Zeilen, die im Vorzustand schon falsch oder "
        "unvollständig waren; das effektive Delta des Kandidaten kann weitere Zeilen "
        "enthalten (etwa durch die Wiederherstellung einer verwaisten Zeile). Beide "
        "Mengen stehen deshalb getrennt im Manifest.")
    probe_script = Path(__file__).resolve()
    manifest["probe_script"] = {
        "path": str(probe_script.relative_to(ROOT)) if probe_script.is_relative_to(ROOT) else str(probe_script),
        "sha256": sha256(probe_script),
        "note": "Das Skript, das dieses Manifest erzeugt hat; der Digest bindet die "
                "Messlogik an das Artefakt.",
    }
    manifest["build_binding"] = {
        "source_tree": "git archive of the exact commit, exported into target/ before the build",
        "tree_binding": tree_binding(head),
        "build_command": "cargo build --release --locked --offline -p schrott-mcp-server -p schrott-mcp-query-worker",
        "build_log": str(build_log.relative_to(ROOT)),
        "build_log_sha256": sha256(build_log) if build_log.exists() else None,
        "build_log_markers": {
            "release_profile_finished": any(
                "Finished `release` profile" in line
                for line in build_log.read_text().splitlines()) if build_log.exists() else False,
            "seed_codegen": any(
                "seed codegen ok" in line
                for line in build_log.read_text().splitlines()) if build_log.exists() else False,
            "compiling_lines": sum(
                1 for line in build_log.read_text().splitlines()
                if "Compiling " in line) if build_log.exists() else 0,
        },
        "format_check": fmt_check,
        "workspace_tests": test_log_block(PROBE),
        "binary_sha256": {
            "server": sha256(SERVER),
            "query_worker": sha256(WORKER),
        },
        "binary_mtime_utc": {
            "server": datetime.fromtimestamp(SERVER.stat().st_mtime, timezone.utc).isoformat(),
            "query_worker": datetime.fromtimestamp(WORKER.stat().st_mtime, timezone.utc).isoformat(),
        },
        "combined_digest_definition": (
            "combined_db_wal_sha256 = sha256(b'public.db' + sha256(public.db) + "
            "b'public.db-wal' + sha256(public.db-wal)); die -shm-Datei ist bewusst "
            "nicht Teil des Digests, weil sie der flüchtige WAL-Index ist."),
        "seed_codegen_files": seed_files,
        "note": "Release binaries embed debug info with the absolute build path, so the "
                "hash differs from the installed 6b3da663 build even where the machine code "
                "is unchanged. The binding evidence is the exported tree hash plus the "
                "build log and the seed codegen output of that tree.",
    }

    # --- private snapshot + candidate boots -------------------------------------
    manifest["snapshot"] = snapshot_production()
    manifest["source_counts"] = counts(PRISTINE / "public.db")
    manifest["source_digests"] = digest_sidecars(PRISTINE / "public.db")

    # Beide Boots laufen auf DERSELBEN privaten Kopie: nur so beweist der
    # zweite Boot die Idempotenz (0 Zeilen). Der Zustand nach dem ersten Boot
    # wird vor dem zweiten Boot komplett (inklusive WAL) archiviert, damit
    # dessen Digest aus dem Bundle nachrechenbar bleibt.
    copy_to_data_dir(DATA)
    first_snapshot = PROBE / "data-first-boot"
    manifest["phase_timestamps"] = {"probe_started_utc": now()}
    manifest["first_boot"] = boot("first", 46971, DATA)
    manifest["first_boot"]["data_dir"] = str(DATA.relative_to(ROOT))
    manifest["after_first_boot_counts"] = counts(DATA / "public.db")
    manifest["after_first_boot_digests"] = digest_sidecars(DATA / "public.db")
    if first_snapshot.exists():
        shutil.rmtree(first_snapshot)
    shutil.copytree(DATA, first_snapshot)
    manifest["first_boot"]["state_snapshot"] = str(first_snapshot.relative_to(ROOT))
    manifest["first_boot"]["state_snapshot_digests"] = digest_sidecars(first_snapshot / "public.db")
    manifest["phase_timestamps"]["after_first_boot_utc"] = now()

    manifest["second_boot"] = boot("second", 46972, DATA)
    manifest["second_boot"]["data_dir"] = str(DATA.relative_to(ROOT))
    manifest["after_second_boot_counts"] = counts(DATA / "public.db")
    manifest["after_second_boot_digests"] = digest_sidecars(DATA / "public.db")
    manifest["phase_timestamps"]["after_second_boot_utc"] = now()

    # Verify both boots: a later boot could undo an earlier ID swap.
    snapshots = (PRISTINE / "public.db", first_snapshot / "public.db", DATA / "public.db")
    manifest["verified_trader_identities"] = verify_trader_identities(*snapshots)
    manifest["verified_price_history_rows"] = verify_price_history(*snapshots)
    manifest["verified_price_reference_rows"] = verify_price_references(*snapshots)
    boot_windows = [(manifest[key]["started_utc"], manifest[key]["stopped_utc"])
                    for key in ("first_boot", "second_boot")]
    seed_tables = verify_seed_table_deltas(*snapshots, boot_windows=boot_windows)
    if seed_tables["traders"]["first_vs_source"]["changed_rows"] != manifest["first_boot"]["seed_rows_written"]:
        raise ValueError("first boot: trader row delta differs from the seed write count")
    manifest["seed_table_deltas"] = seed_tables
    manifest["material_catalog_check"] = {
        **material_evidence,
        **verify_material_catalog(*snapshots, catalog=material_catalog),
    }
    manifest["verified_price_relations"] = verify_price_relations(*snapshots)

    # --- effective delta --------------------------------------------------------
    before = rows_of(PRISTINE / "public.db")
    after = rows_of(DATA / "public.db")
    effective_delta = evaluate_effective_delta(before, after, seed)
    changed = effective_delta["changed_rows"]
    # Every first-boot change must include updated_at, which the projection counts.
    if len(changed) != manifest["first_boot"]["seed_rows_written"]:
        raise ValueError("projected trader count differs from the seed write count")
    if any(row["slug"] not in seed for row in changed):
        raise ValueError("changed trader missing from generated seed")
    unexplained = effective_delta["unexplained_changes"]
    manifest["effective_delta"] = effective_delta

    # --- clear-directive cross-check over the whole seed corpus -----------------
    manifest["clear_directive_check"] = evaluate_clear_directives(seed, after)
    clear_violations = manifest["clear_directive_check"]["violations"]

    # --- query worker must read every target row -------------------------------
    slugs = [c["slug"] for c in changed]
    literals = ",".join(sql_literal(s) for s in slugs) if slugs else "''"
    sql = (
        "SELECT slug, lat, lon, status, name, street, postcode, phone, website, "
        "website_status, dropoff_json FROM traders WHERE slug IN (" + literals + ") ORDER BY slug"
    )
    worker = worker_query(sql)
    if worker.get("ok"):
        worker_rows = {r[0]: r[1:] for r in worker["ok"]["rows"]}
        manifest["query_worker"] = {
            "binary": str(WORKER.relative_to(ROOT)),
            "binary_sha256": sha256(WORKER),
            "sql_scope": "all slugs of the effective delta (literal IN list)",
            "requested_rows": len(slugs),
            "returned_rows": len(worker_rows),
            "all_targets_read": len(worker_rows) == len(slugs),
            "rows": [
                {"slug": s, "lat": v[0], "lon": v[1], "status": v[2], "name": v[3],
                 "street": v[4], "postcode": v[5], "phone": v[6], "website": v[7],
                 "website_status": v[8], "dropoff_json": v[9]}
                for s, v in sorted(worker_rows.items())
            ],
        }
    else:
        manifest["query_worker"] = worker

    out = PROBE / "predeploy-probe-manifest.json"
    production_after = production_state(target_slugs)
    production_fingerprint_after = production_fingerprint()
    manifest["production_integrity"] = {
        "claim": "the probe performed no production write, no deployment and no service restart",
        "production_untouched": bool(
            production_before["installed_binary_sha256"] == production_after["installed_binary_sha256"]
            and production_before["service_start_timestamp"] == production_after["service_start_timestamp"]
            and production_before["target_rows"] == production_after["target_rows"]
            and production_before["rollout_backup_dirs"] == production_after["rollout_backup_dirs"]),
        "measured_invariants": "installed binary hashes, service start timestamp, "
                               "production target rows and rollout backup dirs are "
                               "identical before and after the probe",
        "installed_binary_sha256_before": production_before["installed_binary_sha256"],
        "installed_binary_sha256_after": production_after["installed_binary_sha256"],
        "installed_binary_unchanged": production_before["installed_binary_sha256"]
        == production_after["installed_binary_sha256"],
        "service_start_before": production_before["service_start_timestamp"],
        "service_start_after": production_after["service_start_timestamp"],
        "service_not_restarted": production_before["service_start_timestamp"]
        == production_after["service_start_timestamp"],
        "target_rows_before": production_before["target_rows"],
        "target_rows_after": production_after["target_rows"],
        "target_rows_unchanged": production_before["target_rows"]
        == production_after["target_rows"],
        "full_production_fingerprint_before": production_fingerprint_before,
        "full_production_fingerprint_after": production_fingerprint_after,
        "full_production_unchanged": production_fingerprint_before["sha256"]
        == production_fingerprint_after["sha256"],
        "rollout_backup_dirs_before": production_before["rollout_backup_dirs"],
        "rollout_backup_dirs_after": production_after["rollout_backup_dirs"],
        "no_rollout_backup_created": production_before["rollout_backup_dirs"]
        == production_after["rollout_backup_dirs"],
        "deployment": False,
        "service_restart": False,
    }
    manifest["phase_timestamps"]["manifest_written_utc"] = now()
    out.write_text(json.dumps(manifest, indent=2, sort_keys=False))
    print(json.dumps({
        "manifest": str(out),
        "first_boot_rows": manifest["first_boot"]["seed_rows_written"],
        "second_boot_rows": manifest["second_boot"]["seed_rows_written"],
        "changed_rows": manifest["effective_delta"]["changed_trader_count"],
        "field_counts": manifest["effective_delta"]["changed_field_row_counts"],
        "all_changes_explained": manifest["effective_delta"]["all_changes_explained_by_seed"],
        "partial_projected_seed_check_ok": manifest["effective_delta"]["partial_projected_seed_check_ok"],
        "full_audit_implemented": manifest["effective_delta"]["full_audit_implemented"],
        "unexplained": unexplained[:10],
        "all_clears_applied": manifest["clear_directive_check"]["all_clears_applied"],
        "clear_violations": clear_violations[:10],
        "worker_read_all": manifest.get("query_worker", {}).get("all_targets_read"),
        "worker_rows": manifest.get("query_worker", {}).get("returned_rows"),
    }, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
