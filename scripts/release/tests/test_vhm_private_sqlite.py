"""Synthetic SQLite projection tests. No production paths or helper process."""

from contextlib import closing, contextmanager
import importlib.util
import math
from pathlib import Path
import re
import sqlite3
import struct
import tempfile
import unittest

from test_vhm_private_oracle import (
    BEFORE_IDS, MATERIAL_ID, TRADER_ID, make_fixture, oracle, sort_currents)


RELEASE = Path(__file__).resolve().parents[1]
STORE = RELEASE.parents[1] / "crates/store/src/public"
SPEC = importlib.util.spec_from_file_location(
    "vhm_private_sqlite_under_test", RELEASE / "vhm_private_sqlite.py")
extractor = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(extractor)


def rust_schema(module):
    source = (STORE / (module + ".rs")).read_text(encoding="utf-8")
    return re.search(r'const SCHEMA: &str = "([^"]+)";', source).group(1)


TRADERS_DDL = rust_schema("traders").split("CREATE VIRTUAL", 1)[0]
MATERIALS_DDL = rust_schema("materials")
PRICES_DDL = rust_schema("prices")
BASE_DDL = TRADERS_DDL + MATERIALS_DDL + PRICES_DDL
VHM_DDL = rust_schema("vhm_hartmetall")
LEGACY_BEFORE = "legacy-v19-before"
LEGACY_INITIALIZED = "legacy-v19-initialized"
FRESH = "rust-fresh"


def legacy_ddl():
    # Model the observed additive layouts on a blank synthetic catalog. Only
    # the fixture setup runs DDL; the adapter never executes it.
    def move_to_alter(schema, table, columns):
        create, tail = schema.split("\n);", 1)
        definitions = []
        for column in columns:
            match = re.search(rf"^    ({column} .*),\n", create, flags=re.MULTILINE)
            if match is None:
                raise ValueError(f"missing Rust DDL column {column}")
            definitions.append(match.group(1))
            create = create[:match.start()] + create[match.end():]
        return create + "\n);" + tail + "".join(
            f"ALTER TABLE {table} ADD COLUMN {definition};\n" for definition in definitions)

    traders = TRADERS_DDL.replace(
        "    min_quantity_kg REAL,\n",
        "    accepts_dropoff INTEGER NOT NULL DEFAULT 1,\n"
        "    accepts_pickup INTEGER NOT NULL DEFAULT 0,\n"
        "    min_quantity_kg REAL,\n",
    )
    return (move_to_alter(traders, "traders", ("description", "dropoff_json", "pickup_json",
                                               "max_quantity_kg", "website_status", "website_checked_at"))
            + MATERIALS_DDL + move_to_alter(PRICES_DDL, "prices", ("variant", "price_kind"))
            + "PRAGMA user_version=19;")


def insert(db, table, row):
    columns = ",".join(row)
    params = ",".join("?" for _ in row)
    db.execute(f"INSERT INTO {table} ({columns}) VALUES ({params})", tuple(row.values()))


def insert_catalog(db, doc):
    identity = doc["identity"]
    at = doc["acceptance"]["observed_at"] if doc["acceptance"] else "2026-12-08T11:53:27.393086204+00:00"
    insert(db, "traders", dict(id=identity["trader_id"], slug=identity["trader_slug"],
                               name="Synthetic trader", first_seen_at=at, updated_at=at))
    insert(db, "materials", dict(id=identity["material_id"], slug=identity["material_slug"],
                                 name_de="Synthetisch", unit="EUR/kg", updated_at=at))


def insert_price(db, price_id, trader_id, material_id, source_url, extra_json):
    insert(db, "prices", dict(
        id=price_id, trader_id=trader_id, material_id=material_id,
        variant="synthetic", price=11.0, currency="EUR", unit="EUR/kg",
        price_kind="exact", price_min=None, price_max=None, confidence=None,
        source_type="synthetic", published=1, source_url=source_url,
        observed_at="2026-12-08T00:00:00+00:00", published_at=None,
        valid_from=None, valid_to=None, notes="synthetic scope row",
        extra_json=extra_json, ingested_at="2026-12-08T00:00:00+00:00"))


def insert_current(db, trader_id, material_id, variant, price_id):
    insert(db, "current_prices", dict(
        trader_id=trader_id, material_id=material_id, variant=variant,
        price_id=price_id, updated_at="2026-12-08T00:00:00+00:00"))


@contextmanager
def sample(doc, mode=FRESH, change=None):
    with closing(sqlite3.connect(":memory:")) as db:
        base_ddl = legacy_ddl() if mode.startswith("legacy-") else BASE_DDL
        db.executescript(
            "PRAGMA temp_store=MEMORY; PRAGMA trusted_schema=OFF;" + base_ddl)
        if mode != LEGACY_BEFORE:
            db.executescript(VHM_DDL)
        insert_catalog(db, doc)
        for table, field in (("prices", "prices"), ("current_prices", "currents"),
                             ("current_prices", "global_orphan_currents"),
                             ("vhm_hartmetall_snapshots", "ledger_rows"),
                             ("article_acceptance_owners", "article_owners_for_pair")):
            for row in reversed(doc[field]):
                insert(db, table, row)
        if doc["acceptance"] is not None:
            insert(db, "trader_materials", doc["acceptance"])
        if change:
            change(db)
        db.commit()
        db.execute("PRAGMA query_only=ON")
        db.execute("BEGIN")
        yield db


class ProjectionTests(unittest.TestCase):
    def test_exact_typed_projection_of_the_pinned_pair(self):
        expected, _, _ = make_fixture()
        with sample(expected) as db:
            actual = extractor.extract_projection(db, phase="before", schema_mode=FRESH)
            self.assertTrue(db.in_transaction)
            self.assertEqual(db.execute("PRAGMA query_only").fetchone(), (1,))
        self.assertEqual(oracle.canonical_json_bytes(actual),
                         oracle.canonical_json_bytes(expected))

    def test_legacy_modes_project_both_sludge_variants_exactly(self):
        for sludge_request in (True, False):
            with self.subTest(sludge_request=sludge_request):
                before, after, _ = make_fixture(sludge_request)
                with sample(before, LEGACY_BEFORE) as db:
                    actual = extractor.extract_projection(
                        db, phase="before", schema_mode=LEGACY_BEFORE)
                self.assertEqual(oracle.canonical_json_bytes(actual),
                                 oracle.canonical_json_bytes(before))
                with sample(after, LEGACY_INITIALIZED) as db:
                    actual = extractor.extract_projection(
                        db, phase="after", schema_mode=LEGACY_INITIALIZED)
                self.assertEqual(oracle.canonical_json_bytes(actual),
                                 oracle.canonical_json_bytes(after))

    def test_scope_uses_sqlite_pair_url_and_semantic_owner_union(self):
        before, _, _ = make_fixture()
        api = "https://www.vhm-hartmetall.de/vhm-preise-aktuell.php"
        other_url = "https://synthetic.invalid/other"
        foreign_pair = (999999, 888888)
        rows = [
            # ID, trader, material, source URL, raw extra_json, in scope?
            (900201, TRADER_ID, MATERIAL_ID, other_url, "not-json", True),
            (900202, *foreign_pair, api, '{"snapshot_owner":"other"}', True),
            (900203, *foreign_pair, other_url,
             '{"snapshot_owne\\u0072":"vhm-hartmetall-v1"}', True),
            (900204, *foreign_pair, other_url,
             '{"snapshot_owner":"other","snapshot_owner":"vhm-hartmetall-v1"}', True),
            (900205, *foreign_pair, other_url,
             '{"snapshot_owner":"vhm-hartmetall-v1","snapshot_owner":"other"}', False),
            (900206, *foreign_pair, other_url,
             '{"nested":{"snapshot_owner":"vhm-hartmetall-v1"}}', False),
            (900207, *foreign_pair, other_url,
             '{"snapshot_owner":"vhm-hartmetall\\u002dv1"}', True),
            (900208, *foreign_pair, other_url,
             'prefix {"snapshot_owner":"vhm-hartmetall-v1"}', False),
            (900209, TRADER_ID, MATERIAL_ID, other_url,
             '{"snapshot_owner":123}', True),
            (900210, *foreign_pair, api, "not-json", True),
            (900211, TRADER_ID, 888888, other_url,
             '{"snapshot_owner":"other"}', False),
            (900212, *foreign_pair, api,
             '{"snapshot_owner":"vhm-hartmetall-v1","snapshot_owner":"other"}', True),
            (900213, *foreign_pair, api + "/",
             '{"snapshot_owner":"other"}', False),
            (900214, TRADER_ID, MATERIAL_ID, api,
             '{"snapshot_owner":"vhm-hartmetall-v1","snapshot_owner":"other"}', True),
            (900215, *foreign_pair, other_url,
             '{"items":[{"snapshot_owner":"vhm-hartmetall-v1"}]}', False),
            (900216, *foreign_pair,
             "HTTPS://www.vhm-hartmetall.de/vhm-preise-aktuell.php",
             '{"snapshot_owner":"other"}', False),
            (900217, *foreign_pair, other_url,
             '{"snapshot_ownerr":"vhm-hartmetall-v1"}', False),
            (900218, *foreign_pair, other_url,
             '{"snapshot_owner":"other","snapshot_owne\\u0072":"vhm-hartmetall-v1"}', True),
            (900219, 999999, MATERIAL_ID, other_url,
             '{"snapshot_owner":null}', False),
            (900220, *foreign_pair, other_url,
             '{"snapshot_owner":"vhm-hartmetall-v1 "}', False),
            (900221, *foreign_pair, other_url,
             '{"snapshot_owne\\u0072":"vhm-hartmetall-v1","snapshot_owner":"other"}', False),
            (900222, *foreign_pair, other_url,
             '{"snapshot_owner":"other","snapshot_owne\\u0072":"vhm-hartmetall-v1"}', True),
            (900223, TRADER_ID, MATERIAL_ID, other_url, '"scalar"', True),
            (900224, *foreign_pair, api, "[]", True),
        ]

        def add_rows(db):
            for price_id, trader_id, material_id, source_url, extra, _ in rows:
                insert_price(db, price_id, trader_id, material_id, source_url, extra)

        with sample(before, change=add_rows) as db:
            actual = extractor.extract_projection(db, phase="before", schema_mode=FRESH)
        included = [row[0] for row in rows if row[-1]]
        expected_ids = sorted([*BEFORE_IDS.values(), 900006, 900007, 900008, *included])
        self.assertEqual([row["id"] for row in actual["prices"]], expected_ids)
        by_id = {row["id"]: row for row in actual["prices"]}
        self.assertEqual(by_id[900201]["extra_json"], "not-json")
        self.assertEqual(by_id[900210]["extra_json"], "not-json")

    def test_reverse_currents_and_global_orphans_are_complete(self):
        before, _, _ = make_fixture()
        api = "https://www.vhm-hartmetall.de/vhm-preise-aktuell.php"
        foreign_url_current = {
            "trader_id": 999999, "material_id": 888888, "variant": "reverse-url",
            "price_id": 900302, "updated_at": "2026-12-08T00:00:00+00:00",
        }
        foreign_pair_current = {
            "trader_id": 999999, "material_id": MATERIAL_ID, "variant": "reverse-pair",
            "price_id": 900006, "updated_at": "2026-12-08T00:00:00+00:00",
        }
        pair_to_foreign = {
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID, "variant": "reverse-foreign",
            "price_id": 900301, "updated_at": "2026-12-08T00:00:00+00:00",
        }
        pair_dangling = {
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID, "variant": "dangling-pair",
            "price_id": 987654, "updated_at": "2026-12-08T00:00:00+00:00",
        }
        foreign_dangling = {
            "trader_id": 999999, "material_id": 888888, "variant": "dangling-foreign",
            "price_id": 987653, "updated_at": "2026-12-08T00:00:00+00:00",
        }

        def add_rows(db):
            insert_price(db, 900301, 999999, 888888,
                         "https://synthetic.invalid/other", '{"snapshot_owner":"other"}')
            insert_price(db, 900302, 999999, 888888, api, '{"snapshot_owner":"other"}')
            for row in (foreign_url_current, foreign_pair_current, pair_to_foreign,
                        pair_dangling, foreign_dangling):
                insert_current(db, row["trader_id"], row["material_id"],
                               row["variant"], row["price_id"])
            insert_current(db, 999999, 888888, "reverse-nonscoped", 900301)

        with sample(before, change=add_rows) as db:
            actual = extractor.extract_projection(db, phase="before", schema_mode=FRESH)
        expected_currents = sort_currents([*before["currents"], foreign_url_current,
                                           foreign_pair_current, pair_to_foreign,
                                           pair_dangling])
        self.assertEqual(actual["currents"], expected_currents)
        self.assertEqual(actual["global_orphan_currents"],
                         sort_currents([pair_dangling, foreign_dangling]))

    def test_typed_reals_nulls_and_raw_integers_roundtrip(self):
        before, _, _ = make_fixture()
        precise = {
            "price": 0.1,
            "price_min": 1.0 / 3.0,
            "price_max": math.nextafter(62.0, math.inf),
            "confidence": 0.12345678901234568,
        }

        def update_rows(db):
            db.execute(
                "UPDATE prices SET price=?, price_min=?, price_max=?, confidence=?, "
                "published=-3, published_at=NULL, valid_from=NULL, valid_to=NULL WHERE id=900006",
                tuple(precise.values()))
            db.execute("UPDATE prices SET published=2 WHERE id=900007")

        with sample(before, change=update_rows) as db:
            actual = extractor.extract_projection(db, phase="before", schema_mode=FRESH)
        by_id = {row["id"]: row for row in actual["prices"]}
        for key, expected in precise.items():
            self.assertEqual(by_id[900006][key], expected)
            self.assertEqual(struct.pack(">d", by_id[900006][key]),
                             struct.pack(">d", expected))
        self.assertEqual(by_id[900006]["published"], -3)
        self.assertIsNone(by_id[900006]["published_at"])
        self.assertEqual(by_id[900007]["published"], 2)
        self.assertIsNone(by_id[900007]["price_min"])
        self.assertIsNone(by_id[900007]["confidence"])

    def test_acceptance_absence_and_article_owner_scope(self):
        before, _, _ = make_fixture()
        pair_owner = {
            "trader_id": TRADER_ID, "material_id": MATERIAL_ID,
            "source_url": "https://synthetic.invalid/pair", "owner": "other",
            "conditions": "synthetic conditions", "observed_at": "2026-12-08T00:00:00+00:00",
        }

        def change(db):
            db.execute("DELETE FROM trader_materials WHERE trader_id=? AND material_id=?",
                       (TRADER_ID, MATERIAL_ID))
            insert(db, "article_acceptance_owners", pair_owner)
            insert(db, "article_acceptance_owners", dict(
                pair_owner, trader_id=999999, material_id=888888,
                source_url="https://synthetic.invalid/foreign"))

        with sample(before, change=change) as db:
            actual = extractor.extract_projection(db, phase="before", schema_mode=FRESH)
        self.assertIsNone(actual["acceptance"])
        self.assertEqual(actual["article_owners_for_pair"], [pair_owner])

    def test_foreign_ledger_row_is_preserved_unparsed(self):
        _, after, _ = make_fixture()
        foreign = {
            "trader_id": 999, "material_id": 888,
            "observed_at": "2024-01-01T00:00:00+00:00", "published_at": "2024-01-01",
            "sludge_request": 0, "current_json": "foreign text, not parsed here",
        }
        after["ledger_rows"] = [foreign, *after["ledger_rows"]]
        with sample(after, LEGACY_INITIALIZED) as db:
            actual = extractor.extract_projection(
                db, phase="after", schema_mode=LEGACY_INITIALIZED)
        self.assertEqual(actual["ledger_rows"], after["ledger_rows"])
        self.assertEqual(actual["ledger_rows"][0]["current_json"],
                         "foreign text, not parsed here")


class RefusalTests(unittest.TestCase):
    def assert_code(self, code, call):
        with self.assertRaises(extractor.ProjectionError) as caught:
            call()
        self.assertEqual(str(caught.exception), code)

    def test_explicit_phase_mode_and_connection_arguments(self):
        before, _, _ = make_fixture()
        with sample(before) as db:
            self.assert_code(
                "connection_required",
                lambda: extractor.extract_projection(
                    object(), phase="before", schema_mode=FRESH))
            self.assert_code(
                "unsupported_phase",
                lambda: extractor.extract_projection(
                    db, phase=b"before", schema_mode=FRESH))
            self.assert_code(
                "unsupported_schema_mode",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode="legacy-v19-before "))
            self.assert_code(
                "unsupported_schema_mode",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=None))
        with sample(before, LEGACY_BEFORE) as db:
            self.assert_code(
                "after_requires_ledger",
                lambda: extractor.extract_projection(
                    db, phase="after", schema_mode=LEGACY_BEFORE))

    def test_legacy_and_fresh_schema_modes_are_not_interchangeable(self):
        before, _, _ = make_fixture()
        cases = (
            (LEGACY_BEFORE, LEGACY_INITIALIZED, "unsupported_schema"),
            (LEGACY_INITIALIZED, LEGACY_BEFORE, "unsupported_schema"),
            (LEGACY_BEFORE, FRESH, "unsupported_schema"),
            (FRESH, LEGACY_INITIALIZED, "unsupported_user_version"),
        )
        for sample_mode, schema_mode, code in cases:
            with self.subTest(sample_mode=sample_mode, schema_mode=schema_mode):
                with sample(before, sample_mode) as db:
                    self.assert_code(
                        code,
                        lambda db=db, schema_mode=schema_mode: extractor.extract_projection(
                            db, phase="before", schema_mode=schema_mode))

    def test_partial_vhm_initialization_is_rejected_in_both_legacy_modes(self):
        before, _, _ = make_fixture()
        ledger_only = VHM_DDL.split("CREATE INDEX", 1)[0]
        index_only = "CREATE INDEX" + VHM_DDL.split("CREATE INDEX", 1)[1]
        cases = (
            (LEGACY_INITIALIZED, LEGACY_INITIALIZED,
             "DROP TABLE vhm_hartmetall_snapshots"),
            (LEGACY_INITIALIZED, LEGACY_INITIALIZED,
             "DROP INDEX idx_prices_vhm_history_semantic_owner"),
            (LEGACY_BEFORE, LEGACY_BEFORE, ledger_only),
            (LEGACY_BEFORE, LEGACY_BEFORE, index_only),
        )
        for sample_mode, schema_mode, sql in cases:
            with self.subTest(sample_mode=sample_mode, sql=sql[:40]):
                with sample(before, sample_mode,
                            change=lambda db, sql=sql: db.executescript(sql)) as db:
                    self.assert_code(
                        "unsupported_schema",
                        lambda db=db, schema_mode=schema_mode: extractor.extract_projection(
                            db, phase="before", schema_mode=schema_mode))

    def test_schema_object_and_case_drift_are_rejected(self):
        before, _, _ = make_fixture()
        changes = (
            "ALTER TABLE prices ADD COLUMN synthetic_extra TEXT",
            "ALTER TABLE prices RENAME COLUMN notes TO note",
            "ALTER TABLE traders RENAME COLUMN slug TO synthetic_slug",
        )
        for change_sql in changes:
            with self.subTest(change=change_sql):
                with sample(before, change=lambda db, sql=change_sql: db.execute(sql)) as db:
                    self.assert_code(
                        "unsupported_schema",
                        lambda db=db: extractor.extract_projection(
                            db, phase="before", schema_mode=FRESH))
        with closing(sqlite3.connect(":memory:")) as db:
            db.executescript(
                "PRAGMA temp_store=MEMORY; PRAGMA trusted_schema=OFF;"
                + BASE_DDL.replace(
                    "CREATE TABLE IF NOT EXISTS prices",
                    "CREATE TABLE IF NOT EXISTS PRICES", 1) + VHM_DDL)
            db.commit()
            db.execute("PRAGMA query_only=ON")
            db.execute("BEGIN")
            self.assert_code(
                "unsupported_schema",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))

    def test_connection_transaction_and_conversion_refusals(self):
        before, _, _ = make_fixture()
        with closing(sqlite3.connect(":memory:")) as db:
            db.execute("PRAGMA temp_store=MEMORY")
            self.assert_code(
                "query_only_transaction_required",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))
            db.execute("PRAGMA query_only=ON")
            self.assert_code(
                "query_only_transaction_required",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))
            db.execute("BEGIN")
            db.execute("PRAGMA query_only=OFF")
            self.assert_code(
                "query_only_transaction_required",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))
            db.rollback()

        with tempfile.TemporaryDirectory() as directory:
            with closing(sqlite3.connect(Path(directory) / "fixture.db")) as db:
                db.execute("PRAGMA temp_store=MEMORY")
                db.execute("CREATE TABLE synthetic(value)")
                db.commit()
                db.execute("PRAGMA query_only=ON")
                db.execute("BEGIN")
                self.assert_code(
                    "memory_fixture_required",
                    lambda: extractor.extract_projection(
                        db, phase="before", schema_mode=FRESH))

        # An empty filename also reports an empty database_list path, but its
        # default journal is file-backed rather than the :memory: journal.
        with closing(sqlite3.connect("")) as db:
            db.execute("PRAGMA temp_store=MEMORY")
            db.execute("CREATE TABLE synthetic(value)")
            db.commit()
            db.execute("PRAGMA query_only=ON")
            db.execute("BEGIN")
            self.assert_code(
                "memory_fixture_required",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))

        changes = (
            ("triggers_present",
             lambda db: db.execute(
                 "CREATE TRIGGER synthetic_trigger AFTER INSERT ON prices "
                 "BEGIN SELECT 1; END")),
            ("temp_objects_present",
             lambda db: db.execute("CREATE TEMP TABLE synthetic_temp(value)")),
            ("memory_fixture_required",
             lambda db: db.execute("ATTACH DATABASE ':memory:' AS synthetic_aux")),
        )
        for code, change in changes:
            with self.subTest(code=code):
                with sample(before, change=change) as db:
                    self.assert_code(
                        code,
                        lambda db=db: extractor.extract_projection(
                            db, phase="before", schema_mode=FRESH))

        with sample(before) as db:
            db.row_factory = sqlite3.Row
            self.assert_code(
                "unsupported_conversion",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))
        with sample(before) as db:
            db.text_factory = lambda value: value.decode()
            self.assert_code(
                "unsupported_conversion",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))
        with sample(before) as db:
            db.execute("PRAGMA trusted_schema=ON")
            self.assert_code(
                "schema_settings",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))
        with sample(before) as db:
            db.execute("PRAGMA temp_store=FILE")
            self.assert_code(
                "memory_temp_required",
                lambda: extractor.extract_projection(
                    db, phase="before", schema_mode=FRESH))

    def test_unexpected_column_types_are_rejected(self):
        before, after, _ = make_fixture()
        cases = (
            (before, FRESH, "before",
             "UPDATE prices SET published=1.5 WHERE id=900006"),
            (before, FRESH, "before",
             "UPDATE prices SET trader_id='synthetic' WHERE id=900006"),
            (before, FRESH, "before",
             "UPDATE prices SET price='synthetic' WHERE id=900006"),
            (before, FRESH, "before",
             "UPDATE prices SET notes=X'00' WHERE id=900006"),
            (before, FRESH, "before",
             "UPDATE trader_materials SET accepts=1.5"),
            (after, LEGACY_INITIALIZED, "after",
             "UPDATE vhm_hartmetall_snapshots SET current_json=X'00'"),
        )
        for doc, mode, phase, sql in cases:
            with self.subTest(sql=sql):
                with sample(doc, mode, change=lambda db, sql=sql: db.execute(sql)) as db:
                    self.assert_code(
                        "unexpected_column_type",
                        lambda db=db, mode=mode, phase=phase: extractor.extract_projection(
                            db, phase=phase, schema_mode=mode))

    def test_row_and_text_limits_refuse_instead_of_truncating(self):
        before, _, _ = make_fixture()
        row_limit_sql = """
            WITH RECURSIVE seq(n) AS (
                SELECT 1 UNION ALL SELECT n + 1 FROM seq WHERE n < 4100)
            INSERT INTO prices (
                id, trader_id, material_id, variant, price, currency, unit,
                price_kind, price_min, price_max, confidence, source_type,
                published, source_url, observed_at, published_at, valid_from,
                valid_to, notes, extra_json, ingested_at)
            SELECT 1000000 + n, 10408, 1376, 'synthetic', 11.0, 'EUR', 'EUR/kg',
                   'exact', NULL, NULL, NULL, 'synthetic', 1,
                   'https://synthetic.invalid/other',
                   '2026-12-08T00:00:00+00:00', NULL, NULL, NULL, 'synthetic',
                   '{}', '2026-12-08T00:00:00+00:00'
            FROM seq
        """
        cases = (
            ("row_limit", row_limit_sql, None),
            ("text_limit", "UPDATE prices SET notes=? WHERE id=900006",
             ("x" * 1048577,)),
            ("text_limit",
             "UPDATE prices SET notes=? WHERE id IN "
             "(186370,186371,187744,187745,187746)", ("x" * 900000,)),
        )
        for code, sql, parameters in cases:
            with self.subTest(code=code, sql=sql[:40]):
                def change(db, sql=sql, parameters=parameters):
                    db.execute(sql, parameters or ())

                with sample(before, change=change) as db:
                    self.assert_code(
                        code,
                        lambda db=db: extractor.extract_projection(
                            db, phase="before", schema_mode=FRESH))


if __name__ == "__main__":
    unittest.main()
