"""Pure offline oracle for private VHM before/after JSON projections.

Scope: the exact five-Current legacy adoption in vhm_hartmetall.rs, not
fresh catalogs or subsequent refreshes. Both projections AND the expected
quotes/date/request are caller-supplied, unverified and possibly incomplete.
Numeric quotes may be exact (null minimum) or ranges; only sludge may be an
explicit request in place of a numeric quote.
Success means only that the supplied states are consistent. In particular
it proves no catalog trader/material/unit lookup, Impressum/contact, schema,
database state, atomic transaction (including intermediate writes), handler,
scheduler, binary, rollout or release. No file, DB, process, network or
environment access.

Projection contract (schema ``vhm-private-projection-v1``):

* ``identity`` pins the VHM trader/material slugs and positive numeric IDs.
* ``prices`` contains exactly the VHM Store scope: rows whose pair matches
  ``identity``, whose ``source_url`` is the VHM API URL, or whose JSON
  ``snapshot_owner`` resolves semantically to ``vhm-hartmetall-v1``.
* ``currents`` contains every pointer on the owned pair plus every pointer
  anywhere that references a price in scope.  The extractor must also gather
  all global dangling pointers into ``global_orphan_currents``.
* ``acceptance`` is the owned pair's ``trader_materials`` row (or null).
* ``ledger_rows`` must include the complete ``vhm_hartmetall_snapshots``
  projection. Only the addressed pair goes from zero to one validated control.
  Foreign rows must be unchanged in every field. Their projection requires
  the same six columns, positive i64 pair IDs, valid UTC observed_at and
  calendar published_at, integer sludge_request (0/1) and bounded UTF-8
  current_json text (no BOM). Foreign text is preserved, not parsed as the
  addressed pair's fingerprint. The result counts all supplied after-ledgers.
* ``article_owners_for_pair`` is the owned pair's
  ``article_acceptance_owners`` projection (must be empty).
* Lists are in canonical ascending order.  Canonical JSON uses sorted object
  keys, compact separators, UTF-8, finite numbers and no duplicate keys.

The projection domain is deliberately narrower than the Store's. Regular
row IDs are positive i64; dangling pointers use raw i64 IDs and opaque text.
Every supplied detached price row needs positive i64 price/trader/material
IDs, a positive finite float price, price_kind in {exact, upto, range, approx},
nonnegative i64 published, and null or finite floats for price_min, price_max
and confidence. observed_at/ingested_at must be valid UTC timestamps;
published_at is null or a valid calendar day, valid_from/valid_to null or a
valid UTC timestamp/calendar day. The Store can preserve other historical
values. Abort on out-of-domain history; never omit it to obtain a pass.
Metadata must be a finite, duplicate-free JSON object. A foreign string
marker on a pair- or URL-scoped detached row confers no ownership. Non-string
markers (except null) are rejected; marker-only scope requires a flat JSON
object with no escapes anywhere (see _in_price_scope). No general SQLite or
serde_json equivalence is assumed. We also reject semantic VHM markers on
pre-adoption pair/API rows, not just the Store's exact OWNED_EXTRA.

For the target ledger, all five parsed slots must match the new rows' IDs,
f64 bits and nulls before any formatting decision. Matching semantics are
not sufficient: the raw text must match the supported Store spelling. If a
matching amount cannot be formatted safely, ledger_amount_unsupported is a
refusal, not evidence that the Store ledger is corrupt. The result always
sets fingerprint_byte_parity_proved to false: this is not a general serde_json
serializer or proof that a later Rust Control check on a database will pass.

Under the versioned AUTOINCREMENT schema and Store grade-order inserts,
new price IDs must exceed the maximum before-scope price ID and strictly
increase in grade order; gaps are allowed. These necessary conditions do
not prove ID allocation or identity, inventory completeness, the actual
schema, sqlite_sequence, triggers or the contents of the full prices table.

Each interpreted JSON document (including embedded metadata and the target
fingerprint) permits at most 64 nested objects/arrays, counting a root
container as one. Quoted delimiters do not count. The same container bound
applies to direct Python inputs. It does not depend on raising the interpreter
recursion limit; arbitrarily low interpreter limits are not supported.

Extractor requirement, not verified here: read REAL columns as typed SQLite
fields, never via SQL JSON numbers. For example json_array(price) can round
62.00000000000001 to 62.0; this projection cannot recover lost binary64 bits.
"""

import datetime
import hashlib
import json
import math
import re


SCHEMA = "vhm-private-projection-v1"
TRADER_SLUG = "nw-remscheid-vhm-hartmetall-ankauf"
MATERIAL_SLUG = "hartmetall"
API_URL = "https://www.vhm-hartmetall.de/vhm-preise-aktuell.php"
OWNER = "vhm-hartmetall-v1"
LEGACY_EXTRA = '{"map_v":2,"published_at_basis":"page_stated"}'
OWNED_EXTRA = (
    '{"map_v":2,"published_at_basis":"page_stated",'
    '"snapshot_owner":"vhm-hartmetall-v1"}'
)
SLUDGE_CONDITIONS = "Hartmetallschlamm: Preis nach Analyse"
# matches_legacy / GRADES in crates/store/src/public/vhm_hartmetall.rs.
LEGACY_PAIR = (10408, 1376)
LEGACY_OBSERVED = "2026-12-08T11:53:27.393086204+00:00"
LEGACY_PUBLISHED = "2026-12-04"
FIRST_POINTER = "2026-12-04T23:04:55.719816551+00:00"
LATER_POINTER = "2026-12-05T05:10:36.774278939+00:00"
# In ledger order: variant -> (label, price ID, minimum, upper, pointer time).
LEGACY_GRADES = {
    "Wendeschneidplatten": ("Wendeschneidplatten", 187744, 54.0, 62.0, LATER_POINTER),
    "gemischt": ("Hartmetall gemischt", 187745, 52.5, 60.5, LATER_POINTER),
    "VHM-Fräser & Bohrer": ("VHM-Fräser & VHM-Bohrer", 187746, 54.0, 62.0, LATER_POINTER),
    "Widia": ("Widia", 186370, 50.0, 58.0, FIRST_POINTER),
    "Schlamm": ("Hartmetallschlamm", 186371, 32.0, 40.0, FIRST_POINTER),
}
VARIANTS = tuple(LEGACY_GRADES)
NUMERIC_VARIANTS = VARIANTS[:4]
SLUDGE_VARIANT = VARIANTS[-1]

MAX_JSON_BYTES = 4 * 1024 * 1024
MAX_EMBEDDED_JSON_BYTES = 1024 * 1024
MAX_JSON_DEPTH = 64

PROJECTION_KEYS = {
    "schema", "phase", "identity", "prices", "currents", "acceptance",
    "ledger_rows", "article_owners_for_pair", "global_orphan_currents",
}
IDENTITY_KEYS = {"trader_id", "material_id", "trader_slug", "material_slug"}
PRICE_KEYS = set(
    "id trader_id material_id variant price currency unit price_kind price_min "
    "price_max confidence source_type published source_url observed_at "
    "published_at valid_from valid_to notes extra_json ingested_at".split()
)
CURRENT_KEYS = {"trader_id", "material_id", "variant", "price_id", "updated_at"}
ACCEPTANCE_KEYS = {
    "trader_id", "material_id", "accepts", "conditions",
    "valid_from", "valid_to", "observed_at", "updated_at",
}
LEDGER_KEYS = {
    "trader_id", "material_id", "observed_at", "published_at",
    "sludge_request", "current_json",
}
ARTICLE_OWNER_KEYS = {
    "trader_id", "material_id", "source_url", "owner", "conditions",
    "observed_at",
}
EXPECTED_KEYS = {"observed_at", "published_at", "sludge_request", "quotes"}
QUOTE_KEYS = {"price", "price_min"}

UTC_RE = re.compile(
    r"([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})"
    r"(?:\.([0-9]{1,9}))?(Z|\+00:00)\Z"
)
DAY_RE = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}\Z")
EPOCH = datetime.datetime(1970, 1, 1, tzinfo=datetime.timezone.utc)


class OracleError(ValueError):
    """Fixed, non-data-bearing failure code."""


def _fail(code):
    raise OracleError(code) from None


def _require(condition, code):
    if not condition:
        _fail(code)


def _is_int(value):
    return type(value) is int


def _i64(value):
    return _is_int(value) and -(1 << 63) <= value < (1 << 63)


def _positive_int(value):
    return _i64(value) and value > 0


def _finite_float(value):
    return type(value) is float and math.isfinite(value)


def _quote_amount(value):
    # Don't call isfinite on arbitrary Python ints: it converts to double.
    if _is_int(value):
        try:
            amount = float(value)
        except OverflowError:
            _fail("expected_quotes_schema")
        _require(amount == value, "expected_quotes_schema")
    else:
        amount = value
    _require(_finite_float(amount) and amount > 0, "expected_quotes_schema")
    return amount


def _exact_keys(value, keys, code):
    _require(type(value) is dict and set(value) == keys, code)


def _utc_ns(raw):
    _require(type(raw) is str, "invalid_timestamp")
    match = UTC_RE.fullmatch(raw)
    _require(match is not None, "invalid_timestamp")
    year, month, day, hour, minute, second = (
        int(match.group(i)) for i in range(1, 7)
    )
    fraction = match.group(7) or ""
    padded = (fraction + "000000000")[:9]
    microsecond = int(padded[:6])
    extra_ns = int(padded[6:])
    try:
        instant = datetime.datetime(
            year, month, day, hour, minute, second, microsecond,
            tzinfo=datetime.timezone.utc,
        )
    except ValueError:
        _fail("invalid_timestamp")
    delta = instant - EPOCH
    return (
        (delta.days * 86400 + delta.seconds) * 1_000_000_000
        + delta.microseconds * 1000 + extra_ns
    )


def _canonical_utc(value_ns):
    _require(_is_int(value_ns), "invalid_timestamp")
    seconds, rem = divmod(value_ns, 1_000_000_000)
    instant = EPOCH + datetime.timedelta(seconds=seconds)
    return (
        f"{instant.year:04d}-{instant.month:02d}-{instant.day:02d}"
        f"T{instant.hour:02d}:{instant.minute:02d}:{instant.second:02d}"
        f".{rem:09d}+00:00"
    )


def _valid_day(raw):
    _require(type(raw) is str and DAY_RE.fullmatch(raw) is not None,
             "invalid_calendar_day")
    try:
        parsed = datetime.date.fromisoformat(raw)
    except ValueError:
        _fail("invalid_calendar_day")
    _require(parsed.isoformat() == raw, "invalid_calendar_day")
    return raw


def _optional_time(raw):
    if raw is None:
        return
    _require(type(raw) is str, "invalid_timestamp")
    if DAY_RE.fullmatch(raw):
        _valid_day(raw)
    else:
        _utc_ns(raw)


def _check_object_depth(root):
    # Iterators (one per open container) also bound descent into cyclic inputs.
    stack = [iter((root,))]
    while stack:
        try:
            value = next(stack[-1])
        except StopIteration:
            stack.pop()
            continue
        if type(value) in (dict, list):
            _require(len(stack) <= MAX_JSON_DEPTH, "json_depth_limit")
            stack.append(iter(value.values() if type(value) is dict else value))


def _check_text_depth(text, code):
    # Scan before json.loads descends. Leave JSON syntax validation to it.
    depth = 0
    quoted = escaped = False
    for char in text:
        if quoted:
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                quoted = False
        elif char == '"':
            quoted = True
        elif char in "[{":
            depth += 1
            _require(depth <= MAX_JSON_DEPTH, "json_depth_limit")
        elif char in "]}":
            depth -= 1
            _require(depth >= 0, code)


def _check_json_value(value):
    if type(value) is str:
        try:
            value.encode("utf-8")
        except UnicodeEncodeError:
            _fail("invalid_json_string")
        return
    if value is None or type(value) in (bool, int):
        return
    if type(value) is float:
        _require(math.isfinite(value), "nonfinite_json_number")
        return
    if type(value) is list:
        for item in value:
            _check_json_value(item)
        return
    if type(value) is dict:
        for key, item in value.items():
            _require(type(key) is str, "invalid_json_key")
            _check_json_value(key)
            _check_json_value(item)
        return
    _fail("invalid_json_value")


def canonical_json_bytes(value):
    """Serialize a strict JSON value deterministically as compact UTF-8."""
    try:
        _check_object_depth(value)
        _check_json_value(value)
        return json.dumps(
            value, sort_keys=True, separators=(",", ":"),
            ensure_ascii=False, allow_nan=False,
        ).encode("utf-8")
    except OracleError:
        raise
    except (TypeError, ValueError, RecursionError):
        _fail("invalid_json_value")


def _unique_pairs(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            _fail("duplicate_json_key")
        result[key] = value
    return result


def _reject_constant(_):
    _fail("nonfinite_json_number")


def _raw_bytes(raw, max_bytes, code):
    if type(raw) is bytes:
        data = raw
    elif type(raw) is str:
        _require(len(raw) <= max_bytes, code)
        try:
            data = raw.encode("utf-8")
        except UnicodeEncodeError:
            _fail(code)
    else:
        _fail(code)
    _require(len(data) <= max_bytes, code)
    _require(not data.startswith(b"\xef\xbb\xbf"), code)
    return data


def _load_json_bytes(data, code):
    try:
        text = data.decode("utf-8")
        _check_text_depth(text, code)
        value = json.loads(text, object_pairs_hook=_unique_pairs,
                           parse_constant=_reject_constant)
        _check_json_value(value)  # parse_constant alone misses e.g. 1e1000.
        return value
    except OracleError:
        raise
    except (UnicodeDecodeError, ValueError, RecursionError):
        _fail(code)


def decode_canonical_projection(raw):
    """Decode one projection and require its bytes to be canonical JSON."""
    data = _raw_bytes(raw, MAX_JSON_BYTES, "invalid_projection_json")
    document = _load_json_bytes(data, "invalid_projection_json")
    _require(
        data == canonical_json_bytes(document),
        "projection_not_canonical",
    )
    _require(type(document) is dict, "projection_schema")
    return document


def _parse_embedded_json(raw, prefix):
    data = _raw_bytes(raw, MAX_EMBEDDED_JSON_BYTES, f"{prefix}_invalid")
    try:
        return _load_json_bytes(data, f"{prefix}_invalid")
    except OracleError as error:
        if str(error) == "duplicate_json_key":
            _fail(f"{prefix}_duplicate_key")
        if str(error) == "nonfinite_json_number":
            _fail(f"{prefix}_nonfinite_number")
        raise


def _parse_extra(row):
    obj = _parse_embedded_json(row["extra_json"], "extra_json")
    _require(type(obj) is dict, "extra_json_not_object")
    return obj


def _on_pair(row):
    return (row["trader_id"], row["material_id"]) == LEGACY_PAIR


def _in_price_scope(row, phase):
    extra = _parse_extra(row)
    marker = extra.get("snapshot_owner")
    _require(marker is None or type(marker) is str, "invalid_snapshot_owner")
    if _on_pair(row) or row["source_url"] == API_URL:
        if phase == "before" and _on_pair(row) and row["source_url"] == API_URL:
            _require(marker != OWNER, "before_owned_price_present")
        return True
    # Only this branch depends on interpreting JSON to establish scope. Do
    # not infer SQLite json_patch/json_extract semantics for escaped keys,
    # duplicate keys or nested structures. Common plain marker objects suffice.
    return (marker == OWNER and "\\" not in row["extra_json"]
            and all(type(v) not in (dict, list) for v in extra.values()))


def _validate_identity(identity):
    _exact_keys(identity, IDENTITY_KEYS, "identity_schema")
    _require(_positive_int(identity["trader_id"]), "identity_schema")
    _require(_positive_int(identity["material_id"]), "identity_schema")
    _require(_on_pair(identity), "unexpected_identity")
    _require(identity["trader_slug"] == TRADER_SLUG, "unexpected_identity")
    _require(identity["material_slug"] == MATERIAL_SLUG, "unexpected_identity")


def _validate_price_row(row):
    _exact_keys(row, PRICE_KEYS, "price_schema")
    _require(_positive_int(row["id"]), "price_schema")
    _require(_positive_int(row["trader_id"]), "price_schema")
    _require(_positive_int(row["material_id"]), "price_schema")
    _require(type(row["variant"]) is str, "price_schema")
    _require(_finite_float(row["price"]) and row["price"] > 0.0, "price_schema")
    for field in ("currency", "unit", "source_type", "source_url", "notes",
                  "extra_json", "observed_at", "ingested_at"):
        _require(type(row[field]) is str, "price_schema")
    _require(row["price_kind"] in ("exact", "upto", "range", "approx"),
             "price_schema")
    for field in ("price_min", "price_max", "confidence"):
        if row[field] is not None:
            _require(_finite_float(row[field]), "price_schema")
    _require(_i64(row["published"]) and row["published"] >= 0,
             "price_schema")
    for field in ("observed_at", "ingested_at"):
        _utc_ns(row[field])
    if row["published_at"] is not None:
        _valid_day(row["published_at"])
    _optional_time(row["valid_from"])
    _optional_time(row["valid_to"])


def _validate_current_row(row):
    _exact_keys(row, CURRENT_KEYS, "current_schema")
    _require(_positive_int(row["trader_id"]), "current_schema")
    _require(_positive_int(row["material_id"]), "current_schema")
    _require(type(row["variant"]) is str, "current_schema")
    _require(_positive_int(row["price_id"]), "current_schema")
    _utc_ns(row["updated_at"])


def _validate_acceptance(row):
    if row is None:
        return
    _exact_keys(row, ACCEPTANCE_KEYS, "acceptance_schema")
    _require(_positive_int(row["trader_id"]), "acceptance_schema")
    _require(_positive_int(row["material_id"]), "acceptance_schema")
    _require(_is_int(row["accepts"]), "acceptance_schema")
    _require(type(row["conditions"]) is str, "acceptance_schema")
    _optional_time(row["valid_from"])
    _optional_time(row["valid_to"])
    _utc_ns(row["observed_at"])
    _utc_ns(row["updated_at"])


def _validate_ledger_row(row):
    _exact_keys(row, LEDGER_KEYS, "ledger_schema")
    _require(_positive_int(row["trader_id"]), "ledger_schema")
    _require(_positive_int(row["material_id"]), "ledger_schema")
    _utc_ns(row["observed_at"])
    _valid_day(row["published_at"])
    _require(type(row["sludge_request"]) is int
             and row["sludge_request"] in (0, 1), "ledger_schema")
    _require(type(row["current_json"]) is str, "ledger_schema")
    _raw_bytes(row["current_json"], MAX_EMBEDDED_JSON_BYTES, "ledger_schema")


def _validate_article_owner(row):
    _exact_keys(row, ARTICLE_OWNER_KEYS, "article_owner_schema")
    _require(_positive_int(row["trader_id"]), "article_owner_schema")
    _require(_positive_int(row["material_id"]), "article_owner_schema")
    for field in ("source_url", "owner", "conditions"):
        _require(type(row[field]) is str, "article_owner_schema")
    _utc_ns(row["observed_at"])


def _require_sorted_unique(rows, key, code):
    keys = [key(row) for row in rows]
    _require(keys == sorted(keys), code)
    _require(len(set(keys)) == len(keys), code)


def _validate_projection(doc, expected_phase):
    _exact_keys(doc, PROJECTION_KEYS, "projection_schema")
    _require(doc["schema"] == SCHEMA, "projection_schema")
    _require(type(doc["phase"]) is str, "projection_schema")
    _validate_identity(doc["identity"])
    for field in ("prices", "currents", "ledger_rows",
                  "article_owners_for_pair", "global_orphan_currents"):
        _require(type(doc[field]) is list, "projection_schema")
    _validate_acceptance(doc["acceptance"])

    prices = doc["prices"]
    for row in prices:
        _validate_price_row(row)
    _require_sorted_unique(prices, lambda row: row["id"],
                           "projection_not_canonical")
    for row in prices:
        _require(_in_price_scope(row, expected_phase), "unexpected_price_outside_scope")

    currents = doc["currents"]
    for row in currents:
        _validate_current_row(row)
    _require_sorted_unique(
        currents,
        lambda row: (row["trader_id"], row["material_id"], row["variant"],
                     row["price_id"], row["updated_at"]),
        "projection_not_canonical",
    )
    _require_sorted_unique(
        currents,
        lambda row: (row["trader_id"], row["material_id"], row["variant"]),
        "duplicate_current_key",
    )

    ledgers = doc["ledger_rows"]
    for row in ledgers:
        _validate_ledger_row(row)
    _require_sorted_unique(
        ledgers, lambda row: (row["trader_id"], row["material_id"]),
        "projection_not_canonical",
    )

    owners = doc["article_owners_for_pair"]
    for row in owners:
        _validate_article_owner(row)
    _require_sorted_unique(
        owners, lambda row: (row["trader_id"], row["material_id"]),
        "projection_not_canonical",
    )

    orphans = doc["global_orphan_currents"]
    for row in orphans:
        # prices::OrphanCurrentRow is (i64, i64, String, i64, String),
        # not a newly published Current. In particular updated_at may be ''.
        _exact_keys(row, CURRENT_KEYS, "orphan_schema")
        _require(all(_i64(row[key]) for key in ("trader_id", "material_id", "price_id"))
                 and type(row["variant"]) is str and type(row["updated_at"]) is str,
                 "orphan_schema")
        _require(not _on_pair(row), "orphan_on_owned_pair")
    _require_sorted_unique(
        orphans,
        lambda row: (row["trader_id"], row["material_id"], row["variant"]),
        "duplicate_orphan_key",
    )
    _require(doc["phase"] == expected_phase, "wrong_projection_phase")


def _resolve_currents(doc, prices):
    identity = doc["identity"]
    trader, material = identity["trader_id"], identity["material_id"]
    for pointer in doc["currents"]:
        price = prices.get(pointer["price_id"])
        _require(price is not None, "current_price_missing")
        if (pointer["trader_id"], pointer["material_id"]) != (trader, material):
            _fail("foreign_current_backref")
        _require(
            (pointer["trader_id"], pointer["material_id"], pointer["variant"])
            == (price["trader_id"], price["material_id"], price["variant"]),
            "current_key_mismatch",
        )
    return [row for row in doc["currents"]
            if (row["trader_id"], row["material_id"]) == (trader, material)]


def _reverse_counts(doc, scope_prices):
    counts = {price_id: 0 for price_id in scope_prices}
    for pointer in doc["currents"]:
        price_id = pointer["price_id"]
        _require(price_id in counts, "current_price_missing")
        counts[price_id] += 1
        _require(counts[price_id] == 1, "shared_current_backref")
    return counts


def _validate_before(doc):
    _validate_projection(doc, "before")
    _require(not any(_on_pair(row) for row in doc["ledger_rows"]), "before_ledger_present")
    _require(doc["article_owners_for_pair"] == [], "unexpected_article_owner")
    identity = doc["identity"]
    trader, material = LEGACY_PAIR
    prices = {row["id"]: row for row in doc["prices"]}
    orphan_ids = {row["price_id"] for row in doc["global_orphan_currents"]}
    _require(orphan_ids.isdisjoint(prices), "orphan_target_present")

    acceptance = doc["acceptance"]
    _require(type(acceptance) is dict, "acceptance_schema")
    _require(
        (acceptance["trader_id"], acceptance["material_id"])
        == (trader, material), "unexpected_acceptance_owner",
    )
    _require(acceptance["accepts"] == 1, "before_acceptance_mismatch")
    _require(acceptance["conditions"] == "", "before_acceptance_mismatch")
    _require(acceptance["valid_from"] is None
             and acceptance["valid_to"] is None,
             "before_acceptance_mismatch")
    _require(acceptance["observed_at"] == acceptance["updated_at"] == LEGACY_OBSERVED,
             "before_acceptance_mismatch")

    pair_currents = _resolve_currents(doc, prices)
    _reverse_counts(doc, prices)
    by_variant = {row["variant"]: row for row in pair_currents}
    _require(len(by_variant) == len(pair_currents), "duplicate_current_key")
    extras = set(by_variant) - set(VARIANTS)
    _require(not extras, "unexpected_current_on_pair")
    missing = set(VARIANTS) - set(by_variant)
    _require(not missing, "missing_current")

    for variant, (label, price_id, lo, hi, pointer_at) in LEGACY_GRADES.items():
        pointer = by_variant[variant]
        price = prices[pointer["price_id"]]
        _require(
            (price["trader_id"], price["material_id"], price["variant"])
            == (trader, material, variant), "current_key_mismatch",
        )
        _require(price["id"] == price_id, "before_legacy_price_id")
        _require(pointer["updated_at"] == pointer_at, "before_pointer_timestamp")
        _require(price["extra_json"] == LEGACY_EXTRA, "before_legacy_metadata")
        _require(price["source_url"] == API_URL, "before_legacy_metadata")
        _require(price["source_type"] == "haendler_angabe",
                 "before_legacy_metadata")
        _require(_is_int(price["published"]) and price["published"] == 1,
                 "before_legacy_metadata")
        _require(price["currency"] == "EUR" and price["unit"] == "EUR/kg",
                 "before_legacy_metadata")
        _require(price["notes"] == label, "before_legacy_metadata")
        _require(price["valid_from"] is None and price["valid_to"] is None,
                 "before_legacy_metadata")
        _require(price["observed_at"] == price["ingested_at"] == LEGACY_OBSERVED
                 and price["published_at"] == LEGACY_PUBLISHED,
                 "before_legacy_metadata")
        _require(price["price_kind"] == "range" and price["confidence"] == 0.5
                 and price["price_min"] == lo and price["price_max"] == price["price"] == hi,
                 "before_legacy_metadata")
    return {
        "identity": identity,
        "orphans": doc["global_orphan_currents"],
        "orphan_ids": orphan_ids,
        "foreign_ledgers": doc["ledger_rows"],  # no addressed pair in before
        "prices": prices,
    }


def _validate_expected(expected):
    _exact_keys(expected, EXPECTED_KEYS, "expected_schema")
    observed_ns = _utc_ns(expected["observed_at"])
    observed = _canonical_utc(observed_ns)
    published = _valid_day(expected["published_at"])
    _require(published <= observed[:10], "expected_schema")
    _require(type(expected["sludge_request"]) is bool, "expected_schema")
    request = expected["sludge_request"]
    _require(type(expected["quotes"]) is dict, "expected_schema")
    required = set(NUMERIC_VARIANTS) | ({SLUDGE_VARIANT} if not request else set())
    _require(set(expected["quotes"]) == required, "expected_quotes_schema")
    quotes = []
    for variant in VARIANTS:
        if variant not in required:
            continue
        raw = expected["quotes"][variant]
        _exact_keys(raw, QUOTE_KEYS, "expected_quotes_schema")
        price = _quote_amount(raw["price"])
        minimum = raw["price_min"]
        if minimum is not None:
            minimum = _quote_amount(minimum)
            _require(minimum < price, "expected_quotes_schema")
        quotes.append((variant, LEGACY_GRADES[variant][0], price, minimum))
    return {
        "observed_ns": observed_ns,
        "observed_at": observed,
        "published_at": published,
        "sludge_request": request,
        "quotes": quotes,
    }


def _expected_quote_shape(price, minimum):
    if minimum is None:
        return {
            "price_kind": "exact", "price_min": None, "price_max": None,
            "confidence": 1.0,
        }
    return {
        "price_kind": "range", "price_min": minimum, "price_max": price,
        "confidence": 0.5,
    }


def _validate_new_price(row, identity, quote, observed, published):
    variant, label, price, minimum = quote
    shape = _expected_quote_shape(price, minimum)
    _require(row["extra_json"] == OWNED_EXTRA, "invalid_snapshot_owner")
    _require(
        row["trader_id"] == identity["trader_id"]
        and row["material_id"] == identity["material_id"]
        and row["variant"] == variant, "new_price_identity_mismatch",
    )
    _require(row["price"].hex() == price.hex(), "new_price_value_mismatch")
    _require(row["source_url"] == API_URL, "new_price_metadata_mismatch")
    _require(row["source_type"] == "haendler_angabe",
             "new_price_metadata_mismatch")
    _require(_is_int(row["published"]) and row["published"] == 1,
             "new_price_metadata_mismatch")
    _require(row["currency"] == "EUR" and row["unit"] == "EUR/kg",
             "new_price_metadata_mismatch")
    _require(row["notes"] == label, "new_price_metadata_mismatch")
    _require(row["valid_from"] is None and row["valid_to"] is None,
             "new_price_metadata_mismatch")
    _require(row["observed_at"] == observed
             and row["ingested_at"] == observed,
             "new_price_metadata_mismatch")
    _require(row["published_at"] == published,
             "new_price_metadata_mismatch")
    for field, value in shape.items():
        actual = row[field]
        if value is None:
            _require(actual is None, "new_price_metadata_mismatch")
        elif field == "price_kind":
            _require(actual == value, "new_price_metadata_mismatch")
        else:
            _require(type(actual) is float
                     and actual.hex() == float(value).hex(),
                     "new_price_metadata_mismatch")


def _ledger_amount(value):
    """Format only an unambiguous shortest positive f64, or a pinned vector.

    Cargo.lock: serde_json 1.0.151 emits f64 with zmij 1.0.23. Its write::<f64>
    prints shortest digits, fixed for scientific exponents -5..15 (inclusive),
    '.0' for fixed integers, otherwise 'e' and a signed, unpadded exponent.
    CPython repr supplies shortest round-trip digits, NOT the Store layout.
    If either adjacent decimal of the same precision rounds to this float,
    shortest digits alone do not decide. Don't guess the Rust tie-break.
    """
    # Explicit exceptions verified against zmij-1.0.23/tests/test.rs,
    # dtoa_test::boundary_cases. No inference about nearby values.
    if value == 5.960464477539062e-7:
        return "5.960464477539062e-7"
    if value == 2.9802322387695312e-8:
        return "2.9802322387695312e-8"

    mantissa, _, exponent = repr(value).partition("e")
    whole, _, fraction = mantissa.partition(".")
    significant = (whole + fraction).lstrip("0")
    digits = significant.rstrip("0")
    scale = int(exponent or "0") - len(fraction) + len(significant) - len(digits)
    coeff = int(digits)
    # Only a power of ten needs the finer grid immediately below its decade.
    lower = f"9e{scale - 1}" if coeff == 1 else f"{coeff - 1}e{scale}"
    upper = f"{coeff + 1}e{scale}"
    _require(float(lower) != value != float(upper), "ledger_amount_unsupported")
    exp = scale + len(digits) - 1
    if not -5 <= exp <= 15:
        tail = "." + digits[1:] if len(digits) > 1 else ""
        return f"{digits[0]}{tail}e{exp:+d}"
    if scale >= 0:
        return digits + "0" * scale + ".0"
    if exp < 0:
        return "0." + "0" * (-exp - 1) + digits
    return digits[:exp + 1] + "." + digits[exp + 1:]


def _validate_ledger_fingerprint(raw, expected):
    # Check ALL five slots before attempting to format even the first float.
    # An unsupported spelling must not mask corrupt JSON or a different quote.
    mismatch = "ledger_fingerprint_mismatch"
    try:
        parsed = _parse_embedded_json(raw, "ledger_current_json")
    except OracleError:
        _fail(mismatch)
    _require(type(parsed) is list and len(parsed) == len(expected), mismatch)
    for actual, wanted in zip(parsed, expected):
        if wanted is None:
            _require(actual is None, mismatch)
            continue
        _require(type(actual) is list and len(actual) == 3, mismatch)
        _require(_i64(actual[0]) and actual[0] == wanted[0], mismatch)
        # Store amounts are f64 tokens, not bools or integer IDs. The expected
        # rows already establish positivity and strict range bounds.
        for number, amount in zip(actual[1:], wanted[1:]):
            if amount is None:
                _require(number is None, mismatch)
            else:
                _require(_finite_float(number) and number.hex() == amount.hex(), mismatch)

    # Matching bits alone do not prove the Store's exact ledger spelling.
    slots = []
    for quote in expected:
        if quote is None:
            slots.append("null")
        else:
            price_id, price, minimum = quote
            lo = "null" if minimum is None else _ledger_amount(minimum)
            slots.append(f"[{price_id},{_ledger_amount(price)},{lo}]")
    _require(raw == "[" + ",".join(slots) + "]", "ledger_fingerprint_mismatch")


def _validate_after(doc, expected, before):
    _validate_projection(doc, "after")
    _require(doc["identity"] == before["identity"], "identity_changed")
    _require(doc["article_owners_for_pair"] == [], "unexpected_article_owner")
    identity = doc["identity"]
    trader, material = identity["trader_id"], identity["material_id"]

    ledgers = doc["ledger_rows"]
    pair_ledgers = [row for row in ledgers if _on_pair(row)]
    _require(len(pair_ledgers) == 1, "ledger_cardinality")
    ledger = pair_ledgers[0]
    # Already sorted, unique and type-checked; compare literal fields, not
    # normalized timestamps or decoded foreign fingerprints.
    _require([row for row in ledgers if not _on_pair(row)] == before["foreign_ledgers"],
             "foreign_ledger_changed")
    _require(ledger["observed_at"] == expected["observed_at"],
             "ledger_observed_at_mismatch")
    _require(ledger["published_at"] == expected["published_at"],
             "ledger_published_at_mismatch")
    _require(ledger["sludge_request"] == int(expected["sludge_request"]),
             "ledger_sludge_request_mismatch")
    observed = expected["observed_at"]
    published = expected["published_at"]
    _require(expected["observed_ns"] > _utc_ns(LEGACY_OBSERVED), "snapshot_not_after_before")
    _require(published >= LEGACY_PUBLISHED, "published_at_regression")
    for row in before["prices"].values():
        if _on_pair(row) and row["source_url"] == API_URL:
            _require(_utc_ns(row["observed_at"]) < expected["observed_ns"] and
                     _utc_ns(row["ingested_at"]) < expected["observed_ns"],
                     "api_history_not_older")
            _require(row["published_at"] is None or row["published_at"] <= published,
                     "api_history_published_later")

    acceptance = doc["acceptance"]
    _require(type(acceptance) is dict, "acceptance_mismatch")
    conditions = SLUDGE_CONDITIONS if expected["sludge_request"] else ""
    expected_acceptance = {
        "trader_id": trader, "material_id": material, "accepts": 1,
        "conditions": conditions, "valid_from": None, "valid_to": None,
        "observed_at": observed, "updated_at": observed,
    }
    _require(acceptance == expected_acceptance, "acceptance_mismatch")

    after_prices = {row["id"]: row for row in doc["prices"]}
    before_prices = before["prices"]
    for price_id, old_row in before_prices.items():
        _require(
            price_id in after_prices
            and canonical_json_bytes(after_prices[price_id])
            == canonical_json_bytes(old_row),
            "old_price_changed",
        )
    new_ids = set(after_prices) - set(before_prices)
    _require(len(new_ids) == len(expected["quotes"]), "new_price_count_mismatch")
    _require(before["orphan_ids"].isdisjoint(new_ids), "new_price_orphan_collision")
    _require(doc["global_orphan_currents"] == before["orphans"], "orphan_rows_changed")
    new_rows = [after_prices[price_id] for price_id in sorted(new_ids)]
    expected_variants = {quote[0] for quote in expected["quotes"]}
    for row in new_rows:
        if row["variant"] not in expected_variants:
            _fail("unexpected_new_price")
    _require(len({row["variant"] for row in new_rows}) == len(new_rows),
             "duplicate_new_price_variant")
    new_by_variant = {row["variant"]: row for row in new_rows}
    # This is a lower bound from the projection, not sqlite_sequence. Quotes
    # were normalized in Store insertion order, independent of input key order.
    previous_id = max(before_prices)
    for quote in expected["quotes"]:
        _require(quote[0] in new_by_variant, "missing_new_price")
        row = new_by_variant[quote[0]]
        _require(row["id"] > previous_id, "new_price_id_order")
        previous_id = row["id"]
        _validate_new_price(row, identity, quote, observed, published)

    pair_currents = _resolve_currents(doc, after_prices)
    counts = _reverse_counts(doc, after_prices)
    by_variant = {row["variant"]: row for row in pair_currents}
    _require(len(by_variant) == len(pair_currents), "duplicate_current_key")
    if SLUDGE_VARIANT in by_variant and expected["sludge_request"]:
        _fail("sludge_price_present")
    extras = set(by_variant) - expected_variants
    _require(not extras, "unexpected_current_on_pair")
    missing = expected_variants - set(by_variant)
    _require(not missing, "missing_current")
    for variant, *_ in expected["quotes"]:
        pointer = by_variant[variant]
        new_row = new_by_variant[variant]
        _require(pointer["price_id"] == new_row["id"],
                 "current_not_new_owned_price")
        _require(pointer["updated_at"] == observed,
                 "current_timestamp_mismatch")
    allowed_current_ids = new_ids
    for price_id, count in counts.items():
        if price_id in allowed_current_ids:
            _require(count == 1, "current_cardinality")
        else:
            _require(count == 0, "old_price_current_backref")

    fingerprint = []
    for variant in VARIANTS:
        if variant == SLUDGE_VARIANT and expected["sludge_request"]:
            fingerprint.append(None)
            continue
        row = new_by_variant[variant]
        fingerprint.append([row["id"], row["price"], row["price_min"]])
    _validate_ledger_fingerprint(ledger["current_json"], fingerprint)
    return {
        "after_prices": len(after_prices),
        "new_owned_prices": len(new_rows),
        "after_currents": len(expected_variants),
        "sludge_request": expected["sludge_request"],
        "ledger_rows": len(ledgers),
    }


def verify_transition(before, after, expected):
    """Validate two decoded canonical projections and their transition.

    Returns a fixed summary.  A failure raises :class:`OracleError` with a
    fixed code; no input is mutated.
    """
    for value in (before, after, expected):
        _check_object_depth(value)
    normalized = _validate_expected(expected)
    before_state = _validate_before(before)
    after_state = _validate_after(after, normalized, before_state)
    return {
        "schema": SCHEMA,
        "diagnostic_ok": True,
        "scope": "private_vhm_projection_consistency_only",
        "before_projection_sha256": hashlib.sha256(
            canonical_json_bytes(before)).hexdigest(),
        "after_projection_sha256": hashlib.sha256(
            canonical_json_bytes(after)).hexdigest(),
        "before_prices": len(before_state["prices"]),
        "after_prices": after_state["after_prices"],
        "preserved_old_prices": len(before_state["prices"]),
        "new_owned_prices": after_state["new_owned_prices"],
        "before_currents": len(before["currents"]),
        "after_currents": after_state["after_currents"],
        "sludge_request": after_state["sludge_request"],
        "ledger_rows": after_state["ledger_rows"],
        "fingerprint_byte_parity_proved": False,
        "authenticated_capture": False,
        "handler_proved": False,
        "scheduler_proved": False,
        "binary_proved": False,
        "rollout_proved": False,
        "release_approved": False,
    }


def verify_canonical_json(before_raw, after_raw, expected):
    """Decode canonical JSON bytes first, then verify the transition."""
    return verify_transition(
        decode_canonical_projection(before_raw),
        decode_canonical_projection(after_raw),
        expected,
    )
