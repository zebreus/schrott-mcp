#!/usr/bin/env python3
"""Read-only diagnostics for MSG tiers, northwest seed corrections and Gotha.

Release verification is disabled pending a trusted bundle and sealed context.
Both the imported result and the explicit --diagnostic-only CLI always report
ok=false and scheduler_verified=false. diagnostic_ok covers seed, price,
step and fetch checks, including consistency with the caller-supplied run
baseline and invocation IDs. Those inputs are not authenticated observations.
The newest step ID per scraper must qualify; a newer forced, manual or
unattested step never falls back to an older passing one.

The databases are read separately, not as a cross-database snapshot. The
seed fingerprints come from the pinned expectations; updated_at alone is not
seed evidence because unchanged rows retain their earlier timestamps.
"""
import argparse
import hashlib
import json
import math
import re
import sqlite3
from contextlib import closing
from datetime import datetime, timezone
from pathlib import Path

MSG = "th-gotha-msg-metallrecycling-msg-schrott-und-meta"
MSG_URL = "https://www.msg-metallrecycling.de/preisliste"
GOTHA = "th-gotha-sdm-gutzmann"
GOTHA_URL = "https://www.sdm-gutzmann.de/preislisten/"
CLEARS = {
    "hh-iserbrook-22589-hamburger-schrotthandel-pruffall-hamburg": ("phone", "website"),
    "ni-buchholz-i-d-n-21244-all-in-schrott-abholung": ("phone",),
    "ni-osnabruck-reinhard-peters-schrottplatz": ("phone",),
    "ni-region-hannover-hildesheim-schrotthandel-f-weber-ort-n-a": ("phone",),
    "nw-leichlingen-muller": ("phone",),
}
PORTAL = "nw-nrw-weit-schrott24-metaloop-online-portal"
SEED_EXPECTATIONS = Path(__file__).with_name(
    "pending-corrections-eadaf8c6-seed-expectations.json"
)
SEED_EXPECTATIONS_SHA256 = "1726746650784d42dbf2365e768e8062e71609a4ba676bbc561b979a0917d37d"
SEED_RELEASE_COMMIT = "1464a7ac9e81fbc75bfe8e95a07acdfeda1515de"
SEED_RELEASE_TREE = "cdc09819e435521cee9462c5e9f4c9960e04136d"
SEED_REHEARSAL_MANIFEST_SHA256 = "4b3717ba6758a79fed4b1b553e23c4ce26a97024f0e4a401058933d33dc21386"


_INSTANT_RE = re.compile(
    r"([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})(?:\.([0-9]{1,9}))?(Z|\+00:00)")
_EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)
_TERMINAL = ("ok", "partial", "warning")


class _InvalidInput(ValueError):
    """An anticipated failure at an input-validation boundary."""


def parse_utc_ns(value):
    """Exact epoch nanoseconds for a UTC instant, or None if malformed."""
    if not isinstance(value, str):
        return None
    match = _INSTANT_RE.fullmatch(value)
    if match is None:
        return None
    year, month, day, hour, minute, second = (int(match.group(i)) for i in range(1, 7))
    fraction = match.group(7) or ""
    padded = (fraction + "000000000")[:9]
    try:
        instant = datetime(year, month, day, hour, minute, second,
                           int(padded[:6]), tzinfo=timezone.utc)
    except ValueError:
        return None
    delta = instant - _EPOCH
    return ((delta.days * 86400 + delta.seconds) * 1_000_000_000
            + delta.microseconds * 1000 + int(padded[6:]))


def connect(path):
    try:
        db = sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)
    except ValueError:
        raise _InvalidInput("invalid database path") from None
    try:
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA query_only=ON")
    except BaseException:
        db.close()
        raise
    return db


def validate_input_schema(public, internal):
    """Reject incomplete input schemas before indexing SELECT * rows."""
    required = (
        (public, {
            "traders": {"id", "slug", "phone", "website", "extra_json", "notes",
                        "dropoff_json", "pickup_json", "street", "postcode", "city"},
            "prices": {"id", "trader_id", "material_id", "variant", "source_url",
                       "extra_json", "price_kind", "confidence", "price", "unit", "currency",
                       "published", "source_type", "observed_at", "published_at"},
            "materials": {"id", "unit"},
            "current_prices": {"trader_id", "material_id", "variant", "price_id"},
        }),
        (internal, {
            "ingestion_runs": {"id", "started_at", "finished_at", "status"},
            "ingestion_steps": {"id", "run_id", "scraper", "status", "items_upserted",
                                "message", "started_at", "finished_at"},
            "raw_fetches": {"run_id", "scraper", "url", "status_code", "byte_len"},
        }),
    )
    for db, tables in required:
        for table, columns in tables.items():
            present = {row[1] for row in db.execute(f"PRAGMA table_info({table})")}
            if not columns <= present:
                raise _InvalidInput("input database schema is incomplete")


def load_seed_expectations():
    raw = SEED_EXPECTATIONS.read_bytes()
    if hashlib.sha256(raw).hexdigest() != SEED_EXPECTATIONS_SHA256:
        raise _InvalidInput("seed expectation manifest digest mismatch")
    try:
        expectations = json.loads(raw)
    except (ValueError, RecursionError):
        raise _InvalidInput("seed expectation manifest is invalid JSON") from None
    expected_slugs = set(CLEARS) | {GOTHA, PORTAL}
    if not isinstance(expectations, dict):
        raise _InvalidInput("seed expectation manifest must be an object")
    rows = expectations.get("traders")
    if (not isinstance(rows, dict)
            or expectations.get("release_commit") != SEED_RELEASE_COMMIT
            or expectations.get("release_tree") != SEED_RELEASE_TREE
            or expectations.get("rehearsal_manifest_sha256") != SEED_REHEARSAL_MANIFEST_SHA256
            or set(rows) != expected_slugs):
        raise _InvalidInput("seed expectation manifest does not match reviewed release")
    for slug, row in rows.items():
        if not isinstance(row, dict):
            raise _InvalidInput("invalid seed expectation for " + slug)
        seed_hash = row.get("seed_hash")
        notes_hash = row.get("notes_sha256")
        if (not isinstance(seed_hash, str)
                or not re.fullmatch(r"[0-9a-f]{16}", seed_hash)
                or not isinstance(notes_hash, str)
                or not re.fullmatch(r"[0-9a-f]{64}", notes_hash)):
            raise _InvalidInput("invalid seed expectation for " + slug)
    return rows


def is_finite_number(value):
    if not isinstance(value, (int, float)) or isinstance(value, bool):
        return False
    try:
        return math.isfinite(value)
    except OverflowError:
        return False


def has_release_seed_state(row, expected):
    try:
        extra = json.loads(row["extra_json"])
    except (TypeError, ValueError, RecursionError):
        return False, False
    if not isinstance(extra, dict):
        return False, False
    seed_hash_matches = extra.get("seed_hash") == expected["seed_hash"]
    notes = row["notes"]
    notes_hash_matches = (
        isinstance(notes, str)
        and hashlib.sha256(notes.encode()).hexdigest() == expected["notes_sha256"]
    )
    return seed_hash_matches, notes_hash_matches


def verify(public, internal, since, allowed_invocations, baseline_run_id,
           seed_expectations=None):
    """Check consistency only; caller-supplied DBs and invocations are not evidence."""
    since_ns = parse_utc_ns(since)
    if since_ns is None:
        raise _InvalidInput("invalid rollout timestamp")
    allowed = set()
    for invocation in allowed_invocations or ():
        if not isinstance(invocation, str) \
                or re.fullmatch(r"[0-9a-f]{32}", invocation) is None \
                or invocation == "0" * 32:
            raise _InvalidInput("scheduler invocation must be canonical nonzero 32-digit hex")
        allowed.add(invocation)
    if not allowed or type(baseline_run_id) is not int or baseline_run_id < 0:
        raise _InvalidInput("eligible scheduler parent binding is missing")
    failures = []
    if seed_expectations is None:
        seed_expectations = load_seed_expectations()

    def fresh(timestamp):
        instant_ns = parse_utc_ns(timestamp)
        return instant_ns is not None and instant_ns >= since_ns

    for slug, fields in CLEARS.items():
        row = public.execute("SELECT * FROM traders WHERE slug=?", (slug,)).fetchone()
        if row is None:
            failures.append(f"{slug}: missing trader")
        else:
            if any(row[field] != "" for field in fields):
                failures.append(f"{slug}: clear values not cleared")
            seed_hash_matches, notes_hash_matches = has_release_seed_state(row, seed_expectations[slug])
            if not seed_hash_matches:
                failures.append(f"{slug}: reviewed release seed hash mismatch")
            if not notes_hash_matches:
                failures.append(f"{slug}: reviewed release seed notes mismatch")
    portal = public.execute("SELECT * FROM traders WHERE slug=?", (PORTAL,)).fetchone()
    if portal is None:
        failures.append("Schrott24: missing trader")
    else:
        # Die Zeile wird nur dann neu geschrieben, wenn sich ihr Dossier
        # aendert. Der Seed ueberspringt unveraenderte Zeilen bewusst, damit
        # `updated_at` meaningful bleibt - eine Frische-Bedingung waere hier
        # also kein Nachweis des Releases, sondern nur ein Zufall des
        # Datums. Der Nachweis ist der Seed-Stand des Releases: `seed_hash`
        # und der Hash der gesetzten Notizen.
        seed_hash_matches, notes_hash_matches = has_release_seed_state(portal, seed_expectations[PORTAL])
        if not seed_hash_matches:
            failures.append("Schrott24: reviewed release seed hash mismatch")
        if not notes_hash_matches:
            failures.append("Schrott24: reviewed release seed notes mismatch")
        for field in ("dropoff_json", "pickup_json"):
            try:
                empty = json.loads(portal[field]) == {}
            except (TypeError, ValueError, RecursionError):
                empty = False
            if not empty:
                failures.append(f"Schrott24: {field} is not an explicit empty object")
    gotha = public.execute("SELECT * FROM traders WHERE slug=?", (GOTHA,)).fetchone()
    if gotha is None:
        failures.append("Gutzmann: missing trader")
    else:
        if (gotha["street"], gotha["postcode"], gotha["city"]) != ("An der Ostbahn 4", "99867", "Gotha"):
            failures.append("Gutzmann: branch address incorrect")
        seed_hash_matches, notes_hash_matches = has_release_seed_state(gotha, seed_expectations[GOTHA])
        if not seed_hash_matches:
            failures.append("Gutzmann: reviewed release seed hash mismatch")
        if not notes_hash_matches:
            failures.append("Gutzmann: reviewed release seed notes mismatch")

    run_columns = [row[1] for row in
                   internal.execute("PRAGMA table_info(ingestion_runs)").fetchall()]
    parent_provenance_ok = ("trigger_kind" in run_columns
                            and "scheduler_invocation" in run_columns)
    for slug, count in ((GOTHA, 19), (MSG, 124)):
        # SQLite orders mixed storage types and text differently from integers;
        # even an unselected malformed ID can make the newest step ambiguous.
        if internal.execute(
                "SELECT 1 FROM ingestion_steps WHERE scraper=? AND typeof(id) != 'integer' LIMIT 1",
                (slug,),
        ).fetchone() is not None:
            raise _InvalidInput("ingestion step id must be an integer")
        # Check only the newest ID, even if its timestamp is stale or
        # malformed. Do not select an earlier step by timestamp or status.
        step = internal.execute(
            "SELECT * FROM ingestion_steps WHERE scraper=? ORDER BY id DESC LIMIT 1",
            (slug,),
        ).fetchone()
        step_started_ns = parse_utc_ns(step["started_at"]) if step is not None else None
        step_finished_ns = parse_utc_ns(step["finished_at"]) if step is not None else None
        if step is not None and step_started_ns is None:
            failures.append(f"{slug}: latest post-rollout step has malformed start time")
        elif (step is None or step_started_ns < since_ns or step["status"] != "ok"
              or step["items_upserted"] != count
              or (step["message"] is not None and not isinstance(step["message"], str))
              or "CANARY" in (step["message"] or "")
              or step_finished_ns is None or step_finished_ns < step_started_ns):
            failures.append(f"{slug}: successful post-rollout step missing or changed contract")
        if step_started_ns is not None and step_started_ns >= since_ns:
            # Check this step's own parent against the supplied run inputs.
            # Matching them is a consistency check, not provenance.
            if not parent_provenance_ok:
                failures.append(f"{slug}: scheduler parent provenance unavailable (schema)")
            else:
                parent = internal.execute(
                    "SELECT * FROM ingestion_runs WHERE id=?", (step["run_id"],)
                ).fetchone()
                if parent is not None and type(parent["id"]) is not int:
                    raise _InvalidInput("scheduler parent id must be an integer")
                parent_started_ns = parse_utc_ns(parent["started_at"]) if parent is not None else None
                parent_finished_ns = parse_utc_ns(parent["finished_at"]) if parent is not None else None
                if parent is None or parent["id"] <= baseline_run_id \
                        or parent["trigger_kind"] != "scheduler" \
                        or parent["scheduler_invocation"] not in allowed \
                        or parent["status"] not in _TERMINAL \
                        or parent_started_ns is None or parent_finished_ns is None \
                        or parent_started_ns < since_ns \
                        or parent_finished_ns < parent_started_ns \
                        or step_started_ns is None or step_finished_ns is None \
                        or step_started_ns < parent_started_ns \
                        or step_finished_ns > parent_finished_ns:
                    failures.append(f"{slug}: latest step parent is not an eligible scheduler run")
            fetches = internal.execute(
                "SELECT * FROM raw_fetches WHERE run_id=? AND scraper=?",
                (step["run_id"], slug),
            ).fetchall()
            if not any(fetch["status_code"] == 200 and is_finite_number(fetch["byte_len"])
                       and fetch["byte_len"] > 0
                       and fetch["url"] == (MSG_URL if slug == MSG else GOTHA_URL) for fetch in fetches):
                failures.append(f"{slug}: successful source fetch missing")
    # The FK on price_id alone does not bind the trader/material/variant key.
    # Inspect both directions so an extra foreign pointer to an MSG price cannot
    # be hidden by filtering to the 124 correctly linked rows.
    rows = public.execute(
        "SELECT p.*,m.unit AS catalog_unit,c.trader_id AS current_trader,"
        "c.material_id AS current_material,c.variant AS current_variant "
        "FROM current_prices c LEFT JOIN prices p ON p.id=c.price_id "
        "LEFT JOIN materials m ON m.id=p.material_id "
        "JOIN traders t ON t.id IN (c.trader_id,p.trader_id) WHERE t.slug=?",
        (MSG,),
    ).fetchall()
    managed = 0
    seen_prices = set()
    for row in rows:
        if row["id"] in seen_prices:
            failures.append("MSG: duplicate Current price ID")
        seen_prices.add(row["id"])
        if ((row["current_trader"], row["current_material"], row["current_variant"]) !=
                (row["trader_id"], row["material_id"], row["variant"])):
            failures.append("MSG: Current/price identity mismatch")
            continue
        if row["source_url"] != MSG_URL:
            continue
        try:
            extra = json.loads(row["extra_json"])
            if not isinstance(extra, dict):
                raise ValueError("metadata must be object")
        except (TypeError, ValueError, RecursionError):
            failures.append("MSG: invalid source metadata")
            continue
        if extra.get("snapshot_owner") != "msg-visible-tiers-v1":
            # Normal producer leaves unproven same-source keys intact; this
            # rollout gate deliberately rejects unexpected leftovers for review.
            failures.append("MSG: unmanaged same-source Current remains")
            continue
        managed += 1
        title, quantity, unit = (extra.get(k) for k in ("source_title", "quantity_min_text", "quantity_unit"))
        numeric_quantity = extra.get("quantity_min")
        quantity_valid = isinstance(quantity, str) and re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.[0-9]*[1-9])?", quantity)
        numeric_valid = is_finite_number(numeric_quantity) and numeric_quantity >= 0
        if not isinstance(title, str) or not title.strip() or not quantity_valid or not numeric_valid or (quantity_valid and numeric_valid and float(quantity) != numeric_quantity) or unit not in ("kg", "t") or row["variant"] != f"{title} / ab {quantity} {unit}":
            failures.append("MSG: grade/quantity identity mismatch")
        if row["price_kind"] != "exact" or row["confidence"] != 1.0 or not is_finite_number(row["price"]) or row["price"] <= 0 or row["unit"] != row["catalog_unit"] or row["currency"] != "EUR":
            failures.append("MSG: quote semantics or normalization mismatch")
        if not row["published"] or row["source_type"] != "haendler_angabe" or extra.get("source_price_unit") != "EUR/kg" or not fresh(row["observed_at"]):
            failures.append("MSG: source/freshness mismatch")
        if row["published_at"] is not None and extra.get("published_at_basis") != "observed_price_change":
            failures.append("MSG: unsupported publication date")
    if managed != 124:
        failures.append(f"MSG: {managed} managed quotes instead of reviewed 124")
    return {"ok": False, "scheduler_verified": False, "mode": "diagnostic_only",
            "diagnostic_ok": not failures, "msg_managed_count": managed,
            "seed_expectations_commit": SEED_RELEASE_COMMIT,
            "failures": sorted(set(failures))}


class _InvalidArguments(Exception):
    pass


class _DiagnosticParser(argparse.ArgumentParser):
    def error(self, message):
        # Argument values and paths may be private; never include them in JSON.
        raise _InvalidArguments from None


def _input_failure():
    return {"ok": False, "scheduler_verified": False, "mode": "diagnostic_only",
            "diagnostic_ok": False, "failures": ["diagnostic input unavailable or invalid"]}


def main():
    parser = _DiagnosticParser(description=__doc__)
    parser.add_argument("--since", required=True)
    parser.add_argument("--baseline-run-id", required=True, type=int)
    parser.add_argument("--scheduler-invocation", required=True, action="append",
                        dest="scheduler_invocations")
    parser.add_argument("--data-dir", type=Path, required=True,
                        help="explicit input directory; the caller must bind its snapshots")
    parser.add_argument("--diagnostic-only", action="store_true",
                        help="run data diagnostics without claiming release provenance")
    try:
        args = parser.parse_args()
    except _InvalidArguments:
        print(json.dumps(_input_failure()))
        return 1
    if not args.diagnostic_only:
        argparse.ArgumentParser.error(
            parser, "release verification is disabled until trusted bundle and sealed context are implemented; "
                    "use --diagnostic-only for data diagnostics")
    try:
        with closing(connect(args.data_dir / "public.db")) as public, \
                closing(connect(args.data_dir / "internal.db")) as internal:
            # Every statement against a given database sees the same read snapshot.
            # These transactions are independent, not a cross-database snapshot;
            # only a trusted launcher can bind their actual source identities.
            public.execute("BEGIN")
            internal.execute("BEGIN")
            validate_input_schema(public, internal)
            result = verify(public, internal, args.since, args.scheduler_invocations,
                            args.baseline_run_id)
    except sqlite3.ProgrammingError:
        # A broken query or connection lifecycle is a programming error, not data.
        raise
    except (OSError, sqlite3.Error, _InvalidInput):
        # Input, SQLite, decoding and parse errors are anticipated; their
        # exception payloads can contain private paths or supplied data.
        result = _input_failure()
    print(json.dumps(result, ensure_ascii=False, indent=2))
    # Passing diagnostics are not a verified release.
    return 2 if result["diagnostic_ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
