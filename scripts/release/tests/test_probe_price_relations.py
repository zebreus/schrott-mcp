"""Relation checks on private synthetic v19 snapshots, never production databases.

These tests deliberately do not replace the separate schema, storage-class,
non-empty-table or raw-delta checks. Each snapshot is checked on its own.
"""

import importlib.util
import shutil
import sqlite3
import tempfile
import unittest
from contextlib import closing, contextmanager
from pathlib import Path


PROBE = Path(__file__).resolve().parents[3] / "scripts/probe_release.py"
spec = importlib.util.spec_from_file_location("relations_probe", PROBE)
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)

PHASES = ("source", "first boot", "second boot")
STAMP = "2026-12-20T12:00:00+00:00"

# Independent v19 DDL with the application's actual parent and price columns.
# Variant collation is normally BINARY; individual tests also exercise NOCASE.
SCHEMA = """
CREATE TABLE traders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    trader_type TEXT NOT NULL DEFAULT 'sonstige',
    description TEXT NOT NULL DEFAULT '',
    street TEXT NOT NULL DEFAULT '',
    postcode TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL DEFAULT '',
    country TEXT NOT NULL DEFAULT 'DE',
    lat REAL,
    lon REAL,
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    website TEXT NOT NULL DEFAULT '',
    website_status TEXT NOT NULL DEFAULT 'unbekannt',
    website_checked_at TEXT NOT NULL DEFAULT '',
    opening_hours TEXT NOT NULL DEFAULT '',
    dropoff_json TEXT NOT NULL DEFAULT '{}',
    pickup_json TEXT NOT NULL DEFAULT '{}',
    min_quantity_kg REAL,
    max_quantity_kg REAL,
    certifications TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'aktiv',
    notes TEXT NOT NULL DEFAULT '',
    extra_json TEXT NOT NULL DEFAULT '{}',
    first_seen_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE materials (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    name_de TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'sonstige',
    unit TEXT NOT NULL DEFAULT 'EUR/kg',
    description TEXT NOT NULL DEFAULT '',
    extra_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL
);
CREATE TABLE prices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    trader_id INTEGER NOT NULL REFERENCES traders(id),
    material_id INTEGER NOT NULL REFERENCES materials(id),
    variant TEXT __PRICE_COLLATION__ NOT NULL DEFAULT '',
    price REAL NOT NULL,
    currency TEXT NOT NULL DEFAULT 'EUR',
    unit TEXT NOT NULL DEFAULT 'EUR/kg',
    price_kind TEXT NOT NULL DEFAULT 'exact',
    price_min REAL,
    price_max REAL,
    confidence REAL,
    source_type TEXT NOT NULL DEFAULT 'unbekannt',
    published INTEGER NOT NULL DEFAULT 0,
    source_url TEXT NOT NULL DEFAULT '',
    observed_at TEXT NOT NULL,
    published_at TEXT,
    valid_from TEXT,
    valid_to TEXT,
    notes TEXT NOT NULL DEFAULT '',
    extra_json TEXT NOT NULL DEFAULT '{}',
    ingested_at TEXT NOT NULL
);
CREATE INDEX idx_prices_material_time ON prices(material_id, observed_at);
CREATE INDEX idx_prices_trader_time ON prices(trader_id, observed_at);
CREATE INDEX idx_prices_trader_material_time ON prices(trader_id, material_id, observed_at);
CREATE INDEX idx_prices_trader_material_variant ON prices(trader_id, material_id, variant);
CREATE TABLE current_prices (
    trader_id INTEGER NOT NULL,
    material_id INTEGER NOT NULL,
    variant TEXT __CURRENT_COLLATION__ NOT NULL DEFAULT '',
    price_id INTEGER NOT NULL REFERENCES prices(id),
    updated_at TEXT NOT NULL,
    PRIMARY KEY (trader_id, material_id, variant)
);
CREATE INDEX idx_current_prices_price_id ON current_prices(price_id);
CREATE TABLE trader_materials (
    trader_id INTEGER NOT NULL REFERENCES traders(id),
    material_id INTEGER NOT NULL REFERENCES materials(id),
    accepts INTEGER NOT NULL DEFAULT 1,
    conditions TEXT NOT NULL DEFAULT '',
    valid_from TEXT,
    valid_to TEXT,
    observed_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (trader_id, material_id)
);
CREATE INDEX idx_trader_materials_material ON trader_materials(material_id);
"""

# 18 and 70 are history without a current pointer. 42 has a current pointer
# without an acceptance row; 70 has an acceptance row without a current pointer.
# Negative acceptance (7, 4) still needs valid parent IDs.
PRICES = (
    (17, 7, 3, "", 6.10, "2026-12-19T10:00:00+00:00"),
    (18, 7, 3, "", 5.95, "2026-12-18T10:00:00+00:00"),
    (31, 7, 3, "80-98%", 6.30, STAMP),
    (42, 8, 3, "", 6.00, STAMP),
    (44, 7, 4, "", 0.18, STAMP),
    (57, 7, 3, "Große Teile", 6.40, STAMP),
    (70, 8, 4, "Altschrott", 0.15, STAMP),
)
POINTERS = (
    (7, 3, "", 17),
    (7, 3, "80-98%", 31),
    (8, 3, "", 42),
    (7, 4, "", 44),
    (7, 3, "Große Teile", 57),
)
ACCEPTANCES = (
    (7, 3, 1, "ab 2 kg"),
    (7, 4, 0, "keine Annahme"),
    (8, 4, 1, ""),
)
COUNTS = {"prices": 7, "trader_materials": 3, "current_prices": 5}
EXPECTED = {phase: dict(COUNTS) for phase in PHASES}


def snapshot(path, *, price_nocase=False, current_nocase=False):
    ddl = SCHEMA.replace("__PRICE_COLLATION__", "COLLATE NOCASE" if price_nocase else "")
    ddl = ddl.replace("__CURRENT_COLLATION__", "COLLATE NOCASE" if current_nocase else "")
    with closing(sqlite3.connect(path)) as db:
        db.execute("PRAGMA foreign_keys=ON")
        db.executescript(ddl)
        db.execute("PRAGMA user_version=19")
        db.executemany("INSERT INTO traders(id, slug, name, first_seen_at, updated_at) VALUES (?,?,?,?,?)", (
            (7, "fixture-hafen", "Metallhandel Hafen", STAMP, STAMP),
            (8, "fixture-mitte", "Schrottplatz Mitte", STAMP, STAMP),
            (9, "fixture-nord", "Recycling Nord", STAMP, STAMP),
        ))
        db.executemany("INSERT INTO materials(id, slug, name_de, category, updated_at) VALUES (?,?,?,?,?)", (
            (3, "fixture-kupfer", "Kupfer", "nichteisen", STAMP),
            (4, "fixture-stahl", "Stahl", "eisen", STAMP),
            (5, "fixture-messing", "Messing", "nichteisen", STAMP),
        ))
        db.executemany("INSERT INTO prices(id, trader_id, material_id, variant, price, observed_at, ingested_at) "
                       "VALUES (?,?,?,?,?,?,?)", ((*row, STAMP) for row in PRICES))
        db.executemany("INSERT INTO current_prices(trader_id, material_id, variant, price_id, updated_at) "
                       "VALUES (?,?,?,?,?)", ((*row, STAMP) for row in POINTERS))
        db.executemany("INSERT INTO trader_materials(trader_id, material_id, accepts, conditions, "
                       "observed_at, updated_at) VALUES (?,?,?,?,?,?)",
                       ((*row, STAMP, STAMP) for row in ACCEPTANCES))
        db.commit()
        if db.execute("PRAGMA foreign_key_check").fetchall():
            raise AssertionError("the baseline fixture must have valid declared foreign keys")


def execute(path, sql, args=(), *, affected=1):
    with closing(sqlite3.connect(path)) as db:
        # Permit orphan fixtures without modifying the schema or disabling checks in the probe.
        db.execute("PRAGMA foreign_keys=OFF")
        changed = db.execute(sql, args).rowcount
        if changed != affected:
            raise AssertionError(f"fixture mutation affected {changed}, expected {affected}: {sql}")
        db.commit()


class PriceRelationTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.paths = self.make_snapshots(self.root)

    def make_snapshots(self, root, **kwargs):
        paths = tuple(root / f"phase #{index}.db" for index in range(3))
        for path in paths:
            snapshot(path, **kwargs)
        return paths

    @contextmanager
    def mutated(self, indices, sql, args=(), *, paths=None, affected=1):
        paths = list(self.paths if paths is None else paths)
        with tempfile.TemporaryDirectory(dir=self.root) as directory:
            for index in indices:
                changed = Path(directory) / f"changed #{index}.db"
                shutil.copyfile(paths[index], changed)
                execute(changed, sql, args, affected=affected)
                paths[index] = changed
            yield tuple(paths)

    def assert_rejected_in_each_phase_and_when_unchanged(self, sql, args=(), *, paths=None, affected=1):
        # Source-only, transient first boot, second-boot-only, and the same
        # defect in every snapshot. A delta comparison alone misses the last.
        for indices in ((0,), (1,), (2,), (0, 1, 2)):
            phases = tuple(PHASES[index] for index in indices)
            with self.subTest(phases=phases), self.mutated(indices, sql, args, paths=paths,
                                                          affected=affected) as changed:
                with self.assertRaises(ValueError):
                    probe.verify_price_relations(*changed)

    def test_valid_multivariant_and_unpointed_history_counts(self):
        self.assertEqual(probe.verify_price_relations(*self.paths), EXPECTED)

    def test_counts_are_per_phase_and_valid_relations_need_not_have_raw_row_equality(self):
        # This API is a relationship check. The mandatory raw-delta checks are
        # separate and may reject such otherwise internally consistent snapshots.
        execute(self.paths[1], "DELETE FROM prices WHERE id=70")
        execute(self.paths[1], "DELETE FROM trader_materials WHERE trader_id=8 AND material_id=4")
        execute(self.paths[1], "DELETE FROM current_prices WHERE price_id=44")
        execute(self.paths[2], "INSERT INTO prices(id,trader_id,material_id,variant,price,observed_at,ingested_at) "
                               "VALUES (80,9,5,'Späne',3.20,?,?)", (STAMP, STAMP))
        execute(self.paths[2], "INSERT INTO trader_materials(trader_id,material_id,accepts,conditions,"
                               "observed_at,updated_at) VALUES (9,5,1,'',?,?)", (STAMP, STAMP))
        execute(self.paths[2], "INSERT INTO current_prices VALUES (9,5,'Späne',80,?)", (STAMP,))
        self.assertEqual(probe.verify_price_relations(*self.paths), {
            "source": {"prices": 7, "trader_materials": 3, "current_prices": 5},
            "first boot": {"prices": 6, "trader_materials": 2, "current_prices": 4},
            "second boot": {"prices": 8, "trader_materials": 4, "current_prices": 6},
        })

    def test_current_pointer_may_refer_to_an_older_matching_observation(self):
        # Freshness/newest-price selection is not part of this relation contract.
        for path in self.paths:
            execute(path, "UPDATE current_prices SET price_id=18 WHERE price_id=17")
        self.assertEqual(probe.verify_price_relations(*self.paths), EXPECTED)

    def test_every_price_including_unpointed_history_requires_both_parents(self):
        for column in ("trader_id", "material_id"):
            for price_id in (17, 70):
                with self.subTest(column=column, price_id=price_id):
                    # No ID 999 exists. The independent historical row 70 has
                    # no current pointer, so a scan starting there misses it.
                    self.assert_rejected_in_each_phase_and_when_unchanged(
                        f"UPDATE prices SET {column}=999 WHERE id=?", (price_id,))

    def test_acceptance_requires_both_parents_whether_it_says_yes_or_no(self):
        for trader_id, material_id, accepts in ((7, 4, 0), (8, 4, 1)):
            for column in ("trader_id", "material_id"):
                with self.subTest(column=column, accepts=accepts):
                    self.assert_rejected_in_each_phase_and_when_unchanged(
                        f"UPDATE trader_materials SET {column}=999 WHERE trader_id=? AND material_id=?",
                        (trader_id, material_id))

    def test_current_price_id_must_exist_even_if_another_price_has_the_same_key(self):
        # Price 18 still has this exact trader/material/variant, but ID 999 does not exist.
        self.assert_rejected_in_each_phase_and_when_unchanged(
            "UPDATE current_prices SET price_id=999 WHERE price_id=17")

    def test_current_pointer_must_match_each_key_field_of_the_referenced_price(self):
        # Each wrong target exists, has valid parents, and differs in exactly
        # one of trader, material, variant (respectively).
        for target in (42, 44, 31):
            with self.subTest(target=target):
                self.assert_rejected_in_each_phase_and_when_unchanged(
                    "UPDATE current_prices SET price_id=? WHERE price_id=17", (target,))

    def test_mismatch_is_also_detected_if_the_price_row_changes(self):
        for field, value in (("trader_id", 8), ("material_id", 4), ("variant", "andere Sorte")):
            with self.subTest(field=field):
                self.assert_rejected_in_each_phase_and_when_unchanged(
                    f"UPDATE prices SET {field}=? WHERE id=17", (value,))

    def test_swapping_existing_variant_pointers_does_not_pass_on_counts_or_existence(self):
        self.assert_rejected_in_each_phase_and_when_unchanged(
            "UPDATE current_prices SET price_id=CASE price_id WHEN 17 THEN 31 ELSE 17 END "
            "WHERE price_id IN (17,31)", affected=2)

    def test_variants_are_exact_unicode_text_not_casefolded_normalized_or_trimmed(self):
        for variant in ("große Teile", "Grosse Teile", "Gro\u0308ße Teile", "Große Teile "):
            with self.subTest(variant=variant):
                self.assert_rejected_in_each_phase_and_when_unchanged(
                    "UPDATE prices SET variant=? WHERE id=57", (variant,))

    def test_nocase_on_either_variant_column_cannot_hide_a_mismatch(self):
        for price_nocase, current_nocase in ((True, False), (False, True), (True, True)):
            with self.subTest(price_nocase=price_nocase, current_nocase=current_nocase), \
                    tempfile.TemporaryDirectory(dir=self.root) as directory:
                paths = self.make_snapshots(Path(directory), price_nocase=price_nocase,
                                            current_nocase=current_nocase)
                # Identical Unicode strings still match with either declaration.
                self.assertEqual(probe.verify_price_relations(*paths), EXPECTED)
                with self.mutated((1,), "UPDATE prices SET variant='große Teile' WHERE id=57",
                                  paths=paths) as changed:
                    with closing(sqlite3.connect(changed[1])) as db:
                        # Show that an inherited NOCASE equality is genuinely misleading.
                        left = "p.variant=c.variant" if price_nocase else "c.variant=p.variant"
                        self.assertEqual(db.execute(
                            f"SELECT {left}, p.variant=c.variant COLLATE BINARY "
                            "FROM prices p JOIN current_prices c ON c.price_id=p.id WHERE p.id=57"
                        ).fetchone(), (1, 0))
                        self.assertEqual(db.execute("PRAGMA foreign_key_check").fetchall(), [])
                self.assert_rejected_in_each_phase_and_when_unchanged(
                    "UPDATE prices SET variant='große Teile' WHERE id=57", paths=paths)

    def test_binary_variant_comparison_includes_text_after_a_nul(self):
        # SQLite TEXT can contain NUL; an accidental C-string or NOCASE
        # comparison must not discard the remainder of a scraped label.
        original = "Große Teile\0A"
        different = "Große Teile\0B"
        for path in self.paths:
            execute(path, "UPDATE prices SET variant=? WHERE id=57", (original,))
            execute(path, "UPDATE current_prices SET variant=? WHERE price_id=57", (original,))
        self.assertEqual(probe.verify_price_relations(*self.paths), EXPECTED)
        with self.mutated((1,), "UPDATE prices SET variant=? WHERE id=57", (different,)) as changed:
            with closing(sqlite3.connect(changed[1])) as db:
                self.assertEqual(db.execute(
                    "SELECT p.variant=c.variant COLLATE NOCASE, p.variant=c.variant COLLATE BINARY "
                    "FROM prices p JOIN current_prices c ON c.price_id=p.id WHERE p.id=57"
                ).fetchone(), (1, 0))
        self.assert_rejected_in_each_phase_and_when_unchanged(
            "UPDATE prices SET variant=? WHERE id=57", (different,))

    def test_committed_wal_only_orphan_is_checked_in_each_phase(self):
        for index, phase in enumerate(PHASES):
            with self.subTest(phase=phase), tempfile.TemporaryDirectory(dir=self.root) as directory:
                paths = list(self.paths)
                paths[index] = Path(directory) / "wal #fixture.db"
                shutil.copyfile(self.paths[index], paths[index])
                with closing(sqlite3.connect(paths[index])) as db:
                    self.assertEqual(db.execute("PRAGMA journal_mode=WAL").fetchone(), ("wal",))
                    db.execute("PRAGMA wal_autocheckpoint=0")
                    before = paths[index].read_bytes()
                    db.execute("UPDATE prices SET trader_id=999 WHERE id=70")
                    db.commit()
                    self.assertEqual(paths[index].read_bytes(), before)
                    self.assertGreater(Path(str(paths[index]) + "-wal").stat().st_size, 0)
                    with self.assertRaises(ValueError):
                        probe.verify_price_relations(*paths)


if __name__ == "__main__":
    unittest.main()
