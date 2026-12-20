"""Synthetic, isolated tests for the projected release-delta check.

Use in-memory dictionaries and temporary SQLite snapshots. No probe
main(), production path, build, service, network or git command is touched.
"""

import importlib.util
import json
import signal
import socket
import subprocess
import tempfile
import unittest
from contextlib import ExitStack
from pathlib import Path
from unittest import mock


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


class TraderIdentityTests(unittest.TestCase):
    """Use separate SQLite files; no release cycle or live database."""

    def setUp(self):
        import tempfile

        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.probe = load_probe_module()
        self.rows = [(7, "ni-sample"), (22, "nw-sample")]

    def snapshot(self, name, rows):
        import sqlite3
        from contextlib import closing

        # No constraints or affinity: also exercise how invalid snapshots fail.
        db = self.tmp / (name + " #1.db")
        with closing(sqlite3.connect(db)) as conn:
            conn.execute("CREATE TABLE traders (id, slug)")
            conn.executemany("INSERT INTO traders VALUES (?, ?)", rows)
            conn.commit()
        return db

    def test_identity_survives_both_boots_regardless_of_row_order(self):
        paths = [self.snapshot("source", self.rows), self.snapshot("first", reversed(self.rows)),
                 self.snapshot("second", self.rows)]
        self.assertEqual(self.probe.verify_trader_identities(*paths), 2)

    def test_changed_identity_at_either_boot_is_rejected(self):
        baseline = self.snapshot("source", self.rows)
        for n, rows in enumerate(([(22, "ni-sample"), (7, "nw-sample")],
                                  [(7, "ni-sample"), (23, "nw-sample")],
                                  self.rows[:1], self.rows + [(3, "new")])):
            changed = self.snapshot(f"changed-{n}", rows)
            same = self.snapshot(f"same-{n}", self.rows)
            for first, second, phase in ((changed, same, "first"), (same, changed, "second")):
                with self.subTest(rows=rows, phase=phase), self.assertRaisesRegex(ValueError, phase):
                    self.probe.verify_trader_identities(baseline, first, second)

    def test_invalid_or_absent_snapshot_is_not_identity_evidence(self):
        first = self.snapshot("first", self.rows)
        second = self.snapshot("second", self.rows)
        for n, rows in enumerate(([], [(7, "a"), (7, "b")], [(7, "a"), (8, "a")],
                                  [("7", "a")], [(None, "a")], [(7, None)], [(7, " ")])):
            with self.subTest(rows=rows), self.assertRaisesRegex(ValueError, "source"):
                self.probe.verify_trader_identities(self.snapshot(f"source-{n}", rows), first, second)
        with self.assertRaises(ValueError):
            self.probe.verify_trader_identities(first, first, second)
        missing = self.tmp / "missing.db"
        with self.assertRaises(FileNotFoundError):
            self.probe.verify_trader_identities(missing, first, second)
        self.assertFalse(missing.exists())


def boot_event(target, message, level="INFO", **fields):
    return json.dumps({"level": level, "target": target,
                       "fields": {"message": message, **fields}}) + "\n"


def seed_event(count, **kwargs):
    return boot_event("schrott_mcp_ingestion::pipeline",
                      f"ingestion: trader seed up to date ({count} rows written)", **kwargs)


def listen_event(port, *, bound=True, **kwargs):
    return boot_event("schrott_mcp_server", f"schrott-mcp listening on 127.0.0.1:{port}",
                      listener_bound=bound, **kwargs)


class BootMeasurementTests(unittest.TestCase):
    """The log parser consumes structured events, never arbitrary numeric text."""

    @classmethod
    def setUpClass(cls):
        cls.probe = load_probe_module()

    def test_extracts_zero_and_positive_seed_counts_with_the_bind_event(self):
        for count in (0, 37):
            with self.subTest(count=count):
                text = 'not json\n' + seed_event(count) + listen_event(49123) + '{"partial":'
                self.assertEqual(self.probe.boot_measurements(text, "127.0.0.1:49123"),
                                 (count, True))

    def test_ignores_foreign_unstructured_or_invalid_seed_messages(self):
        message = "ingestion: trader seed up to date (5 rows written)"
        invalid = (
            message + "\n",
            boot_event("another::pipeline", message),
            boot_event("schrott_mcp_ingestion::pipeline", message, level="WARN"),
            boot_event("schrott_mcp_ingestion::pipeline", "prefix " + message),
            seed_event(-1), seed_event("+1"), seed_event("1.0"), seed_event("١"),
            json.dumps({"level": "INFO", "target": "schrott_mcp_ingestion::pipeline",
                        "fields": message}) + "\n",
            '{"level":"INFO","fields":\n',
        )
        for text in invalid:
            with self.subTest(text=text):
                self.assertEqual(self.probe.boot_measurements(text + listen_event(49123),
                                                               "127.0.0.1:49123"),
                                 (None, True))


class ProbeBootTests(unittest.TestCase):
    """Exercise the producer with only fake subprocess/HTTP and temporary logs."""

    port = 49123
    health = b'{"ok":true,"service":"schrott-mcp"}'

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.probe_dir = self.root / "probe"
        self.probe_dir.mkdir()
        self.data_dir = self.root / "data"
        self.data_dir.mkdir()
        self.probe = load_probe_module()

    def synthetic_boot(self, initial, *, label="first", later=(), status=200, body=None,
                       exit_at_start=None, exit_after_health=None, forced_kill=False, stop_log="",
                       term_status=-signal.SIGTERM):
        """Deliver log fragments on fake sleeps; forbid real processes, sockets and DBs."""
        body = self.health if body is None else body
        log = self.probe_dir / f"candidate-{label}-boot.log"
        proc = mock.Mock()
        proc.returncode = exit_at_start
        proc.poll.side_effect = lambda: proc.returncode
        signals = []
        proc.send_signal.side_effect = signals.append
        proc.terminate.side_effect = lambda: signals.append(signal.SIGTERM)

        def wait(timeout=None):
            if forced_kill and not proc.kill.called:
                raise subprocess.TimeoutExpired("synthetic", timeout)
            if proc.returncode is None:
                proc.returncode = (-signal.SIGKILL if proc.kill.called else
                                   term_status if signals == [signal.SIGTERM] else 0)
                sink.write(stop_log.encode())
                sink.flush()
            return proc.returncode

        proc.wait.side_effect = wait
        pending = list(later)
        clock = [0.0]
        sink = None
        connections = []
        clients = []

        def start(*args, **kwargs):
            nonlocal sink
            sink = kwargs["stdout"]
            sink.write(initial.encode())
            sink.flush()
            return proc

        def utc_now():
            # The private boot window must cover Popen through the final wait.
            second = 0 if sink is None else (2 if proc.wait.called else 1)
            return f"2026-12-20T17:00:0{second}+00:00"

        def monotonic():
            clock[0] += 0.01
            return clock[0]

        def sleep(_):
            if pending:
                sink.write(pending.pop(0).encode())
                sink.flush()
            else:
                clock[0] += 11

        def connect(host, port, **kwargs):
            connections.append((host, port, log.read_text()))
            response = mock.Mock(status=status)

            def read(*args):
                if exit_after_health is not None:
                    proc.returncode = exit_after_health
                return body

            response.read.side_effect = read
            client = mock.MagicMock()
            client.getresponse.return_value = response
            client.__enter__.return_value = client
            client.__exit__.side_effect = lambda *args: client.close()
            clients.append(client)
            return client

        with ExitStack() as stack:
            for name, value in (("ROOT", self.root), ("PROBE", self.probe_dir),
                                ("SRC", self.root / "src"), ("SERVER", self.root / "server"),
                                ("PROD", self.root / "no-production")):
                stack.enter_context(mock.patch.object(self.probe, name, value))
            popen = stack.enter_context(mock.patch.object(self.probe.subprocess, "Popen",
                                                         side_effect=start))
            stack.enter_context(mock.patch.object(self.probe.http.client, "HTTPConnection",
                                                  side_effect=connect))
            stack.enter_context(mock.patch.object(self.probe, "now", side_effect=utc_now))
            stack.enter_context(mock.patch.object(self.probe.time, "monotonic", side_effect=monotonic))
            stack.enter_context(mock.patch.object(self.probe.time, "sleep", side_effect=sleep))
            stack.enter_context(mock.patch.object(socket, "socket",
                                                  side_effect=AssertionError("real socket forbidden")))
            stack.enter_context(mock.patch.object(socket, "create_connection",
                                                  side_effect=AssertionError("network forbidden")))
            stack.enter_context(mock.patch.object(self.probe.sqlite3, "connect",
                                                  side_effect=AssertionError("database forbidden")))
            try:
                result = self.probe.boot(label, self.port, self.data_dir)
            except ValueError as error:
                result = error
        popen.assert_called_once()
        self.assertEqual(popen.call_args.args[0],
                         [str(self.root / "server"), "--data-dir", str(self.data_dir),
                          "--bind", f"127.0.0.1:{self.port}"])
        return result, proc, signals, connections, clients

    def assert_stopped_by_sigterm(self, proc, signals):
        self.assertEqual(signals, [signal.SIGTERM])
        self.assertEqual(proc.returncode, -signal.SIGTERM)
        proc.kill.assert_not_called()

    def assert_loopback_health_requests(self, connections, clients):
        self.assertTrue(connections, "expected a health request")
        for host, port, text in connections:
            self.assertEqual((host, port), ("127.0.0.1", self.port))
            # Both events must already be in the child's log at connection time.
            self.assertIn(listen_event(self.port), text)
            self.assertIn("schrott_mcp_ingestion::pipeline", text)
        for client in clients:
            client.request.assert_called_once_with("GET", "/health")
            client.close.assert_called_once()

    def test_both_events_must_precede_connection_in_either_arrival_order(self):
        for label, count in (("first", 37), ("first", 0), ("second", 0)):
            for initial, delayed in ((seed_event(count), listen_event(self.port)),
                                     (listen_event(self.port), seed_event(count))):
                with self.subTest(label=label, count=count, initial=initial):
                    result, proc, signals, connections, clients = self.synthetic_boot(
                        initial, label=label, later=(delayed,))
                    self.assertIsInstance(result, dict, result)
                    self.assertEqual(result["seed_rows_written"], count)
                    self.assertEqual(result["started_utc"], "2026-12-20T17:00:00+00:00")
                    self.assertEqual(result["stopped_utc"], "2026-12-20T17:00:02+00:00")
                    self.assertIs(result["health_ok"], True)
                    self.assertEqual(result["listener_address"], f"127.0.0.1:{self.port}")
                    self.assertEqual(result["health_http_status"], 200)
                    self.assertEqual(json.loads(result["health_response"]), json.loads(self.health))
                    self.assertIs(result["terminated_by_probe_sigterm"], True)
                    self.assertEqual(result["exit_code"], -signal.SIGTERM)
                    self.assert_stopped_by_sigterm(proc, signals)
                    self.assert_loopback_health_requests(connections, clients)
                    self.assertIn(seed_event(count), connections[0][2])

    def test_foreign_seed_like_events_do_not_make_a_valid_measurement_ambiguous(self):
        message = "ingestion: trader seed up to date (4 rows written)"
        foreign = (boot_event("foreign", message) +
                   boot_event("schrott_mcp_ingestion::pipeline", message, level="DEBUG"))
        result, proc, signals, connections, clients = self.synthetic_boot(
            foreign + seed_event(3) + listen_event(self.port))
        self.assertIsInstance(result, dict, result)
        self.assertEqual(result["seed_rows_written"], 3)
        self.assert_loopback_health_requests(connections, clients)
        self.assert_stopped_by_sigterm(proc, signals)

    def test_missing_or_foreign_seed_event_never_allows_http(self):
        message = "ingestion: trader seed up to date (3 rows written)"
        for seed in ("", message + "\n", boot_event("foreign", message),
                     boot_event("schrott_mcp_ingestion::pipeline", message, level="DEBUG"),
                     seed_event(-1), '{"incomplete":'):
            with self.subTest(seed=seed):
                result, proc, signals, connections, _ = self.synthetic_boot(
                    seed + "\n" + listen_event(self.port))
                self.assertIsInstance(result, ValueError, result)
                self.assertEqual(connections, [])
                self.assert_stopped_by_sigterm(proc, signals)

    def test_missing_foreign_or_inexact_listen_event_never_allows_http(self):
        message = f"schrott-mcp listening on 127.0.0.1:{self.port}"
        for listening in ("", message + "\n",
                          # Older servers logged this text before bind; the boolean matters.
                          boot_event("schrott_mcp_server", message),
                          listen_event(self.port, bound=False), listen_event(self.port, bound=1),
                          listen_event(self.port, bound="true"),
                          boot_event("foreign", message, listener_bound=True),
                          boot_event("schrott_mcp_server", message, level="WARN", listener_bound=True),
                          listen_event(self.port + 1),
                          boot_event("schrott_mcp_server", message + " extra", listener_bound=True),
                          boot_event("schrott_mcp_server",
                                     f"schrott-mcp listening on 0.0.0.0:{self.port}",
                                     listener_bound=True)):
            with self.subTest(listening=listening):
                result, proc, signals, connections, _ = self.synthetic_boot(
                    seed_event(3) + listening)
                self.assertIsInstance(result, ValueError, result)
                self.assertEqual(connections, [])
                self.assert_stopped_by_sigterm(proc, signals)

    def test_multiple_seed_completion_events_are_ambiguous(self):
        for label, first, second in (("first", 3, 3), ("first", 3, 4), ("second", 0, 1)):
            with self.subTest(label=label, first=first, second=second):
                result, proc, signals, connections, _ = self.synthetic_boot(
                    seed_event(first) + seed_event(second) + listen_event(self.port), label=label)
                self.assertIsInstance(result, ValueError, result)
                self.assertEqual(connections, [])
                self.assert_stopped_by_sigterm(proc, signals)

    def test_seed_duplicate_during_shutdown_invalidates_final_log(self):
        result, proc, signals, connections, clients = self.synthetic_boot(
            seed_event(3) + listen_event(self.port), stop_log=seed_event(3))
        self.assertIsInstance(result, ValueError, result)
        self.assert_loopback_health_requests(connections, clients)
        self.assert_stopped_by_sigterm(proc, signals)

    def test_second_boot_requires_a_measured_zero(self):
        result, proc, signals, _, _ = self.synthetic_boot(
            seed_event(1) + listen_event(self.port), label="second")
        self.assertIsInstance(result, ValueError, result)
        self.assert_stopped_by_sigterm(proc, signals)

    def test_invalid_health_responses_are_not_success(self):
        cases = ((503, self.health), (302, self.health), (200, b"not json"),
                 (200, b"\xff"), (200, b"[]"),
                 (200, b'{"ok":1,"service":"schrott-mcp"}'),
                 (200, b'{"ok":false,"service":"schrott-mcp"}'),
                 (200, b'{"ok":false,"ok":true,"service":"schrott-mcp"}'),
                 (200, b'{"ok":true,"service":"schrott-mcp","extra":NaN}'),
                 (200, b'{"ok":true,"service":"other"}'), (200, b'{"ok":true}'))
        for status, body in cases:
            with self.subTest(status=status, body=body):
                result, proc, signals, connections, clients = self.synthetic_boot(
                    seed_event(3) + listen_event(self.port), status=status, body=body)
                self.assertIsInstance(result, ValueError, result)
                self.assert_loopback_health_requests(connections, clients)
                self.assert_stopped_by_sigterm(proc, signals)

    def test_premature_exit_even_with_sigterm_status_is_not_a_probe_stop(self):
        for when in ("start", "health"):
            for code in (0, -signal.SIGTERM):
                with self.subTest(when=when, code=code):
                    kwargs = ({"exit_at_start": code} if when == "start"
                              else {"exit_after_health": code})
                    result, proc, signals, connections, clients = self.synthetic_boot(
                        seed_event(3) + listen_event(self.port), **kwargs)
                    self.assertIsInstance(result, ValueError, result)
                    self.assertEqual(signals, [])
                    proc.kill.assert_not_called()
                    if when == "start":
                        self.assertEqual(connections, [])
                    else:
                        self.assert_loopback_health_requests(connections, clients)

    def test_handled_sigterm_without_signal_exit_is_not_success(self):
        result, proc, signals, connections, clients = self.synthetic_boot(
            seed_event(3) + listen_event(self.port), term_status=0)
        self.assertIsInstance(result, ValueError, result)
        self.assert_loopback_health_requests(connections, clients)
        self.assertEqual(signals, [signal.SIGTERM])
        self.assertEqual(proc.returncode, 0)
        proc.kill.assert_not_called()

    def test_forced_kill_after_sigterm_is_not_success(self):
        result, proc, signals, connections, clients = self.synthetic_boot(
            seed_event(3) + listen_event(self.port), forced_kill=True)
        self.assertIsInstance(result, ValueError, result)
        self.assert_loopback_health_requests(connections, clients)
        self.assertEqual(signals, [signal.SIGTERM])
        proc.kill.assert_called_once_with()
        self.assertEqual(proc.wait.call_count, 2)
        self.assertEqual(proc.returncode, -signal.SIGKILL)


if __name__ == "__main__":
    unittest.main()
