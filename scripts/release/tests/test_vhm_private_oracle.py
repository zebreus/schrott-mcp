"""Synthetic tests for the pure private-VHM before/after oracle.

All rows are constructed in memory. The preimage literals independently pin
Rust's versioned matches_legacy contract, not data read from a database.
No network, production path, helper process or release artifact is used.
"""

import copy
import hashlib
import importlib.util
import json
import sys
import unittest
from pathlib import Path


RELEASE_DIR = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "vhm_private_oracle_under_test", RELEASE_DIR / "vhm_private_oracle.py")
oracle = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = oracle
SPEC.loader.exec_module(oracle)

TRADER_ID = 10408
MATERIAL_ID = 1376
BEFORE_OBSERVED = "2026-12-08T11:53:27.393086204+00:00"
BEFORE_PUBLISHED = "2026-12-04"
FIRST = "2026-12-04T23:04:55.719816551+00:00"
LATER = "2026-12-05T05:10:36.774278939+00:00"
AFTER_OBSERVED = "2026-12-10T03:04:05.987654320+00:00"
AFTER_PUBLISHED = "2026-12-07"
API_URL = "https://www.vhm-hartmetall.de/vhm-preise-aktuell.php"
LABELS = {
    "Wendeschneidplatten": "Wendeschneidplatten",
    "gemischt": "Hartmetall gemischt",
    "VHM-Fräser & Bohrer": "VHM-Fräser & VHM-Bohrer",
    "Widia": "Widia",
    "Schlamm": "Hartmetallschlamm",
}
# Literal, independent control slots, not dumped from projection rows.
FOUR = '[[900101,22.0,20.0],[900102,17.25,15.5],[900103,24.5,21.0],[900104,26.0,23.0],null]'
FIVE = '[[900101,22.0,20.0],[900102,17.25,15.5],[900103,24.5,21.0],[900104,26.0,23.0],[900105,12.0,9.5]]'
BEFORE_IDS = {
    "Wendeschneidplatten": 187744,
    "gemischt": 187745,
    "VHM-Fräser & Bohrer": 187746,
    "Widia": 186370,
    "Schlamm": 186371,
}
NEW_IDS = {
    "Wendeschneidplatten": 900101,
    "gemischt": 900102,
    "VHM-Fräser & Bohrer": 900103,
    "Widia": 900104,
    "Schlamm": 900105,
}
BEFORE_QUOTES = {
    "Wendeschneidplatten": (62.0, 54.0),
    "gemischt": (60.5, 52.5),
    "VHM-Fräser & Bohrer": (62.0, 54.0),
    "Widia": (58.0, 50.0),
    "Schlamm": (40.0, 32.0),
}
AFTER_QUOTES = {
    "Wendeschneidplatten": (22.0, 20.0),
    "gemischt": (17.25, 15.5),
    "VHM-Fräser & Bohrer": (24.5, 21.0),
    "Widia": (26.0, 23.0),
    "Schlamm": (12.0, 9.5),
}
LEGACY_EXTRA = '{"map_v":2,"published_at_basis":"page_stated"}'
OWNED_EXTRA = (
    '{"map_v":2,"published_at_basis":"page_stated",'
    '"snapshot_owner":"vhm-hartmetall-v1"}'
)
CONDITIONS = "Hartmetallschlamm: Preis nach Analyse"


def sort_currents(rows):
    return sorted(rows, key=lambda row: (
        row["trader_id"], row["material_id"], row["variant"],
        row["price_id"], row["updated_at"]))


def price_row(price_id, variant, price, minimum, observed, published,
              extra=LEGACY_EXTRA, source_url=None, notes=None):
    is_range = minimum is not None
    return {
        "id": price_id,
        "trader_id": TRADER_ID,
        "material_id": MATERIAL_ID,
        "variant": variant,
        "price": price,
        "currency": "EUR",
        "unit": "EUR/kg",
        "price_kind": "range" if is_range else "exact",
        "price_min": minimum,
        "price_max": price if is_range else None,
        "confidence": 0.5 if is_range else 1.0,
        "source_type": "haendler_angabe",
        "published": 1,
        "source_url": source_url or API_URL,
        "observed_at": observed,
        "published_at": published,
        "valid_from": None,
        "valid_to": None,
        "notes": notes if notes is not None else LABELS.get(variant, variant),
        "extra_json": extra,
        "ingested_at": observed,
    }


def make_fixture(sludge_request=True):
    legacy_pointers = []
    legacy_prices = []
    for variant, price_id in BEFORE_IDS.items():
        price, minimum = BEFORE_QUOTES[variant]
        legacy_prices.append(price_row(
            price_id, variant, price, minimum, BEFORE_OBSERVED, BEFORE_PUBLISHED))
        legacy_pointers.append({
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
            "variant": variant, "price_id": price_id,
            "updated_at": FIRST if variant in ("Widia", "Schlamm") else LATER,
        })
    # Synthetic detached history that must survive the transition unchanged.
    detached = [
        price_row(
            900006, "Wendeschneidplatten", 17.0, 15.0,
            "2024-12-20T00:00:00.000000000+00:00", "2024-12-19"),
        price_row(
            900007, "Alt", 5.0, None,
            "2024-11-01T00:00:00.000000000+00:00", None,
            extra='{"map_v":2}', source_url="https://synthetic.invalid/old"),
        price_row(
            900008, "Schlamm", 9.0, 7.5,
            "2024-12-21T00:00:00.000000000+00:00", "2024-12-20"),
    ]
    detached[1]["source_type"] = "unbekannt"
    detached[1]["published"] = 0
    detached[1]["currency"] = "EUR"
    detached[1]["unit"] = "EUR/kg"
    detached[1]["notes"] = "synthetic detached history"
    detached[1]["price_kind"] = "approx"
    detached[1]["confidence"] = None
    before = {
        "schema": "vhm-private-projection-v1",
        "phase": "before",
        "identity": {
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
            "trader_slug": "nw-remscheid-vhm-hartmetall-ankauf",
            "material_slug": "hartmetall",
        },
        "prices": sorted(legacy_prices + detached, key=lambda row: row["id"]),
        "currents": sort_currents(legacy_pointers),
        "acceptance": {
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
            "accepts": 1, "conditions": "", "valid_from": None, "valid_to": None,
            "observed_at": BEFORE_OBSERVED, "updated_at": BEFORE_OBSERVED,
        },
        "ledger_rows": [],
        "article_owners_for_pair": [],
        "global_orphan_currents": [],
    }

    quote_variants = [v for v in LABELS if not sludge_request or v != "Schlamm"]
    after_prices = copy.deepcopy(before["prices"])
    after_currents = []
    for variant in quote_variants:
        price, minimum = AFTER_QUOTES[variant]
        row = price_row(
            NEW_IDS[variant], variant, price, minimum,
            AFTER_OBSERVED, AFTER_PUBLISHED, extra=OWNED_EXTRA)
        after_prices.append(row)
        after_currents.append({
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
            "variant": variant, "price_id": NEW_IDS[variant],
            "updated_at": AFTER_OBSERVED,
        })
    after = {
        "schema": "vhm-private-projection-v1",
        "phase": "after",
        "identity": copy.deepcopy(before["identity"]),
        "prices": sorted(after_prices, key=lambda row: row["id"]),
        "currents": sort_currents(after_currents),
        "acceptance": {
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
            "accepts": 1,
            "conditions": CONDITIONS if sludge_request else "",
            "valid_from": None, "valid_to": None,
            "observed_at": AFTER_OBSERVED, "updated_at": AFTER_OBSERVED,
        },
        "ledger_rows": [{
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
            "observed_at": AFTER_OBSERVED,
            "published_at": AFTER_PUBLISHED,
            "sludge_request": int(sludge_request),
            "current_json": FOUR if sludge_request else FIVE,
        }],
        "article_owners_for_pair": [],
        "global_orphan_currents": [],
    }
    expected = {
        "observed_at": AFTER_OBSERVED,
        "published_at": AFTER_PUBLISHED,
        "sludge_request": sludge_request,
        "quotes": {
            variant: {
                "price": AFTER_QUOTES[variant][0],
                "price_min": AFTER_QUOTES[variant][1],
            }
            for variant in quote_variants
        },
    }
    return before, after, expected


class OraclePositiveTests(unittest.TestCase):
    def test_positive_legacy_five_to_four_request_transition(self):
        before, after, expected = make_fixture()
        before_copy, after_copy, expected_copy = (
            copy.deepcopy(before), copy.deepcopy(after), copy.deepcopy(expected))
        result = oracle.verify_transition(before, after, expected)
        self.assertIs(result["diagnostic_ok"], True)
        self.assertEqual(result["scope"],
                         "private_vhm_projection_consistency_only")
        self.assertEqual(result["before_prices"], 8)
        self.assertEqual(result["after_prices"], 12)
        self.assertEqual(result["preserved_old_prices"], 8)
        self.assertEqual(result["new_owned_prices"], 4)
        self.assertEqual(result["before_currents"], 5)
        self.assertEqual(result["after_currents"], 4)
        self.assertIs(result["sludge_request"], True)
        self.assertEqual(result["ledger_rows"], 1)
        for field in ("authenticated_capture", "handler_proved",
                      "scheduler_proved", "binary_proved", "rollout_proved",
                      "release_approved"):
            self.assertIs(result[field], False)
        self.assertEqual(before, before_copy)
        self.assertEqual(after, after_copy)
        self.assertEqual(expected, expected_copy)

    def test_positive_five_numeric_quotes_include_sludge(self):
        before, after, expected = make_fixture(sludge_request=False)
        result = oracle.verify_transition(before, after, expected)
        self.assertIs(result["sludge_request"], False)
        self.assertEqual(result["new_owned_prices"], 5)
        self.assertEqual(result["after_currents"], 5)
        self.assertTrue(after["ledger_rows"][0]["current_json"].endswith("]"))
        self.assertIsNotNone(
            oracle.decode_canonical_projection(
                oracle.canonical_json_bytes(after))["ledger_rows"][0])

    def test_ledger_decimal_cent_domain(self):
        # For this synthetic interval a cent is much wider than one binary64
        # ulp. The shortest decimal has exactly these integer-derived digits.
        for cents in range(1, 20001):
            units, fraction = divmod(cents, 100)
            digits = f"{fraction:02d}".rstrip("0") or "0"
            literal = f"{units}.{digits}"
            self.assertEqual(oracle._ledger_amount(float(literal)), literal)

    def test_canonical_json_roundtrip_and_binding_hashes(self):
        before, after, expected = make_fixture()
        def golden_bytes(doc):
            return json.dumps(doc, ensure_ascii=False, allow_nan=False, sort_keys=True,
                              separators=(",", ":")).encode("utf-8")

        before_raw = golden_bytes(before)
        after_raw = golden_bytes(after)
        result = oracle.verify_canonical_json(before_raw, after_raw, expected)
        self.assertIs(result["diagnostic_ok"], True)
        self.assertEqual(oracle.decode_canonical_projection(before_raw), before)
        self.assertEqual(oracle.decode_canonical_projection(after_raw), after)
        self.assertEqual(result["before_projection_sha256"], hashlib.sha256(before_raw).hexdigest())
        self.assertEqual(result["after_projection_sha256"], hashlib.sha256(after_raw).hexdigest())
        self.assertIs(result["fingerprint_byte_parity_proved"], False)


class OracleCanonicalTests(unittest.TestCase):
    def test_noncanonical_json_and_bad_encodings_are_rejected(self):
        before, _, _ = make_fixture()
        canonical = oracle.canonical_json_bytes(before)
        self.assertEqual(oracle.decode_canonical_projection(canonical), before)
        pretty = json.dumps(before, indent=2, ensure_ascii=False).encode("utf-8")
        for raw, code in (
            (pretty, "projection_not_canonical"),
            (canonical + b" ", "projection_not_canonical"),
            (canonical.replace(b'"phase":"before"',
                               b'"phase" : "before"'),
             "projection_not_canonical"),
            (b'{"a":1,"a":2}', "duplicate_json_key"),
            (b'{"a":NaN}', "nonfinite_json_number"),
            (b"\xef\xbb\xbf{}", "invalid_projection_json"),
            (b"\xff\xfe", "invalid_projection_json"),
            (b"[]", "projection_schema"),
        ):
            with self.subTest(code=code, raw=raw[:30]):
                with self.assertRaises(oracle.OracleError) as caught:
                    oracle.decode_canonical_projection(raw)
                self.assertEqual(str(caught.exception), code)


class OracleAdversarialTests(unittest.TestCase):
    def assert_code(self, code, mutate, sludge_request=True):
        before, after, expected = make_fixture(sludge_request=sludge_request)
        mutate(before, after, expected)
        self.assert_rejected(code, before, after, expected)

    def assert_rejected(self, code, before, after, expected):
        with self.assertRaises(oracle.OracleError) as caught:
            oracle.verify_transition(before, after, expected)
        self.assertEqual(str(caught.exception), code)

    def find_price(self, doc, price_id):
        return next(row for row in doc["prices"] if row["id"] == price_id)

    def test_each_legacy_grade_is_pinned_even_if_history_is_preserved(self):
        for variant, price_id in BEFORE_IDS.items():
            hi, lo = BEFORE_QUOTES[variant]
            for field, value in (
                ("price_min", lo - 0.01), ("price_max", hi + 0.01),
                ("price", hi + 0.01), ("notes", "different"),
                ("observed_at", BEFORE_OBSERVED.replace("+00:00", "Z")),
                ("ingested_at", BEFORE_OBSERVED.replace("+00:00", "Z")),
                ("published_at", "2026-12-03"), ("published", 2),
                ("price_kind", "approx"), ("confidence", 1.0),
                ("currency", "USD"), ("unit", "EUR/t"),
                ("source_type", "unbekannt"), ("source_url", "other"),
                ("valid_from", BEFORE_PUBLISHED), ("valid_to", BEFORE_PUBLISHED),
                ("extra_json", LEGACY_EXTRA + " "),
            ):
                with self.subTest(variant=variant, field=field):
                    before, after, exp = make_fixture()
                    for doc in (before, after):
                        row = self.find_price(doc, price_id)
                        row[field] = value
                        if field == "price":  # still internally consistent
                            row["price_max"] = value
                    self.assert_rejected("before_legacy_metadata", before, after, exp)
            with self.subTest(variant=variant, field="price_id"):
                before, after, exp = make_fixture()
                for doc in (before, after):
                    self.find_price(doc, price_id)["id"] = 43
                    doc["prices"].sort(key=lambda row: row["id"])
                pointer = next(p for p in before["currents"] if p["variant"] == variant)
                pointer["price_id"] = 43  # no dangling or mismatched key
                self.assert_rejected("before_legacy_price_id", before, after, exp)
            with self.subTest(variant=variant, field="updated_at"):
                before, after, exp = make_fixture()
                pointer = next(p for p in before["currents"] if p["variant"] == variant)
                pointer["updated_at"] = FIRST if pointer["updated_at"] == LATER else LATER
                self.assert_rejected("before_pointer_timestamp", before, after, exp)

    def test_legacy_identity_and_every_acceptance_field(self):
        for field in ("trader_id", "material_id"):
            with self.subTest(field=field):
                before, after, exp = make_fixture()
                for doc in (before, after):
                    for row in [doc["identity"], doc["acceptance"], *doc["prices"],
                                *doc["currents"], *doc["ledger_rows"]]:
                        row[field] += 1
                self.assert_rejected("unexpected_identity", before, after, exp)
        for field, value, code in (
            ("trader_id", 42, "unexpected_acceptance_owner"),
            ("material_id", 42, "unexpected_acceptance_owner"),
            ("accepts", True, "acceptance_schema"),
            ("accepts", 2, "before_acceptance_mismatch"),
            ("conditions", CONDITIONS, "before_acceptance_mismatch"),
            ("valid_from", BEFORE_PUBLISHED, "before_acceptance_mismatch"),
            ("valid_to", BEFORE_PUBLISHED, "before_acceptance_mismatch"),
            ("observed_at", LATER, "before_acceptance_mismatch"),
            ("updated_at", LATER, "before_acceptance_mismatch"),
        ):
            with self.subTest(field=field):
                before, after, exp = make_fixture()
                before["acceptance"][field] = value
                self.assert_rejected(code, before, after, exp)

    def test_coherently_redated_legacy_image_is_not_first_adoption(self):
        for field in ("observed_at", "published_at"):
            with self.subTest(field=field):
                before, after, exp = make_fixture()
                for doc in (before, after):
                    for row in doc["prices"]:
                        if row["id"] in BEFORE_IDS.values():
                            if field == "observed_at":
                                row["observed_at"] = row["ingested_at"] = LATER
                            else:
                                row["published_at"] = "2026-12-03"
                if field == "observed_at":
                    before["acceptance"].update(observed_at=LATER, updated_at=LATER)
                    code = "before_acceptance_mismatch"
                else:
                    code = "before_legacy_metadata"
                self.assert_rejected(code, before, after, exp)

    def test_detached_pair_api_history_boundaries(self):
        for field in ("observed_at", "ingested_at"):
            for fraction, code in ((".987654319Z", None),
                                   (".98765432Z", "api_history_not_older"),
                                   (".987654320+00:00", "api_history_not_older"),
                                   (".987654321Z", "api_history_not_older"),
                                   (".9876543200Z", "invalid_timestamp")):
                with self.subTest(field=field, fraction=fraction):
                    before, after, exp = make_fixture()
                    exp["observed_at"] = "2026-12-10T03:04:05.98765432Z"
                    for doc in (before, after):
                        self.find_price(doc, 900006)[field] = "2026-12-10T03:04:05" + fraction
                    if code:
                        self.assert_rejected(code, before, after, exp)
                    else:
                        self.assertTrue(oracle.verify_transition(before, after, exp)["diagnostic_ok"])
        for day, code in ((None, None), (AFTER_PUBLISHED, None),
                          ("2026-12-08", "api_history_published_later"),
                          ("2026-11-31", "invalid_calendar_day")):
            with self.subTest(day=day):
                before, after, exp = make_fixture()
                for doc in (before, after):
                    self.find_price(doc, 900008)["published_at"] = day
                if code:
                    self.assert_rejected(code, before, after, exp)
                else:
                    self.assertTrue(oracle.verify_transition(before, after, exp)["diagnostic_ok"])

    def test_old_price_content_and_history_changes_fail(self):
        def change_legacy(before, after, expected):
            self.find_price(after, BEFORE_IDS["Widia"])["price"] = 21.5

        def change_detached(before, after, expected):
            self.find_price(after, 900006)["notes"] = "changed history"

        def delete_detached(before, after, expected):
            after["prices"].remove(self.find_price(after, 900008))

        self.assert_code("old_price_changed", change_legacy)
        self.assert_code("old_price_changed", change_detached)
        self.assert_code("old_price_changed", delete_detached)

    def test_foreign_extra_and_missing_currents_fail(self):
        def foreign_backref(before, after, expected):
            after["currents"].append({
                "trader_id": 777, "material_id": 888, "variant": "Widia",
                "price_id": NEW_IDS["Widia"], "updated_at": AFTER_OBSERVED,
            })
            after["currents"] = sort_currents(after["currents"])

        def extra_pair_key(before, after, expected):
            after["currents"].append({
                "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
                "variant": "Alt", "price_id": 900007,
                "updated_at": AFTER_OBSERVED,
            })
            after["currents"] = sort_currents(after["currents"])

        def missing_current(before, after, expected):
            after["currents"] = [
                row for row in after["currents"]
                if row["variant"] != "Widia"
            ]

        def dangling_current(before, after, expected):
            for row in after["currents"]:
                if row["variant"] == "Widia":
                    row["price_id"] = 9999999

        def key_mismatch(before, after, expected):
            for row in after["currents"]:
                if row["variant"] == "Widia":
                    row["variant"] = "Alt"
            after["currents"] = sort_currents(after["currents"])

        def duplicate_pointer_key(before, after, expected):
            row = copy.deepcopy(after["currents"][0])
            row["price_id"] = NEW_IDS["Widia"]
            after["currents"].append(row)
            after["currents"] = sort_currents(after["currents"])

        for code, mutate in (
            ("foreign_current_backref", foreign_backref),
            ("unexpected_current_on_pair", extra_pair_key),
            ("missing_current", missing_current),
            ("current_price_missing", dangling_current),
            ("current_key_mismatch", key_mismatch),
            ("duplicate_current_key", duplicate_pointer_key),
        ):
            with self.subTest(code=code):
                self.assert_code(code, mutate)

    def test_before_extra_or_missing_current_fails(self):
        def before_foreign(before, after, expected):
            before["currents"].append({
                "trader_id": 777, "material_id": 888, "variant": "Widia",
                "price_id": BEFORE_IDS["Widia"], "updated_at": BEFORE_OBSERVED,
            })
            before["currents"] = sort_currents(before["currents"])

        def before_missing(before, after, expected):
            before["currents"] = [
                row for row in before["currents"]
                if row["variant"] != "Schlamm"
            ]

        self.assert_code("foreign_current_backref", before_foreign)
        self.assert_code("missing_current", before_missing)

    def test_invalid_owners_fail(self):
        def article_owner(before, after, expected):
            after["article_owners_for_pair"].append({
                "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
                "source_url": "https://other.invalid/", "owner": "foreign",
                "conditions": "", "observed_at": AFTER_OBSERVED,
            })

        def wrong_snapshot_owner(before, after, expected):
            self.find_price(after, NEW_IDS["Widia"])["extra_json"] = \
                '{"map_v":2,"published_at_basis":"page_stated",' \
                '"snapshot_owner":"foreign"}'

        def duplicate_owner_key(before, after, expected):
            self.find_price(before, 900006)["extra_json"] = (
                '{"snapshot_owner":"vhm-hartmetall-v1",'
                '"snapshot_owner":"other"}')

        def before_owned_marker(before, after, expected):
            self.find_price(before, 900006)["extra_json"] = OWNED_EXTRA
            # Keep the before/after old row identical so the owner is the
            # first failing invariant, not old_price_changed.
            self.find_price(after, 900006)["extra_json"] = OWNED_EXTRA

        self.assert_code("unexpected_article_owner", article_owner)
        self.assert_code("invalid_snapshot_owner", wrong_snapshot_owner)
        self.assert_code("extra_json_duplicate_key", duplicate_owner_key)
        self.assert_code("before_owned_price_present", before_owned_marker)

    def test_detached_history_by_pair_url_or_plain_marker_only(self):
        for trader, url, extra in (
            (TRADER_ID, "other", '{"snapshot_owner":"independent"}'),
            (8, API_URL, '{}'),
            (8, "other", '{ "snapshot_owner" : "vhm-hartmetall-v1" }'),
        ):
            with self.subTest(trader=trader, url=url, extra=extra):
                before, after, exp = make_fixture()
                for doc in (before, after):
                    # No pair/API chronology applies to these detached rows.
                    self.find_price(doc, 900007).update(
                        trader_id=trader, source_url=url, extra_json=extra,
                        observed_at=AFTER_OBSERVED, published_at="2027-01-01")
                self.assertTrue(oracle.verify_transition(before, after, exp)["diagnostic_ok"])
                self.find_price(after, 900007)["published"] = 1
                self.assert_rejected("old_price_changed", before, after, exp)
                self.find_price(after, 900007)["published"] = 0
                for doc in (before, after):
                    pointer = dict(trader_id=8, material_id=20, variant="Alt",
                                   price_id=900007, updated_at=AFTER_OBSERVED)
                    doc["currents"] = sort_currents([*doc["currents"], pointer])
                    self.assert_rejected("foreign_current_backref", before, after, exp)
                    doc["currents"].remove(pointer)

    def test_out_of_domain_detached_history_aborts_even_if_unchanged(self):
        for field, invalid, code in (
            ("price", 0.0, "price_schema"), ("price", 5, "price_schema"),
            ("id", -1, "price_schema"), ("price_kind", "other", "price_schema"),
            ("published", -1, "price_schema"), ("published", 2**63, "price_schema"),
            ("price_min", float("inf"), "price_schema"), ("price_max", 2, "price_schema"),
            ("confidence", False, "price_schema"), ("observed_at", "bad", "invalid_timestamp"),
            ("ingested_at", "bad", "invalid_timestamp"), ("valid_to", "bad", "invalid_timestamp"),
            ("valid_from", "2026-02-29", "invalid_calendar_day"),
            ("published_at", "2026-02-29", "invalid_calendar_day"),
            ("extra_json", "[]", "extra_json_not_object"),
        ):
            with self.subTest(field=field):
                before, after, exp = make_fixture()
                for doc in (before, after):
                    self.find_price(doc, 900007)[field] = invalid
                self.assert_rejected(code, before, after, exp)

    def test_conservative_owner_scope(self):
        for extra, code in (
            ('{"snapshot_owner":"independent"}', "unexpected_price_outside_scope"),
            ('{"snapshot_owner":true}', "invalid_snapshot_owner"),
            (r'{"snapshot_\u006fwner":"vhm-hartmetall-v1"}', "unexpected_price_outside_scope"),
            ('{"snapshot_owner":"other","snapshot_owner":"vhm-hartmetall-v1"}',
             "extra_json_duplicate_key"),
            ('{"snapshot_owner":"vhm-hartmetall-v1","n":1e309}', "extra_json_nonfinite_number"),
        ):
            with self.subTest(extra=extra):
                before, after, exp = make_fixture()
                for doc in (before, after):
                    self.find_price(doc, 900007).update(trader_id=8, source_url="other", extra_json=extra)
                self.assert_rejected(code, before, after, exp)

    def test_raw_orphans_must_remain_unchanged(self):
        before, after, exp = make_fixture()
        original = [dict(trader_id=-(2**63), material_id=0, variant="", price_id=-1, updated_at=""),
                    dict(trader_id=8, material_id=20, variant="other", price_id=0, updated_at="opaque")]
        for doc in (before, after):
            doc["global_orphan_currents"] = copy.deepcopy(original)
        self.assertTrue(oracle.verify_transition(before, after, exp)["diagnostic_ok"])
        for field, value in (("price_id", 42), ("updated_at", " "), ("variant", "changed"),
                             ("trader_id", -3), ("material_id", 3)):
            with self.subTest(field=field):
                after["global_orphan_currents"] = copy.deepcopy(original)
                after["global_orphan_currents"][0][field] = value
                self.assert_rejected("orphan_rows_changed", before, after, exp)
        for rows in (original[:1], original + [dict(original[-1], trader_id=9)]):
            after["global_orphan_currents"] = rows
            self.assert_rejected("orphan_rows_changed", before, after, exp)

    def test_orphan_id_checks_are_independent_of_orphan_preservation(self):
        for orphan_id, code in ((BEFORE_IDS["Widia"], "orphan_target_present"),
                                (NEW_IDS["Widia"], "new_price_orphan_collision")):
            for keep in (False, True):
                with self.subTest(orphan_id=orphan_id, keep=keep):
                    before, after, exp = make_fixture()
                    orphan = dict(trader_id=8, material_id=20, variant="other",
                                  price_id=orphan_id, updated_at="")
                    before["global_orphan_currents"] = [orphan]
                    if keep:
                        after["global_orphan_currents"] = [orphan.copy()]
                    self.assert_rejected(code, before, after, exp)

    def test_autoincrement_bounds_in_store_grade_order(self):
        # Keep all references and ledger slots consistent, even in a swap.
        for request, remap, code in (
            (True, {900101: 900005}, "new_price_id_order"),  # below detached scope max
            (True, {900101: 900008}, "projection_not_canonical"),  # old ID still present
            (True, {900101: 900102, 900102: 900101}, "new_price_id_order"),
            (False, {900104: 2**63 - 1}, "new_price_id_order"),  # Schlamm still to insert
            (True, {900101: 900010, 900103: 900120, 900104: 2**63 - 1}, None),
            (False, {900101: 900010, 900104: 900120, 900105: 2**63 - 1}, None),
        ):
            with self.subTest(request=request, remap=remap):
                before, after, exp = make_fixture(sludge_request=request)
                # Caller map insertion order is not the Store's grade order.
                exp["quotes"] = dict(reversed(list(exp["quotes"].items())))
                for row in after["prices"]:
                    row["id"] = remap.get(row["id"], row["id"])
                after["prices"].sort(key=lambda row: row["id"])
                for row in after["currents"]:
                    row["price_id"] = remap.get(row["price_id"], row["price_id"])
                ledger = after["ledger_rows"][0]
                slots = json.loads(ledger["current_json"])
                for slot in slots:
                    if slot is not None:
                        slot[0] = remap.get(slot[0], slot[0])
                ledger["current_json"] = json.dumps(slots, separators=(",", ":"))
                if code:
                    self.assert_rejected(code, before, after, exp)
                else:
                    self.assertTrue(oracle.verify_transition(before, after, exp)["diagnostic_ok"])

    def test_retained_foreign_detached_price_at_i64_max_precludes_inserts(self):
        before, after, exp = make_fixture()
        for doc in (before, after):
            # In scope by URL alone, not by pair or Current.
            self.find_price(doc, 900008).update(id=2**63 - 1, trader_id=8)
            doc["prices"].sort(key=lambda row: row["id"])
        self.assert_rejected("new_price_id_order", before, after, exp)

    def test_all_projected_id_positions_are_signed_i64(self):
        before, after, exp = make_fixture()
        orphan = dict(trader_id=0, material_id=-1, variant="", price_id=-2, updated_at="")
        article = dict(trader_id=1, material_id=2, source_url="", owner="", conditions="", observed_at=FIRST)
        for table, row, fields, code in (
            ("identity", after["identity"], ("trader_id", "material_id"), "identity_schema"),
            ("prices", after["prices"][0], ("id", "trader_id", "material_id"), "price_schema"),
            ("currents", after["currents"][0], ("price_id", "trader_id", "material_id"), "current_schema"),
            ("acceptance", after["acceptance"], ("trader_id", "material_id"), "acceptance_schema"),
            ("ledger_rows", after["ledger_rows"][0], ("trader_id", "material_id"), "ledger_schema"),
            ("article_owners_for_pair", article, ("trader_id", "material_id"), "article_owner_schema"),
            ("global_orphan_currents", orphan, ("price_id", "trader_id", "material_id"), "orphan_schema"),
        ):
            if table in ("article_owners_for_pair", "global_orphan_currents"):
                after[table] = [row]
            for field in fields:
                old = row[field]
                for bad in (2**63, -(2**63)-1, True, 2.0):
                    with self.subTest(table=table, field=field, bad=bad):
                        row[field] = bad
                        self.assert_rejected(code, before, after, exp)
                row[field] = old
            if table in ("article_owners_for_pair", "global_orphan_currents"):
                after[table] = []

    def test_sludge_price_is_rejected(self):
        def old_sludge_backref(before, after, expected):
            after["currents"].append({
                "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
                "variant": "Schlamm", "price_id": BEFORE_IDS["Schlamm"],
                "updated_at": AFTER_OBSERVED,
            })
            after["currents"] = sort_currents(after["currents"])

        def new_sludge_price(before, after, expected):
            row = price_row(
                NEW_IDS["Schlamm"], "Schlamm",
                AFTER_QUOTES["Schlamm"][0], AFTER_QUOTES["Schlamm"][1],
                AFTER_OBSERVED, AFTER_PUBLISHED, extra=OWNED_EXTRA)
            after["prices"].append(row)
            after["prices"] = sorted(after["prices"],
                                     key=lambda item: item["id"])
            after["currents"].append({
                "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
                "variant": "Schlamm", "price_id": NEW_IDS["Schlamm"],
                "updated_at": AFTER_OBSERVED,
            })
            after["currents"] = sort_currents(after["currents"])

        def request_with_sludge_quote(before, after, expected):
            expected["quotes"]["Schlamm"] = {"price": 12.0, "price_min": 9.5}

        self.assert_code("sludge_price_present", old_sludge_backref)
        self.assert_code("new_price_count_mismatch", new_sludge_price)
        self.assert_code("expected_quotes_schema", request_with_sludge_quote)

    def test_foreign_ledgers_are_preserved_field_for_field(self):
        before, after, exp = make_fixture()
        owned = after["ledger_rows"][0]
        # One key shares only the material, the other only the trader. Neither
        # should substitute for the addressed control or be interpreted as it.
        first = dict(owned, trader_id=7, current_json=FIVE, sludge_request=0)
        last = dict(owned, material_id=MATERIAL_ID + 1, current_json="opaque text")
        before["ledger_rows"] = [first, last]
        after["ledger_rows"] = [first.copy(), owned, last.copy()]
        self.assertEqual(oracle.verify_transition(before, after, exp)["ledger_rows"], 3)
        for field, value in (("trader_id", 8), ("material_id", 9),
                             ("observed_at", AFTER_OBSERVED.replace("+00:00", "Z")),
                             ("published_at", BEFORE_PUBLISHED), ("sludge_request", 1),
                             ("current_json", FIVE + " ")):
            with self.subTest(field=field):
                after["ledger_rows"][0] = dict(first, **{field: value})
                self.assert_rejected("foreign_ledger_changed", before, after, exp)
        after["ledger_rows"] = [owned, last.copy()]
        self.assert_rejected("foreign_ledger_changed", before, after, exp)
        after["ledger_rows"] = [first.copy(), last.copy()]
        self.assert_rejected("ledger_cardinality", before, after, exp)
        after["ledger_rows"] = [first.copy(), owned, owned.copy(), last.copy()]
        self.assert_rejected("projection_not_canonical", before, after, exp)

    def test_foreign_ledger_schema_is_checked_in_both_phases(self):
        for phase in ("before", "after"):
            for field, invalid, code in (
                ("material_id", 0, "ledger_schema"), ("trader_id", 2**63, "ledger_schema"),
                ("observed_at", "bad", "invalid_timestamp"),
                ("published_at", "2026-02-29", "invalid_calendar_day"),
                ("sludge_request", True, "ledger_schema"),
                ("current_json", None, "ledger_schema"),
                ("current_json", "\ufeff[]", "ledger_schema"),
            ):
                with self.subTest(phase=phase, field=field):
                    before, after, exp = make_fixture()
                    foreign = dict(after["ledger_rows"][0], trader_id=7)
                    before["ledger_rows"].insert(0, foreign.copy())
                    after["ledger_rows"].insert(0, foreign.copy())
                    doc = before if phase == "before" else after
                    doc["ledger_rows"][0][field] = invalid
                    self.assert_rejected(code, before, after, exp)

    def test_wrong_ledger_fails(self):
        def missing_ledger(before, after, expected):
            after["ledger_rows"] = []

        def extra_ledger(before, after, expected):
            row = copy.deepcopy(after["ledger_rows"][0])
            row["trader_id"] = 777
            after["ledger_rows"].append(row)
            after["ledger_rows"].sort(
                key=lambda item: (item["trader_id"], item["material_id"]))

        def wrong_fingerprint(before, after, expected):
            fingerprint = json.loads(
                after["ledger_rows"][0]["current_json"])
            fingerprint[0][0] = BEFORE_IDS["Wendeschneidplatten"]
            after["ledger_rows"][0]["current_json"] = json.dumps(
                fingerprint, separators=(",", ":"))

        def wrong_sludge_flag(before, after, expected):
            after["ledger_rows"][0]["sludge_request"] = 0

        def wrong_observed(before, after, expected):
            after["ledger_rows"][0]["observed_at"] = BEFORE_OBSERVED

        def wrong_published(before, after, expected):
            after["ledger_rows"][0]["published_at"] = BEFORE_PUBLISHED

        def before_ledger_present(before, after, expected):
            before["ledger_rows"] = copy.deepcopy(after["ledger_rows"])

        for code, mutate in (
            ("ledger_cardinality", missing_ledger),
            ("foreign_ledger_changed", extra_ledger),
            ("ledger_fingerprint_mismatch", wrong_fingerprint),
            ("ledger_sludge_request_mismatch", wrong_sludge_flag),
            ("ledger_observed_at_mismatch", wrong_observed),
            ("ledger_published_at_mismatch", wrong_published),
            ("before_ledger_present", before_ledger_present),
        ):
            with self.subTest(code=code):
                self.assert_code(code, mutate)

    def test_expected_values_acceptance_and_chronology_are_pinned(self):
        def wrong_value_consistent(before, after, expected):
            row = self.find_price(after, NEW_IDS["Widia"])
            row["price"] = 27.0
            row["price_max"] = 27.0
            fingerprint = json.loads(
                after["ledger_rows"][0]["current_json"])
            fingerprint[3] = [row["id"], row["price"], row["price_min"]]
            after["ledger_rows"][0]["current_json"] = json.dumps(
                fingerprint, separators=(",", ":"))

        def wrong_conditions(before, after, expected):
            after["acceptance"]["conditions"] = ""

        def old_observed_after(before, after, expected):
            expected["observed_at"] = BEFORE_OBSERVED
            after["ledger_rows"][0]["observed_at"] = BEFORE_OBSERVED
            after["acceptance"]["observed_at"] = BEFORE_OBSERVED
            after["acceptance"]["updated_at"] = BEFORE_OBSERVED
            for row in after["currents"]:
                row["updated_at"] = BEFORE_OBSERVED
            after["currents"] = sort_currents(after["currents"])
            for row in after["prices"]:
                if row["id"] in NEW_IDS.values():
                    row["observed_at"] = BEFORE_OBSERVED
                    row["ingested_at"] = BEFORE_OBSERVED

        def orphan_row(before, after, expected):
            after["global_orphan_currents"].append({
                "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
                "variant": "Schlamm", "price_id": 9876543,
                "updated_at": AFTER_OBSERVED,
            })

        self.assert_code("new_price_value_mismatch", wrong_value_consistent)
        self.assert_code("acceptance_mismatch", wrong_conditions)
        self.assert_code("snapshot_not_after_before", old_observed_after)
        self.assert_code("orphan_on_owned_pair", orphan_row)

    def test_exact_quote_ledger_format_vectors_and_limits(self):
        # Literal controls (including zmij 1.0.23 dtoa_test::boundary_cases),
        # not expectations generated with the formatter under test.
        for value, store, other in (
            (22.0, "22.0", "22"), (62.00000000000001, "62.00000000000001", "62.0"),
            (1e-8, "1e-8", "1e-08"), (5.960464477539062e-7, "5.960464477539062e-7", "5.960464477539062e-07"),
            (2.9802322387695312e-8, "2.9802322387695312e-8", "2.9802322387695313e-8"),
            (1e-6, "1e-6", "0.000001"), (1e-5, "0.00001", "1e-5"),
            (1e15, "1000000000000000.0", "1e+15"), (1e16, "1e+16", "1e16"),
            (6.62607015e-34, "6.62607015e-34", "6.626070150e-34"),
            (5e-324, None, "5e-324"),  # multiple shortest candidates; not allowlisted
        ):
            with self.subTest(value=value):
                before, after, exp = make_fixture()
                exp["quotes"]["Wendeschneidplatten"] = dict(price=value, price_min=None)
                self.find_price(after, 900101).update(price=value, price_min=None, price_max=None,
                                                      price_kind="exact", confidence=1.0)
                ledger = after["ledger_rows"][0]
                if store is not None:
                    ledger["current_json"] = FOUR.replace("22.0,20.0", store + ",null")
                    self.assertTrue(oracle.verify_transition(before, after, exp)["diagnostic_ok"])
                ledger["current_json"] = FOUR.replace("22.0,20.0", other + ",null")
                code = "ledger_amount_unsupported" if store is None else "ledger_fingerprint_mismatch"
                self.assert_rejected(code, before, after, exp)

    def test_corrupt_target_ledger_is_not_an_unsupported_float(self):
        before, after, exp = make_fixture()
        amount = 10.000000000000005
        exp["quotes"]["Wendeschneidplatten"] = dict(price=amount, price_min=None)
        self.find_price(after, 900101).update(price=amount, price_min=None, price_max=None,
                                              price_kind="exact", confidence=1.0)
        valid = FOUR.replace("22.0,20.0", "10.000000000000005,null")
        ledger = after["ledger_rows"][0]
        ledger["current_json"] = valid
        self.assert_rejected("ledger_amount_unsupported", before, after, exp)
        # Even errors in later slots must be detected before formatting slot 0.
        for bad in (
            valid[:-1], "{}", "[" * 1200 + "0" + "]" * 1200,
            valid.replace(",null]", "]", 1),  # two-field quote
            valid[:-6] + "]", valid[:-1] + ",null]",  # too few / too many slots
            valid[:-5] + "[1,2.0,null]]",  # numeric sludge for an explicit request
            valid.replace("[900104,26.0,23.0]", "null"),
            valid.replace("900104", "true"), valid.replace("900104", "900104.0"),
            valid.replace("900104", "9223372036854775808"), valid.replace("900104", "900103"),
            valid.replace("23.0", "null"), valid.replace("23.0", "false"),
            valid.replace("23.0", "23"), valid.replace("23.0", "23.000000000000004"),
            valid.replace("26.0", '"26.0"'), valid.replace("26.0", "1e309"),
            valid.replace("10.000000000000005", "10.000000000000004"),
        ):
            with self.subTest(bad=bad[:100]):
                ledger["current_json"] = bad
                self.assert_rejected("ledger_fingerprint_mismatch", before, after, exp)

    def test_ledger_binds_minimum_and_typed_id_not_just_json_equality(self):
        before, after, exp = make_fixture()
        row = self.find_price(after, 900101)
        row["price_min"] = 1e-8
        exp["quotes"]["Wendeschneidplatten"]["price_min"] = 1e-8
        ledger = after["ledger_rows"][0]
        good = FOUR.replace("22.0,20.0", "22.0,1e-8")
        ledger["current_json"] = good
        self.assertTrue(oracle.verify_transition(before, after, exp)["diagnostic_ok"])
        for bad in ("true,22.0,1e-8", "900101.0,22.0,1e-8", "9223372036854775808,22.0,1e-8",
                    "900101,22.0,1e-08", "900101,22.0,2e-8", "900101,22.0,1e309",
                    "900101, 22.0,1e-8"):
            ledger["current_json"] = good.replace("900101,22.0,1e-8", bad)
            self.assert_rejected("ledger_fingerprint_mismatch", before, after, exp)

    def test_fixed_codes_for_invalid_types_numbers_and_unicode(self):
        for field in ("price", "price_min"):
            for bad in (10**1000, 2**53 + 1, float("inf"), float("nan"), True):
                with self.subTest(field=field, bad_type=type(bad).__name__):
                    before, after, exp = make_fixture()
                    exp["quotes"]["Widia"][field] = bad
                    self.assert_rejected("expected_quotes_schema", before, after, exp)
        for field, value, code in (
            ("price_kind", [], "price_schema"),
            ("extra_json", "\ud800", "extra_json_invalid"),
            ("extra_json", r'{"value":"\ud800"}', "invalid_json_string"),
            ("extra_json", '{"value":[1e309]}', "extra_json_nonfinite_number"),
            ("notes", "\ud800", "invalid_json_string"),
        ):
            with self.subTest(field=field, code=code):
                before, after, exp = make_fixture()
                for doc in (before, after):
                    self.find_price(doc, 900006)[field] = value
                self.assert_rejected(code, before, after, exp)
        before, after, exp = make_fixture()
        after["ledger_rows"][0]["current_json"] = "\udfff"
        self.assert_rejected("ledger_schema", before, after, exp)

    def test_document_depth_boundary_ignores_escaped_string_delimiters(self):
        leaf = ('["{\\}]' * 100) + '\\'
        for depth in (64, 65):
            obj = leaf
            for _ in range(depth - 1):
                obj = [obj]
            doc = {"deep": obj}  # root object is the first level
            raw = json.dumps(doc, separators=(",", ":")).encode()
            before, after, exp = make_fixture()
            for state in (before, after):
                self.find_price(state, 900006)["extra_json"] = raw.decode()
            if depth == 64:
                self.assertEqual(oracle.canonical_json_bytes(doc), raw)
                self.assertEqual(oracle.decode_canonical_projection(raw), doc)
                self.assertTrue(oracle.verify_transition(before, after, exp)["diagnostic_ok"])
            else:
                with self.assertRaisesRegex(oracle.OracleError, "^json_depth_limit$"):
                    oracle.canonical_json_bytes(doc)
                with self.assertRaisesRegex(oracle.OracleError, "^json_depth_limit$"):
                    oracle.decode_canonical_projection(raw)
                self.assert_rejected("json_depth_limit", before, after, exp)

    def test_1200_levels_rejected_independently_of_interpreter_limit(self):
        raw = '{"deep":' + "[" * 1199 + "0" + "]" * 1199 + "}"
        deep = 0
        for _ in range(1200):
            deep = [deep]
        saved = sys.getrecursionlimit()
        try:
            for limit in (1000, 4000):
                sys.setrecursionlimit(limit)
                with self.subTest(limit=limit):
                    with self.assertRaisesRegex(oracle.OracleError, "^json_depth_limit$"):
                        oracle.decode_canonical_projection(raw)
                    with self.assertRaisesRegex(oracle.OracleError, "^json_depth_limit$"):
                        oracle.canonical_json_bytes(deep)
                    before, after, exp = make_fixture()
                    self.assert_rejected("json_depth_limit", before, after, deep)
                    after["ledger_rows"][0]["current_json"] = raw
                    self.assert_rejected("ledger_fingerprint_mismatch", before, after, exp)
                    self.find_price(before, 900006)["extra_json"] = raw
                    self.assert_rejected("json_depth_limit", before, after, exp)
        finally:
            sys.setrecursionlimit(saved)

    def test_multiple_bad_currents_report_first_in_grade_order(self):
        before, after, exp = make_fixture()
        for p in after["currents"]:
            if p["variant"] == "Wendeschneidplatten":
                p["updated_at"] = FIRST
            elif p["variant"] == "Widia":
                p["price_id"] = BEFORE_IDS["Widia"]
        self.assert_rejected("current_timestamp_mismatch", before, after, exp)

    def test_new_price_metadata_and_unsorted_projection_fail(self):
        def wrong_source(before, after, expected):
            self.find_price(after, NEW_IDS["Widia"])["source_type"] = \
                "telefonisch"

        def wrong_unit(before, after, expected):
            self.find_price(after, NEW_IDS["Widia"])["unit"] = "EUR/t"

        def unsorted_prices(before, after, expected):
            after["prices"] = list(reversed(after["prices"]))

        def unsorted_currents(before, after, expected):
            after["currents"] = list(reversed(after["currents"]))

        self.assert_code("new_price_metadata_mismatch", wrong_source)
        self.assert_code("new_price_metadata_mismatch", wrong_unit)
        self.assert_code("projection_not_canonical", unsorted_prices)
        self.assert_code("projection_not_canonical", unsorted_currents)


if __name__ == "__main__":
    unittest.main()
