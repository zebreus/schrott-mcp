"""Private seed-boot price history checks; all three databases are synthetic."""
import importlib.util
import sqlite3
import tempfile
import unittest
from contextlib import closing
from pathlib import Path


PROBE = Path(__file__).resolve().parents[3] / "scripts/probe_release.py"
spec = importlib.util.spec_from_file_location("history_probe", PROBE)
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)

# Independent fixture contract. Use an affinity-free confidence column to
# exercise distinct SQLite storage classes even when Python's values are equal.
COLUMNS = ("id", "trader_id", "material_id", "price", "currency", "unit", "price_min",
           "price_max", "confidence", "source_type", "published", "source_url", "observed_at",
           "published_at", "valid_from", "valid_to", "notes", "extra_json", "ingested_at",
           "variant", "price_kind")
ROW = (17, 7, 3, 160.0, "EUR", "EUR/t", None, None, 1, "website", 1, "fixture", "t0",
       None, None, None, "", "{}", "t0", "", "exact")
ROWS = (ROW, (31, *ROW[1:]))  # One row may no longer be current; both must be compared.


class PriceHistoryTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dbs = tuple(Path(tmp.name) / f"phase {i}#.db" for i in range(3))
        for i, db in enumerate(self.dbs):
            with closing(sqlite3.connect(db)) as c:
                c.execute("PRAGMA user_version=19")
                cols = COLUMNS if i == 0 else tuple(reversed(COLUMNS))
                c.execute("CREATE TABLE prices (" + ",".join(
                    "id INTEGER PRIMARY KEY" if name == "id" else name for name in cols) + ")")
                c.executemany("INSERT INTO prices (" + ",".join(COLUMNS) + ") VALUES ("
                              + ",".join("?" for _ in COLUMNS) + ")", ROWS if i == 1 else reversed(ROWS))
                c.commit()

    def compare(self):
        return probe.verify_price_history(*self.dbs)

    def test_equal_rows_despite_physical_column_and_insert_order(self):
        self.assertEqual(self.compare(), 2)

    def test_every_column_and_both_phases_are_checked(self):
        for phase in (1, 2):
            with closing(sqlite3.connect(self.dbs[phase])) as c:
                for name, old in zip(COLUMNS, ROW):
                    new = 29 if name == "id" else ("" if old is None else None)
                    with self.subTest(phase=phase, column=name):
                        c.execute(f"UPDATE prices SET {name}=? WHERE id=17", (new,))
                        c.commit()
                        with self.assertRaises(ValueError):
                            self.compare()
                        c.execute(f"UPDATE prices SET {name}=? WHERE id=?", (old, new if name == "id" else 17))
                        c.commit()

    def test_equal_numeric_values_with_different_storage_class_are_not_equal(self):
        with closing(sqlite3.connect(self.dbs[1])) as c:
            c.execute("UPDATE prices SET confidence=1.0 WHERE id=17")
            c.commit()
            self.assertEqual(c.execute("SELECT typeof(confidence) FROM prices WHERE id=17").fetchone(), ("real",))
        with self.assertRaises(ValueError):
            self.compare()

    def test_different_signs_of_stored_real_zero_are_not_equal(self):
        for db, value in zip(self.dbs, (0.0, -0.0, 0.0)):
            with closing(sqlite3.connect(db)) as c:
                c.execute("UPDATE prices SET confidence=? WHERE id=17", (value,))
                c.commit()
                stored, = c.execute("SELECT confidence FROM prices WHERE id=17").fetchone()
                self.assertEqual(value.hex(), stored.hex())
        with self.assertRaises(ValueError):
            self.compare()

    def test_first_boot_wal_is_part_of_the_snapshot(self):
        with closing(sqlite3.connect(self.dbs[1])) as c:
            self.assertEqual(c.execute("PRAGMA journal_mode=WAL").fetchone(), ("wal",))
            c.execute("PRAGMA wal_autocheckpoint=0")
            before = self.dbs[1].read_bytes()
            c.execute("UPDATE prices SET notes='private fixture' WHERE id=17")
            c.commit()
            self.assertEqual(self.dbs[1].read_bytes(), before)
            with self.assertRaisesRegex(ValueError, "first boot"):
                self.compare()

    def test_missing_and_additional_rows_at_eof(self):
        with closing(sqlite3.connect(self.dbs[2])) as c:
            c.execute("INSERT INTO prices(id) VALUES (42)")
            c.commit()
            with self.assertRaises(ValueError):
                self.compare()
            c.execute("DELETE FROM prices WHERE id IN (31,42)")
            c.commit()
            with self.assertRaises(ValueError):
                self.compare()

    def test_empty_aliased_missing_or_unreviewed_snapshots_fail_closed(self):
        with self.assertRaises(ValueError):
            probe.verify_price_history(self.dbs[0], self.dbs[1], self.dbs[0])
        missing = self.dbs[0].with_name("absent")
        with self.assertRaises(FileNotFoundError):
            probe.verify_price_history(missing, *self.dbs[1:])
        self.assertFalse(missing.exists())
        for db in self.dbs:
            with closing(sqlite3.connect(db)) as c:
                c.execute("DELETE FROM prices")
                c.commit()
        with self.assertRaises(ValueError):
            self.compare()

    def test_unreviewed_version_column_set_or_view_is_rejected(self):
        for ddl in ("PRAGMA user_version=18", "ALTER TABLE prices ADD COLUMN new_field",
                    "ALTER TABLE prices DROP COLUMN notes", "ALTER TABLE prices RENAME TO backing;"
                    " CREATE VIEW prices AS SELECT * FROM backing"):
            fresh = self.dbs[0].with_name("changed")
            with closing(sqlite3.connect(self.dbs[0])) as source, closing(sqlite3.connect(fresh)) as c:
                source.backup(c)
                c.executescript(ddl)
            with self.subTest(ddl=ddl), self.assertRaises(ValueError):
                probe.verify_price_history(self.dbs[0], fresh, self.dbs[2])
            fresh.unlink()


if __name__ == "__main__":
    unittest.main()
