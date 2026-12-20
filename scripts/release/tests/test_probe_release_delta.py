"""Synthetic, isolated tests for the projected release-delta check.

Use in-memory dictionaries and two temporary SQLite snapshots. No probe
main(), production path, build, service, network or git command is touched.
"""

import importlib.util
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
PROBE = ROOT / "scripts/probe_release.py"


def load_probe_module():
    spec = importlib.util.spec_from_file_location("synthetic_probe_release", PROBE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class ProbeReleaseDeltaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.probe = load_probe_module()

    def row(self, slug="ni-test-row", **overrides):
        values = {
            "slug": slug,
            "name": "Synthetischer Betrieb",
            "trader_type": "schrotthandel",
            "state": "NI",
            "city": "Teststadt",
            "street": "",
            "postcode": "",
            "phone": "",
            "email": "",
            "opening_hours": "",
            "website": "",
            "website_status": "unbekannt",
            "status": "aktiv",
            "description": "",
            "lat": None,
            "lon": None,
            "dropoff_json": "{}",
            "pickup_json": "{}",
            "certifications": "[]",
            "notes": "Synthetische Notiz",
        }
        values.update(overrides)
        return {column: values[column] for column in self.probe.TRADER_COLUMNS}

    def seed(self, slug="ni-test-row", **overrides):
        values = self.row(slug)
        values.update({
            "clear_fields": "",
            "preserve_fields": "",
            "lat": "",
            "lon": "",
        })
        values.update(overrides)
        return values

    def evaluate(self, before, after, seed):
        result = self.probe.evaluate_effective_delta(before, after, seed)
        # The operative full-audit flag is never allowed to be a positive claim.
        self.assertIs(result["all_changes_explained_by_seed"], False)
        self.assertIs(result["full_audit_implemented"], False)
        scope = result["partial_projected_seed_check_scope"].lower()
        for word in ("partial", "extra_json", "updated_at", "notes", "tables"):
            self.assertIn(word, scope)
        return result

    def assert_unexplained(self, result, slug, field_part=None):
        self.assertFalse(result["partial_projected_seed_check_ok"])
        self.assertTrue(result["unexplained_changes"])
        matches = [u for u in result["unexplained_changes"] if u.get("slug") == slug]
        self.assertTrue(matches, result["unexplained_changes"])
        if field_part is not None:
            self.assertTrue(any(field_part in str(u.get("field")) for u in matches),
                            matches)

    def test_preserved_street_and_postcode_emptied_is_unexplained(self):
        slug = "ni-preserve-street"
        before = {slug: self.row(slug, street="Alte Str. 1", postcode="12345")}
        after = {slug: self.row(slug, street="", postcode="", notes="neu")}
        seed = {slug: self.seed(slug, street="", postcode="",
                                preserve_fields="postcode,street")}
        result = self.evaluate(before, after, seed)
        self.assertIn({"slug": slug, "fields": ["street", "postcode", "notes"]},
                      result["changed_rows"])
        self.assert_unexplained(result, slug, "street")
        self.assert_unexplained(result, slug, "postcode")

    def test_preserved_field_changed_to_seed_value_is_still_unexplained(self):
        slug = "ni-preserve-conflict"
        before = {slug: self.row(slug, street="Alt")}
        after = {slug: self.row(slug, street="Neu")}
        seed = {slug: self.seed(slug, street="Neu", preserve_fields="street")}
        result = self.evaluate(before, after, seed)
        self.assert_unexplained(result, slug, "street")

    def test_blank_enrichment_without_clear_directive_is_unexplained(self):
        slug = "ni-phone-no-clear"
        before = {slug: self.row(slug, phone="0123")}
        after = {slug: self.row(slug, phone="")}
        seed = {slug: self.seed(slug, phone="", clear_fields="")}
        result = self.evaluate(before, after, seed)
        self.assert_unexplained(result, slug, "phone")

    def test_populated_enrichment_cannot_be_withdrawn_by_literal_default(self):
        slug = "ni-curated"
        for field, stored, default in (
            ("website_status", "aktiv", "unbekannt"),
            ("dropoff_json", '{"allowed":true}', "{}"),
            ("dropoff_json", '{"allowed":true}', '{"note":"test"}'),
            ("pickup_json", '{"allowed":true}', "{ }"),
            ("certifications", '["EFB"]', "[]"),
            ("certifications", '["EFB"]', "[ ]"),
            ("phone", "012345", "   "),
        ):
            with self.subTest(field=field, default=default):
                before = {slug: self.row(slug, **{field: stored})}
                after = {slug: self.row(slug, **{field: default})}
                seed = {slug: self.seed(slug, **{field: default})}
                self.assert_unexplained(self.evaluate(before, after, seed), slug, field)
                seed = {slug: self.seed(slug, clear_fields=field, **{field: ""})}
                after = {slug: self.row(slug, **{field: self.probe.CLEAR_DEFAULTS[field]})}
                cleared = self.evaluate(before, after, seed)
                self.assertTrue(cleared["partial_projected_seed_check_ok"], cleared)

        valid = {"dropoff_json": '{"allowed":true}', "pickup_json": '{"allowed":false}',
                 "website_status": "aktiv", "certifications": '["EFB"]', "phone": "0123"}
        replacement = self.evaluate({slug: self.row(slug)}, {slug: self.row(slug, **valid)},
                                    {slug: self.seed(slug, **valid)})
        self.assertTrue(replacement["partial_projected_seed_check_ok"], replacement)

    def test_empty_stored_and_empty_seed_allow_only_the_actual_fallback(self):
        slug = "ni-empty-stored"
        for field, fallback in self.probe.CLEAR_DEFAULTS.items():
            if fallback == "":
                continue
            with self.subTest(field=field):
                before = {slug: self.row(slug, **{field: ""})}
                seed = {slug: self.seed(slug, **{field: ""})}
                after = {slug: self.row(slug, **{field: fallback})}
                result = self.evaluate(before, after, seed)
                self.assertEqual(result["changed_field_row_counts"], {field: 1})
                self.assertTrue(result["partial_projected_seed_check_ok"], result)
                bad = {slug: self.row(slug, **{field: "unrelated"})}
                self.assert_unexplained(self.evaluate(before, bad, seed), slug, field)

    def test_clear_directive_is_only_partial_projection_consistency(self):
        slug = "ni-phone-clear"
        before = {slug: self.row(slug, phone="0123")}
        after = {slug: self.row(slug, phone="")}
        seed = {slug: self.seed(slug, phone="", clear_fields="phone")}
        result = self.evaluate(before, after, seed)
        self.assertEqual(result["unexplained_changes"], [])
        self.assertIs(result["partial_projected_seed_check_ok"], True)

    def test_corpus_clear_check_includes_missing_and_unchanged_target_rows(self):
        slug = "ni-corpus-clear"
        seed = {slug: self.seed(slug, clear_fields=" geo, phone ")}
        for rows in ({}, {slug: self.row(slug, phone="0123")},
                     {slug: self.row(slug, lat="", lon=None)}):
            with self.subTest(rows=rows):
                check = self.probe.evaluate_clear_directives(seed, rows)
                self.assertFalse(check["all_clears_applied"])
                self.assertTrue(check["violations"])
        good = self.probe.evaluate_clear_directives(seed, {slug: self.row(slug)})
        self.assertEqual(good, {"cleared_rows_checked": 1, "violations": [],
                                "all_clears_applied": True})

    def test_core_address_blanking_without_preserve_is_partial_only(self):
        slug = "ni-address-blank"
        before = {slug: self.row(slug, street="Alt")}
        after = {slug: self.row(slug, street="")}
        seed = {slug: self.seed(slug, street="")}
        result = self.evaluate(before, after, seed)
        self.assertEqual(result["unexplained_changes"], [])
        self.assertIs(result["partial_projected_seed_check_ok"], True)

    def test_blank_geo_without_clear_is_unexplained_but_clear_geo_passes_partial(self):
        slug = "ni-geo"
        before = {slug: self.row(slug, lat=52.1, lon=9.2)}
        after = {slug: self.row(slug, lat=None, lon=None)}
        missing = self.evaluate(before, after,
                                {slug: self.seed(slug, lat="", lon="")})
        self.assert_unexplained(missing, slug, "lat")
        cleared = self.evaluate(before, after,
                                {slug: self.seed(slug, lat="", lon="",
                                                  clear_fields="geo")})
        self.assertEqual(cleared["unexplained_changes"], [])
        self.assertIs(cleared["partial_projected_seed_check_ok"], True)

    def test_deleted_row_is_counted_and_unexplained(self):
        kept, gone = "ni-kept", "ni-deleted"
        before = {kept: self.row(kept), gone: self.row(gone)}
        after = {kept: self.row(kept)}
        seed = {kept: self.seed(kept), gone: self.seed(gone)}
        result = self.evaluate(before, after, seed)
        self.assertEqual(result["changed_trader_count"], 1)
        self.assertIn({"slug": gone, "fields": ["__deleted_row__"]},
                      result["changed_rows"])
        self.assert_unexplained(result, gone, "__deleted_row__")

    def test_insert_is_counted_and_unexplained_even_with_matching_seed(self):
        slug = "ni-inserted"
        after = {slug: self.row(slug, street="Neu 1", phone="987")}
        seed = {slug: self.seed(slug, street="Neu 1", phone="987")}
        result = self.evaluate({}, after, seed)
        self.assertEqual(result["changed_trader_count"], 1)
        self.assertIn({"slug": slug, "fields": ["__new_row__"]},
                      result["changed_rows"])
        self.assert_unexplained(result, slug, "__new_row__")

    def test_missing_seed_row_never_explains_changed_fields(self):
        slug = "ni-no-seed"
        before = {slug: self.row(slug, name="Alt", street="Alt 1")}
        after = {slug: self.row(slug, name="Neu", street="")}
        result = self.evaluate(before, after, {})
        self.assert_unexplained(result, slug, "name")
        self.assert_unexplained(result, slug, "street")

    def test_malformed_directive_type_is_unexplained(self):
        slug = "ni-bad-directive"
        before = {slug: self.row(slug, street="Alt")}
        after = {slug: self.row(slug, street="")}
        seed = {slug: self.seed(slug, street="", preserve_fields=["street"])}
        result = self.evaluate(before, after, seed)
        self.assert_unexplained(result, slug)

    def test_explicit_null_directives_are_malformed(self):
        slug = "ni-null-directive"
        before = {slug: self.row(slug, street="Alt", phone="0123")}
        after = {slug: self.row(slug, street="", phone="")}
        for overrides in ({"preserve_fields": None}, {"clear_fields": None}):
            with self.subTest(overrides=overrides):
                seed = {slug: self.seed(slug, street="", phone="", **overrides)}
                result = self.evaluate(before, after, seed)
                self.assert_unexplained(result, slug, "street")
                self.assert_unexplained(result, slug, "phone")

    def test_one_sided_seed_and_result_geo_pairs_are_unexplained(self):
        slug = "ni-geo-pair"
        before = {slug: self.row(slug, lat=52.1, lon=9.2)}
        seed_bad = {slug: self.seed(slug, lat="", lon="9.3")}
        after_bad = {slug: self.row(slug, lat=None, lon=9.3)}
        result = self.evaluate(before, after_bad, seed_bad)
        self.assert_unexplained(result, slug, "lat")
        self.assert_unexplained(result, slug, "lon")
        seed_ok = {slug: self.seed(slug, lat="52.1", lon="9.3")}
        result = self.evaluate(before, after_bad, seed_ok)
        self.assert_unexplained(result, slug, "lat")

    def test_extra_fields_count_as_changed_but_stay_unexplained_by_projection(self):
        slug = "ni-extra-fields"
        before_row = self.row(slug)
        before_row.update({"extra_json": '{"seed_hash":"a"}', "updated_at": "t1"})
        after_row = self.row(slug)
        after_row.update({"extra_json": '{"seed_hash":"b"}', "updated_at": "t2"})
        result = self.evaluate({slug: before_row}, {slug: after_row},
                               {slug: self.seed(slug)})
        self.assertEqual(result["changed_trader_count"], 1)
        self.assertIn({"slug": slug, "fields": ["extra_json", "updated_at"]},
                      result["changed_rows"])
        self.assertEqual(result["unexplained_changes"], [])
        self.assertIs(result["partial_projected_seed_check_ok"], True)

    def test_tiny_coordinate_change_is_counted_exactly(self):
        slug = "ni-geo-exact"
        before = {slug: self.row(slug, lat=52.1, lon=9.2)}
        after = {slug: self.row(slug, lat=52.1000000005, lon=9.2)}
        seed = {slug: self.seed(slug, lat="52.1", lon="9.2")}
        result = self.evaluate(before, after, seed)
        self.assertEqual(result["changed_trader_count"], 1)
        self.assertIn({"slug": slug, "fields": ["lat"]}, result["changed_rows"])
        self.assert_unexplained(result, slug, "lat")
        exact = {slug: self.seed(slug, lat="52.10000000050", lon="9.200")}
        self.assertTrue(self.evaluate(before, after, exact)["partial_projected_seed_check_ok"])

    def test_geo_clear_with_half_cleared_pair_is_unexplained(self):
        slug = "ni-geo-half-clear"
        before = {slug: self.row(slug, lat=52.1, lon=9.2)}
        seed = {slug: self.seed(slug, lat="", lon="", clear_fields="geo")}
        for after_row in (self.row(slug, lat=None, lon=9.2),
                          self.row(slug, lat=52.1, lon=None)):
            with self.subTest(after=after_row):
                result = self.evaluate(before, {slug: after_row}, seed)
                self.assertTrue(result["unexplained_changes"], result)
                self.assertFalse(result["partial_projected_seed_check_ok"])

    def test_null_vs_empty_geo_change_is_counted_exactly(self):
        slug = "ni-geo-null-empty"
        before = {slug: self.row(slug, lat=None, lon=None)}
        after = {slug: self.row(slug, lat="", lon=None)}
        seed = {slug: self.seed(slug, lat="", lon="")}
        result = self.evaluate(before, after, seed)
        self.assertEqual(result["changed_trader_count"], 1)
        self.assertIn({"slug": slug, "fields": ["lat"]}, result["changed_rows"])

    def test_geo_clear_requires_two_sql_nulls_not_empty_strings(self):
        slug = "ni-clear-null"
        before = {slug: self.row(slug, lat=52.1, lon=9.2)}
        seed = {slug: self.seed(slug, clear_fields="geo")}
        for lat, lon in (("", None), (None, ""), ("", "")):
            with self.subTest(lat=lat, lon=lon):
                result = self.evaluate(before, {slug: self.row(slug, lat=lat, lon=lon)}, seed)
                self.assert_unexplained(result, slug)

    def test_changed_coordinate_must_match_the_whole_authoritative_pair(self):
        slug = "ni-pair"
        before = {slug: self.row(slug, lat=52.1, lon=9.2)}
        after = {slug: self.row(slug, lat=52.2, lon=9.2)}
        for lat, lon in (("52.2", "9.3"), ("52.2", True), ("52.2", "9.2 "),
                         ("52.2", "NaN"), ("52.2", "9.2_0"), ("52.2", None)):
            with self.subTest(lat=lat, lon=lon):
                seed = {slug: self.seed(slug, lat=lat, lon=lon)}
                self.assert_unexplained(self.evaluate(before, after, seed), slug, "lat")
        seed = {slug: self.seed(slug, lat="52.2", lon="9.2")}
        self.assertTrue(self.evaluate(before, after, seed)["partial_projected_seed_check_ok"])

    def test_preserved_address_counts_null_and_empty_as_distinct(self):
        slug = "ni-address-stored"
        before = {slug: self.row(slug, street=None)}
        after = {slug: self.row(slug, street="")}
        seed = {slug: self.seed(slug, preserve_fields="street")}
        self.assert_unexplained(self.evaluate(before, after, seed), slug, "street")

    def test_rows_of_snapshot_counts_extra_only_changes(self):
        import sqlite3
        import tempfile

        slug = "ni-snapshot-row"
        columns = self.probe.SNAPSHOT_COLUMNS
        with tempfile.TemporaryDirectory() as name:
            snapshots = []
            for extra_json, updated_at in (('{"seed_hash":"a"}', "t1"),
                                           ('{"seed_hash":"b"}', "t2")):
                db_path = Path(name) / f"snap-{updated_at}.db"
                conn = sqlite3.connect(db_path)
                conn.execute(
                    "CREATE TABLE traders ({} TEXT)".format(
                        ", ".join(columns)))
                row = self.row(slug)
                row.update({"extra_json": extra_json, "updated_at": updated_at})
                conn.execute(
                    "INSERT INTO traders VALUES ({})".format(
                        ", ".join("?" * len(columns))),
                    [row[c] for c in columns])
                conn.commit()
                conn.close()
                snapshots.append(self.probe.rows_of(db_path))
            result = self.evaluate(snapshots[0], snapshots[1],
                                   {slug: self.seed(slug)})
            self.assertEqual(result["changed_trader_count"], 1)
            self.assertIn({"slug": slug, "fields": ["extra_json", "updated_at"]},
                          result["changed_rows"])

    def test_unchanged_and_notes_only_never_claim_full_audit(self):
        slug = "ni-unchanged"
        before = {slug: self.row(slug, notes="alt")}
        after = {slug: self.row(slug, notes="neu")}
        seed = {slug: self.seed(slug, notes="vollstaendiger Seed-Text")}
        result = self.evaluate(before, after, seed)
        self.assertEqual(result["unexplained_changes"], [])
        self.assertIs(result["partial_projected_seed_check_ok"], True)
        unchanged = self.evaluate(before, dict(before), seed)
        self.assertEqual(unchanged["changed_trader_count"], 0)
        self.assertIs(unchanged["all_changes_explained_by_seed"], False)


if __name__ == "__main__":
    unittest.main()
