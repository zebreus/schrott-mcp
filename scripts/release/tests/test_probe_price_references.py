"""Private seed-boot checks on synthetic v19 price pointers and acceptance rows."""
import importlib.util
import sqlite3
import tempfile
import unittest
from contextlib import closing, contextmanager
from pathlib import Path
from unittest.mock import patch


PROBE = Path(__file__).resolve().parents[3] / "scripts/probe_release.py"
spec = importlib.util.spec_from_file_location("reference_probe", PROBE)
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)

# Independent v19 DDL. There are deliberately no parent tables to join against.
SCHEMA = {
    "current_prices": (
        "trader_id INTEGER NOT NULL", "material_id INTEGER NOT NULL",
        "variant TEXT NOT NULL DEFAULT ''", "price_id INTEGER NOT NULL REFERENCES prices(id)",
        "updated_at TEXT NOT NULL", "PRIMARY KEY (trader_id, material_id, variant)",
    ),
    "trader_materials": (
        "trader_id INTEGER NOT NULL REFERENCES traders(id)",
        "material_id INTEGER NOT NULL REFERENCES materials(id)",
        "accepts INTEGER NOT NULL DEFAULT 1", "conditions TEXT NOT NULL DEFAULT ''",
        "valid_from TEXT", "valid_to TEXT", "observed_at TEXT NOT NULL",
        "updated_at TEXT NOT NULL", "PRIMARY KEY (trader_id, material_id)",
    ),
}
ROWS = {
    "current_prices": ((7, 3, "", 17, "t0"), (7, 3, "Z", 31, "t1"), (7, 3, "a", 42, "t2")),
    "trader_materials": ((7, 3, 1, "", None, "", "t0", "t1"),
                         (8, 4, 0, "ab 2 kg", "t1", None, "t1", "t2")),
}


def snapshot(path, *, reverse_columns=False, reverse_rows=False, ddl_change=None):
    with closing(sqlite3.connect(path)) as c:
        c.execute("PRAGMA foreign_keys=OFF")
        c.execute("PRAGMA user_version=19")
        for table, definition in SCHEMA.items():
            *columns, primary = definition
            names = ",".join(column.split()[0] for column in columns)
            if reverse_columns:
                columns.reverse()
            ddl = f"CREATE TABLE {table} ({','.join(columns)}, {primary})"
            c.execute(ddl.replace(*ddl_change) if ddl_change else ddl)
            marks = ",".join("?" for _ in columns)
            rows = ROWS[table]
            c.executemany(f"INSERT INTO {table} ({names}) VALUES ({marks})",
                          reversed(rows) if reverse_rows else rows)
        c.commit()


def restore_declaration(c, table, raw, declared):
    """Restore v19 metadata without coercing or deduplicating synthetic fixture rows."""
    c.execute("PRAGMA writable_schema=ON")
    c.execute("UPDATE sqlite_schema SET sql=replace(sql,?,?) WHERE name=?", (raw, declared, table))
    c.execute("PRAGMA writable_schema=RESET")
    c.commit()


class PriceReferenceTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dbs = tuple(Path(tmp.name) / f"phase {i}#.db" for i in range(3))
        for i, db in enumerate(self.dbs):
            snapshot(db, reverse_columns=i == 1, reverse_rows=i == 2)

    def test_equal_rows_despite_physical_column_and_insert_order(self):
        self.assertEqual(probe.verify_price_references(*self.dbs),
                         {"current_prices": 3, "trader_materials": 2})

    def test_counts_include_the_empty_variant_and_negative_acceptance(self):
        for db in self.dbs:
            with closing(sqlite3.connect(db)) as c:
                c.execute("DELETE FROM current_prices WHERE variant<>''")
                c.execute("DELETE FROM trader_materials WHERE accepts=1")
                c.commit()
        self.assertEqual(probe.verify_price_references(*self.dbs),
                         {"current_prices": 1, "trader_materials": 1})

    def test_variant_order_is_binary_even_with_a_different_default_collation(self):
        first = self.dbs[1].with_name("nocase.db")
        snapshot(first, ddl_change=("variant TEXT", "variant TEXT COLLATE NOCASE"))
        # NOCASE sorts 'a' before 'Z', unlike the other two databases.
        self.assertEqual(probe.verify_price_references(self.dbs[0], first, self.dbs[2]),
                         {"current_prices": 3, "trader_materials": 2})

    def test_variant_order_is_independent_of_database_encoding(self):
        for db, encoding in zip(self.dbs, ('UTF-8', 'UTF-16le', 'UTF-16be')):
            db.unlink()  # Recreate this synthetic fixture with its chosen file encoding.
            with closing(sqlite3.connect(db)) as c:
                c.execute(f"PRAGMA encoding='{encoding}'")
                c.execute('CREATE TABLE encoding_fixture(x)')
            snapshot(db)
            with closing(sqlite3.connect(db)) as c:
                self.assertEqual(c.execute('PRAGMA encoding').fetchone()[0].lower(), encoding.lower())
                c.execute("UPDATE current_prices SET variant='Ā' WHERE variant='a'")
                c.commit()
        self.assertEqual(probe.verify_price_references(*self.dbs),
                         {"current_prices": 3, "trader_materials": 2})

    def test_reads_table_rows_even_when_covering_indexes_are_available(self):
        for path in self.dbs:
            with closing(sqlite3.connect(path)) as c:
                c.execute("CREATE INDEX cover_pointer ON current_prices"
                          "(trader_id, material_id, variant, price_id, updated_at)")
                c.execute("CREATE INDEX cover_acceptance ON trader_materials"
                          "(trader_id, material_id, accepts, conditions, valid_from, valid_to, observed_at, updated_at)")
        open_snapshots = probe.private_snapshots
        plans = []

        @contextmanager
        def traced(*paths):
            with open_snapshots(*paths) as snapshots:
                traces = []
                for _, conn in snapshots:
                    sql = []
                    conn.set_trace_callback(sql.append)
                    traces.append((conn, sql))
                yield snapshots
                for conn, sql in traces:
                    conn.set_trace_callback(None)
                    for query in sql:
                        if query.startswith("SELECT "):
                            plans.append([row[3] for row in conn.execute("EXPLAIN QUERY PLAN " + query)])

        with patch.object(probe, "private_snapshots", traced):
            self.assertEqual(probe.verify_price_references(*self.dbs),
                             {"current_prices": 3, "trader_materials": 2})
        self.assertEqual(len(plans), 6)
        for plan in plans:
            self.assertFalse(any("INDEX" in step for step in plan), plan)

    def test_requires_three_distinct_existing_files(self):
        source, first, second = self.dbs
        alias = first.with_name("alias.db")
        alias.hardlink_to(first)
        with self.assertRaisesRegex(ValueError, "second boot"):
            probe.verify_price_references(source, first, alias)
        missing = source.with_name("absent.db")
        with self.assertRaises(FileNotFoundError):
            probe.verify_price_references(missing, first, second)
        self.assertFalse(missing.exists())

    def assert_boot_change_rejected(self, table, sql, params=(), affected=1):
        with tempfile.TemporaryDirectory() as tmp:
            changed = Path(tmp) / "changed.db"
            snapshot(changed)
            with closing(sqlite3.connect(changed)) as c:
                c.execute("PRAGMA foreign_keys=OFF")
                self.assertEqual(c.execute(sql, params).rowcount, affected)
                c.commit()
            source, first, second = self.dbs
            with self.assertRaisesRegex(ValueError, f"first boot: .*{table}"):
                probe.verify_price_references(source, changed, second)
            with self.assertRaisesRegex(ValueError, f"second boot: .*{table}"):
                probe.verify_price_references(source, first, changed)

    def test_every_column_including_keys_and_both_boots_is_checked(self):
        for table, target, changes in (
                ("current_prices", "price_id=17", {
                    "trader_id": 9, "material_id": 5, "variant": " ", "price_id": 21, "updated_at": "t3"}),
                ("trader_materials", "trader_id=7", {
                    "trader_id": 9, "material_id": 5, "accepts": 0, "conditions": "ab 1 kg",
                    "valid_from": "", "valid_to": None, "observed_at": "t3", "updated_at": "t4"})):
            for name, value in changes.items():
                with self.subTest(table=table, column=name):
                    self.assert_boot_change_rejected(
                        table, f"UPDATE {table} SET {name}=? WHERE {target}", (value,))

    def test_insert_or_delete_at_end_of_either_table(self):
        for table, last, extra in (
                ("current_prices", "variant='a'", "9,5,'',50,'t3'"),
                ("trader_materials", "trader_id=8", "9,5,1,'',NULL,NULL,'t2','t3'")):
            with self.subTest(table=table, change="insert"):
                self.assert_boot_change_rejected(table, f"INSERT INTO {table} VALUES ({extra})")
            with self.subTest(table=table, change="delete"):
                self.assert_boot_change_rejected(table, f"DELETE FROM {table} WHERE {last}")

    def test_swapping_pointers_between_variants_preserves_counts_but_fails(self):
        self.assert_boot_change_rejected(
            "current_prices", "UPDATE current_prices SET price_id=CASE price_id WHEN 17 THEN 31 ELSE 17 END "
                              "WHERE price_id IN (17,31)", affected=2)

    def test_numeric_storage_class_and_real_zero_sign_survive_comparison(self):
        for table, field in (("current_prices", "price_id"), ("trader_materials", "accepts")):
            for old, new in ((1, 1.0), (0.0, -0.0)):
                with self.subTest(table=table, value=new), tempfile.TemporaryDirectory() as tmp:
                    paths = [Path(tmp) / f"{i}.db" for i in range(4)]
                    for db, value in zip(paths, (old, old, old, new)):
                        # INTEGER affinity would coerce these REALs to integers. Restore the
                        # v19 declaration after writing, without rewriting the synthetic rows.
                        declared, raw = f"{field} INTEGER", f"{field} BLOB"
                        snapshot(db, ddl_change=(declared, raw))
                        with closing(sqlite3.connect(db)) as c:
                            c.execute("PRAGMA foreign_keys=OFF")
                            c.execute(f"UPDATE {table} SET {field}=?", (value,))
                            restore_declaration(c, table, raw, declared)
                            stored, = c.execute(f"SELECT {field} FROM {table}").fetchone()
                            self.assertEqual(repr(stored), repr(value))
                    self.assertEqual(probe.verify_price_references(*paths[:3]),
                                     {"current_prices": 3, "trader_materials": 2})
                    with self.assertRaisesRegex(ValueError, f"first boot: .*{table}"):
                        probe.verify_price_references(paths[0], paths[3], paths[2])
                    with self.assertRaisesRegex(ValueError, f"second boot: .*{table}"):
                        probe.verify_price_references(paths[0], paths[1], paths[3])

    def test_second_boot_cannot_mask_a_wal_only_first_boot_change(self):
        for table in SCHEMA:
            with self.subTest(table=table), tempfile.TemporaryDirectory() as tmp:
                first = Path(tmp) / "first #1.db"
                snapshot(first)
                with closing(sqlite3.connect(first)) as c:
                    self.assertEqual(c.execute("PRAGMA journal_mode=WAL").fetchone(), ("wal",))
                    c.execute("PRAGMA wal_autocheckpoint=0")
                    before = first.read_bytes()
                    c.execute(f"UPDATE {table} SET updated_at='first boot only'")
                    c.commit()
                    self.assertEqual(first.read_bytes(), before)
                    self.assertGreater(Path(str(first) + "-wal").stat().st_size, 0)
                    with self.assertRaisesRegex(ValueError, f"first boot: .*{table}"):
                        probe.verify_price_references(self.dbs[0], first, self.dbs[2])

    def assert_invalid_in_any_phase(self, changed):
        for i, phase in enumerate(("source", "first boot", "second boot")):
            paths = list(self.dbs)
            paths[i] = changed
            with self.subTest(phase=phase), self.assertRaisesRegex(ValueError, phase):
                probe.verify_price_references(*paths)

    def assert_sql_rejected(self, sql):
        with self.subTest(sql=sql), tempfile.TemporaryDirectory() as tmp:
            changed = Path(tmp) / "changed.db"
            snapshot(changed)
            with closing(sqlite3.connect(changed)) as c:
                c.execute("PRAGMA foreign_keys=OFF")
                c.executescript(sql)
            self.assert_invalid_in_any_phase(changed)

    def test_only_user_version_19_is_supported(self):
        self.assert_sql_rejected("PRAGMA user_version=18")

    def test_missing_table_or_view_cannot_stand_in_for_a_main_table(self):
        for table in SCHEMA:
            self.assert_sql_rejected(f"ALTER TABLE {table} RENAME TO backing; "
                                     f"CREATE VIEW {table} AS SELECT * FROM backing")
            self.assert_sql_rejected(f"DROP TABLE {table}")

    def test_requires_the_reviewed_rowid_tables(self):
        for table, definition in SCHEMA.items():
            with self.subTest(table=table), tempfile.TemporaryDirectory() as tmp:
                changed = Path(tmp) / "keyed.db"
                end = definition[-1] + ")"
                snapshot(changed, ddl_change=(end, end + " WITHOUT ROWID"))
                self.assert_invalid_in_any_phase(changed)

    def test_missing_extra_or_generated_columns_are_rejected(self):
        for table in SCHEMA:
            self.assert_sql_rejected(f"ALTER TABLE {table} ADD COLUMN extra TEXT")
            self.assert_sql_rejected(f"ALTER TABLE {table} ADD COLUMN extra AS (updated_at)")
            self.assert_sql_rejected(f"ALTER TABLE {table} DROP COLUMN updated_at")
        self.assert_sql_rejected("ALTER TABLE trader_materials DROP COLUMN updated_at; "
                                 "ALTER TABLE trader_materials ADD COLUMN updated_at TEXT NOT NULL "
                                 "AS (CASE WHEN trader_id=7 THEN 't1' ELSE 't2' END)")

    def test_primary_key_positions_declared_types_and_nullability_must_match_v19(self):
        for change in (
                ("(trader_id, material_id, variant)", "(material_id, trader_id, variant)"),
                ("(trader_id, material_id)", "(material_id, trader_id)"),
                ("PRIMARY KEY", "UNIQUE"),
                ("price_id INTEGER", "price_id INT"), ("accepts INTEGER", "accepts INT"),
                ("variant TEXT NOT NULL", "variant TEXT"), ("conditions TEXT NOT NULL", "conditions TEXT"),
                ("valid_to TEXT", "valid_to BLOB")):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as tmp:
                changed = Path(tmp) / "changed.db"
                snapshot(changed, ddl_change=change)
                self.assert_invalid_in_any_phase(changed)

    def test_a_declared_key_must_store_integer_ids_and_text_variants(self):
        for table in SCHEMA:
            self.assert_sql_rejected(f"UPDATE {table} SET trader_id='not an ID'")
            self.assert_sql_rejected(f"UPDATE {table} SET material_id=3.5")
        for db in self.dbs:
            with closing(sqlite3.connect(db)) as c:
                c.execute("UPDATE current_prices SET variant=x'61' WHERE price_id=42")
                c.commit()
        with self.assertRaisesRegex(ValueError, "source: invalid or duplicate current_prices key"):
            probe.verify_price_references(*self.dbs)

    def test_matching_duplicate_keys_despite_v19_declarations_are_rejected(self):
        for table, assignment in (("current_prices", "variant=''"),
                                  ("trader_materials", "trader_id=7, material_id=3")):
            with self.subTest(table=table), tempfile.TemporaryDirectory() as tmp:
                paths = [Path(tmp) / f"{i}.db" for i in range(3)]
                primary = SCHEMA[table][-1]
                extended = primary[:-1] + ", updated_at)"
                for db in paths:
                    snapshot(db, ddl_change=(primary, extended))
                    with closing(sqlite3.connect(db)) as c:
                        c.execute("PRAGMA foreign_keys=OFF")
                        c.execute(f"UPDATE {table} SET {assignment}")
                        restore_declaration(c, table, extended, primary)
                with self.assertRaisesRegex(ValueError, f"source: .*duplicate.*{table}"):
                    probe.verify_price_references(*paths)

    def test_an_empty_table_even_in_all_snapshots_is_not_evidence(self):
        for table in SCHEMA:
            self.assert_sql_rejected(f"DELETE FROM {table}")
            with self.subTest(table=table), tempfile.TemporaryDirectory() as tmp:
                paths = [Path(tmp) / f"{i}.db" for i in range(3)]
                for db in paths:
                    snapshot(db)
                    with closing(sqlite3.connect(db)) as c:
                        c.execute(f"DELETE FROM {table}")
                        c.commit()
                with self.assertRaisesRegex(ValueError, f"source: .*{table}"):
                    probe.verify_price_references(*paths)


if __name__ == "__main__":
    unittest.main()
