"""Synthetic FTS catalog probes against the versioned SQLite DDL in Rust."""

from contextlib import closing, contextmanager
from pathlib import Path
import re
import sqlite3
import sys
import tempfile
import unittest
from unittest.mock import patch

from test_vhm_private_images import encoded, images, pins
from test_vhm_private_sqlite import (
    LEGACY_BEFORE, LEGACY_INITIALIZED, STORE, VHM_DDL, legacy_ddl, make_fixture,
    rust_schema, sample,
)

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
try:
    from scripts.release import vhm_private_fts as contract
finally:
    sys.path.pop(0)


# The positive catalog is built from versioned SQL, never the checker's pins
# or a copy of an observed database. Check stored SQL, not the pre-parse text.
FTS_DDL = "CREATE VIRTUAL" + rust_schema("traders").split("CREATE VIRTUAL", 1)[1]
TRIGGERS, = re.findall(r'const TRIGGERS: &str = "([^"]+)";',
                       (STORE / "traders.rs").read_text(encoding="utf-8"))
LEDGER = "vhm_hartmetall_snapshots"
INDEX = "idx_prices_vhm_history_semantic_owner"


@contextmanager
def catalog(*, phase="before", fts_ddl=FTS_DDL, change="", encoding="UTF-8", path=":memory:"):
    with closing(sqlite3.connect(path)) as db:
        db.executescript(f"PRAGMA main.encoding='{encoding}'; PRAGMA temp_store=MEMORY; "
                         "PRAGMA trusted_schema=OFF;" + legacy_ddl() + fts_ddl + TRIGGERS)
        if phase == "after":
            db.executescript(VHM_DDL)
        if change:
            db.executescript(change)
        db.execute("PRAGMA query_only=ON")
        db.execute("BEGIN")
        yield db


class FtsSchemaTests(unittest.TestCase):
    def assert_denied(self, db, code="unexpected_schema_objects", *, phase="before"):
        with self.assertRaisesRegex(contract.FtsSchemaError, f"^{code}$"):
            contract.check_synthetic_fts_schema(db, phase=phase)

    def test_exact_inventory_in_both_roles_reads_only_metadata(self):
        def metadata_only(action, arg1, arg2, database, origin):
            if action == sqlite3.SQLITE_SELECT:
                return sqlite3.SQLITE_OK
            if action == sqlite3.SQLITE_PRAGMA and arg2 is None:
                return sqlite3.SQLITE_OK
            if action == sqlite3.SQLITE_FUNCTION and arg2 == "length":
                return sqlite3.SQLITE_OK
            if (action == sqlite3.SQLITE_READ and database in ("main", "temp")
                    and arg1 in ("sqlite_schema", "sqlite_master", "sqlite_temp_master")
                    and origin is None):
                return sqlite3.SQLITE_OK
            return sqlite3.SQLITE_DENY

        for phase in ("before", "after"):
            with self.subTest(phase=phase), catalog(phase=phase) as db:
                db.set_authorizer(metadata_only)
                self.assertIsNone(contract.check_synthetic_fts_schema(db, phase=phase))
                self.assertTrue(db.in_transaction)
                self.assertEqual(db.execute("PRAGMA query_only").fetchone(), (1,))

    def test_every_trigger_is_required(self):
        for name in ("traders_ai", "traders_ad", "traders_au"):
            with self.subTest(name=name), catalog(change=f"DROP TRIGGER {name};") as db:
                self.assert_denied(db)

    def test_extra_triggers_on_traders_or_any_other_table_are_rejected(self):
        for phase in ("before", "after"):
            for table in ("traders", "materials"):
                sql = f"CREATE TRIGGER extra AFTER INSERT ON {table} BEGIN SELECT 1; END;"
                with self.subTest(phase=phase, table=table), catalog(phase=phase, change=sql) as db:
                    self.assert_denied(db, phase=phase)

    def test_trigger_name_is_not_enough(self):
        for replacement in (
            "CREATE TRIGGER traders_ai AFTER INSERT ON traders BEGIN SELECT 1; END;",
            "CREATE TRIGGER traders_ai AFTER INSERT ON materials BEGIN SELECT 1; END;",
            "CREATE TRIGGER Traders_Ai AFTER INSERT ON traders BEGIN SELECT 1; END;",
        ):
            with self.subTest(replacement=replacement), catalog(
                change="DROP TRIGGER traders_ai;" + replacement,
            ) as db:
                # Same cardinality as the allowed inventory, including the replacement.
                self.assertEqual(db.execute("SELECT count(*) FROM main.sqlite_schema "
                                            "WHERE type='trigger'").fetchone(), (3,))
                self.assert_denied(db)

    def test_trigger_sql_is_compared_without_normalizing_whitespace(self):
        with catalog() as db:
            ddl, = db.execute("SELECT sql FROM main.sqlite_schema WHERE name='traders_ai'").fetchone()
        replacement = ddl.replace("AFTER INSERT", "AFTER  INSERT")
        self.assertNotEqual(replacement, ddl)
        with catalog(change="DROP TRIGGER traders_ai;" + replacement + ";") as db:
            self.assertEqual(db.execute("SELECT sql FROM main.sqlite_schema "
                                        "WHERE name='traders_ai'").fetchone(), (replacement,))
            self.assert_denied(db)

    def test_fts_name_does_not_accept_a_regular_table_view_or_missing_object(self):
        for ddl in ("CREATE TABLE traders_fts(name, city, postcode);",
                    "CREATE VIEW traders_fts AS SELECT name, city, postcode FROM traders;", ""):
            with self.subTest(ddl=ddl), catalog(fts_ddl=ddl) as db:
                self.assert_denied(db)

    def test_fts_definition_pins_column_order_content_table_and_rowid(self):
        for old, new in (("name, city, postcode", "city, name, postcode"),
                         ("content='traders'", "content='materials'"),
                         ("content_rowid='id'", "content_rowid='rowid'")):
            ddl = FTS_DDL.replace(old, new)
            self.assertNotEqual(ddl, FTS_DDL)
            with self.subTest(replacement=new), catalog(fts_ddl=ddl) as db:
                self.assert_denied(db)

    def test_reserved_names_are_checked_even_for_other_object_types(self):
        # SQLite allows a table and trigger to share a name; case variants
        # must not escape the reserved-name selection, either.
        with catalog(change="CREATE TABLE Traders_Ai(x);") as db:
            self.assert_denied(db)

    def test_swapped_and_partial_ledger_roles_are_rejected(self):
        for actual, expected in (("before", "after"), ("after", "before")):
            with self.subTest(actual=actual, expected=expected), catalog(phase=actual) as db:
                self.assert_denied(db, phase=expected)
        for dropped in (f"TABLE {LEDGER}", f"INDEX {INDEX}"):
            for expected in ("before", "after"):
                with self.subTest(dropped=dropped, expected=expected), catalog(
                    phase="after", change=f"DROP {dropped};",
                ) as db:
                    self.assert_denied(db, phase=expected)

    def test_initialized_role_requires_exact_ledger_and_index_definitions(self):
        for change in (f"DROP TABLE {LEDGER}; CREATE VIEW {LEDGER} AS SELECT 1;",
                       f"DROP INDEX {INDEX}; CREATE INDEX {INDEX} ON prices(id);"):
            with self.subTest(change=change), catalog(phase="after", change=change) as db:
                self.assert_denied(db, phase="after")

    def test_temp_tables_and_triggers_are_not_allowed(self):
        for ddl in ("CREATE TEMP TABLE extras(id);", "CREATE TEMP TABLE traders_fts(id);",
                    "CREATE TEMP TRIGGER extra AFTER INSERT ON main.traders BEGIN SELECT 1; END;"):
            with self.subTest(ddl=ddl), catalog(change=ddl) as db:
                self.assert_denied(db, "temp_objects_present")

    def test_encoding_and_user_version_are_pinned(self):
        with catalog(encoding="UTF-16le") as db:
            self.assertEqual(db.execute("PRAGMA main.encoding").fetchone(), ("UTF-16le",))
            self.assert_denied(db, "utf8_required")
        for version in (18, 20):
            with self.subTest(version=version), catalog(change=f"PRAGMA main.user_version={version};") as db:
                self.assert_denied(db, "unsupported_user_version")

    def test_file_backed_and_attached_catalogs_are_out_of_scope(self):
        with tempfile.TemporaryDirectory(prefix="vhm-fts-test-", dir="/tmp/opencode") as directory:
            with catalog(path=Path(directory) / "fixture.db") as db:
                self.assert_denied(db, "memory_fixture_required")
        with catalog(change="ATTACH DATABASE ':memory:' AS extra;") as db:
            self.assert_denied(db, "memory_fixture_required")

    def test_caller_must_supply_a_query_only_transaction_and_default_conversion(self):
        with catalog() as db:
            db.execute("PRAGMA query_only=OFF")
            self.assertTrue(db.in_transaction)
            self.assert_denied(db, "query_only_transaction_required")
            db.execute("PRAGMA query_only=ON")
            db.rollback()
            self.assert_denied(db, "query_only_transaction_required")
        for attribute, factory in (("row_factory", sqlite3.Row), ("text_factory", bytes)):
            with self.subTest(attribute=attribute), catalog() as db:
                setattr(db, attribute, factory)
                self.assert_denied(db, "unsupported_conversion")

    def test_no_pragmas_are_changed_to_make_an_incompatible_fixture_pass(self):
        for setting, value, code in (("trusted_schema", "ON", "schema_settings"),
                                     ("writable_schema", "ON", "schema_settings"),
                                     ("temp_store", "FILE", "memory_temp_required")):
            with self.subTest(setting=setting), catalog(change=f"PRAGMA {setting}={value};") as db:
                self.assertEqual(db.execute(f"PRAGMA {setting}").fetchone(), (1,))
                self.assert_denied(db, code)
                self.assertEqual(db.execute(f"PRAGMA {setting}").fetchone(), (1,))

    def test_unavailable_catalog_and_unsupported_inputs_fail_closed(self):
        self.assert_denied(None, "connection_required")
        with catalog() as db:
            self.assert_denied(db, "unsupported_phase", phase="rust-fresh")
            self.assert_denied(db, "unsupported_phase", phase=None)
        self.assert_denied(db, "sqlite_schema_check_failed")

    def test_sql_beyond_the_return_bound_is_not_hashed_as_a_partial_value(self):
        with catalog() as db, patch.object(contract, "_MAX_DDL_BYTES", 1):
            self.assert_denied(db)

    def test_projection_and_image_verifiers_still_refuse_the_pinned_triggers(self):
        def add_fts(db):
            db.executescript(FTS_DDL + TRIGGERS)

        before, after, expected = make_fixture()
        with sample(before, LEGACY_BEFORE) as db:
            clean_before = db.serialize()
        with sample(before, LEGACY_BEFORE, change=add_fts) as old, sample(
            after, LEGACY_INITIALIZED, change=add_fts,
        ) as new:
            for db, phase, mode in ((old, "before", LEGACY_BEFORE), (new, "after", LEGACY_INITIALIZED)):
                with self.subTest(phase=phase):
                    self.assertIsNone(contract.check_synthetic_fts_schema(db, phase=phase))
                    with self.assertRaisesRegex(images.adapter.ProjectionError, "^triggers_present$"):
                        images.adapter.extract_projection(db, phase=phase, schema_mode=mode)
            fts_before, fts_after = old.serialize(), new.serialize()
        for before_raw in (fts_before, clean_before):
            args = before_raw, fts_after, encoded(expected)
            with self.assertRaisesRegex(images.ImageError, "^triggers_present$"):
                images.verify_legacy_images(*args, **pins(*args))
