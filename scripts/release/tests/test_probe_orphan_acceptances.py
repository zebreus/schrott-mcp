"""Offline orphan-acceptance checks on synthetic, serialized legacy-v19 catalogs."""

from contextlib import closing
from hashlib import sha256
from pathlib import Path
import re
import sqlite3
import sys
import unittest
from unittest.mock import patch

from test_vhm_private_fts import FTS_DDL, TRIGGERS
from test_vhm_private_sqlite import STORE, legacy_ddl, rust_schema


# The October fingerprint in rowid order, independent of the probe's constants.
MATERIALS = (
    (13, "blei"), (9, "aluminium-profile"), (11, "aluminium-blech"),
    (10, "aluminium-guss"), (18, "kabel-alu"), (537, "aluminium-gemischt"),
    (3, "eisenschrott-gussbruch"), (19, "elektromotoren"), (20, "platinen"),
    (1376, "hartmetall"), (1377, "hss-werkzeuge"), (17, "kabel-kupfer"),
    (21, "katalysatoren"), (532, "kupfer-gemischt"), (5, "kupfer-millberry"),
    (6860, "kabel-blei"), (4945, "kabel-mit-stecker"), (7, "messing"),
    (4, "mischschrott"), (528, "stahlschrott-shredder"), (15, "edelstahl-v2a"),
    (16, "edelstahl-v4a"), (12, "zink"), (14, "zinn"),
)
FIRST_SEEN = "2026-09-27T12:34:13.488753536+00:00"
OLD = "2026-09-29T13:16:25.493609987+00:00"
NEW = "2026-10-02T14:15:16.123456789+00:00"
REMOVE = "DELETE FROM trader_materials WHERE trader_id=15757"


def legacy_catalog():
    prices = (STORE / "prices.rs").read_text(encoding="utf-8")
    # Preserve the migration's indentation, but omit the later price_id index.
    current, = re.findall(r"CREATE TABLE current_prices_new \(.*?\n +\);", prices, re.DOTALL)
    view, = re.findall(r'const VIEW: &str = "[^"]*?(CREATE INDEX IF NOT EXISTS '
                       r'idx_prices_trader_material_variant\b[^"]+)";', prices)
    return legacy_ddl() + FTS_DDL + TRIGGERS + current + rust_schema("hofmann_tin") + view


DDL = legacy_catalog()


def images(*, before_sql="", remove=REMOVE, after_sql="", encoding="UTF-8"):
    with closing(sqlite3.connect(":memory:")) as db:
        db.executescript(f"PRAGMA encoding='{encoding}'; PRAGMA temp_store=MEMORY; "
                         "PRAGMA foreign_keys=OFF;" + DDL)
        db.executemany(
            "INSERT INTO traders(id, slug, name, first_seen_at, updated_at) VALUES (?,?,?,?,?)",
            [(434, "bb-schoneiche-hein-schrotthandel", "Synthetic", FIRST_SEEN, NEW),
             (435, "other-trader", "Other", FIRST_SEEN, NEW)])
        db.executemany(
            "INSERT INTO materials(id, slug, name_de, updated_at) VALUES (?,?,'Test',?)",
            [(mid, slug, OLD) for mid, slug in (*MATERIALS, (8001, "other-material"))])
        db.executemany(
            "INSERT INTO trader_materials(rowid, trader_id, material_id, observed_at, updated_at) "
            "VALUES (?,15757,?,?,?)",
            [(rowid, mid, OLD, OLD) for rowid, (mid, _) in enumerate(MATERIALS, 1070)])
        db.executemany(
            "INSERT INTO trader_materials(trader_id, material_id, conditions, observed_at, updated_at) "
            "VALUES (434,?,?,?,?)",
            [(mid, f"Nur sortenrein: {slug}", NEW, NEW) for mid, slug in MATERIALS])
        # Ownership sharing only the trader OR the material is outside the affected pairs.
        for trader, mid in ((434, 8001), (435, 13)):
            db.execute("INSERT INTO trader_materials(trader_id, material_id, observed_at, updated_at) "
                       "VALUES (?,?,?,?)", (trader, mid, NEW, NEW))
            db.execute("INSERT INTO article_acceptance_owners VALUES (?,?, 'test', 'other', '', ?)",
                       (trader, mid, NEW))
        db.execute("INSERT INTO prices(id, trader_id, material_id, price, observed_at, ingested_at) "
                   "VALUES (101,435,13,11.0,?,?)", (NEW, NEW))
        db.execute("INSERT INTO current_prices VALUES (435,13,'',101,?)", (NEW,))
        db.execute("INSERT INTO current_prices_new SELECT * FROM current_prices")
        db.executescript(before_sql)
        db.commit()
        before = db.serialize()
        db.executescript(remove + ";" + after_sql)
        db.commit()
        return before, db.serialize()


def pin(raw):
    return sha256(raw).hexdigest()


class OrphanAcceptanceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
        try:
            from scripts.release import probe_orphan_acceptances
        finally:
            sys.path.pop(0)
        cls.probe = probe_orphan_acceptances
        cls.before, cls.after = images()

    def transition(self, before, after):
        return self.probe.verify_private_transition(
            before, after, before_sha256=pin(before), after_sha256=pin(after))

    def assert_bad_source(self, *changes):
        # The same drift survives into the target unless it is on a removed row.
        # Neither matching hashes nor a clean delta substitute for source checks.
        for sql in changes:
            with self.subTest(sql=sql):
                before, after = images(before_sql=sql)
                with self.subTest(api="source"), self.assertRaises(ValueError):
                    self.probe.verify_private_source(before, sha256=pin(before))
                with self.subTest(api="transition"), self.assertRaises(ValueError):
                    self.transition(before, after)

    def test_exact_deletion_only_uses_supplied_images_and_never_authorizes_release(self):
        connect = sqlite3.connect

        def memory_only(database, *args, **kwargs):
            self.assertEqual(database, ":memory:")
            return connect(database, *args, **kwargs)

        with (patch.object(sqlite3, "connect", side_effect=memory_only),
              patch("builtins.open", side_effect=AssertionError("unexpected file access")),
              patch("io.open", side_effect=AssertionError("unexpected path access")),
              patch("socket.socket", side_effect=AssertionError("unexpected network access")),
              patch("subprocess.Popen", side_effect=AssertionError("unexpected subprocess"))):
            source = self.probe.verify_private_source(self.before, sha256=pin(self.before))
            result = self.transition(self.before, self.after)
        self.assertEqual(source["orphan_acceptances"], 24)
        self.assertEqual(source["covered_by_newer_acceptances"], 24)
        self.assertEqual(result["removed_acceptances"], 24)
        self.assertEqual(result["foreign_key_violations_after"], 0)
        self.assertEqual(result["rows_after"]["trader_materials"], 26)
        self.assertIs(result["release_authorized"], False)

    def test_pin_and_immutable_bytes_required_for_each_role(self):
        b, a = self.before, self.after
        for bad in ("0" * 64, pin(b).encode(), None):
            with self.subTest(pin=bad):
                with self.assertRaises(ValueError):
                    self.probe.verify_private_source(b, sha256=bad)
                for left, right in ((bad, pin(a)), (pin(b), bad)):
                    with self.assertRaises(ValueError):
                        self.probe.verify_private_transition(b, a, before_sha256=left, after_sha256=right)
        for wrap in (bytearray, memoryview):
            with self.subTest(wrap=wrap):
                with self.assertRaises(ValueError):
                    self.probe.verify_private_source(wrap(b), sha256=pin(b))
                for pair in ((wrap(b), a), (b, wrap(a))):
                    with self.assertRaises(ValueError):
                        self.transition(*pair)

    def test_repinned_invalid_images_and_wrong_roles(self):
        b, a = self.before, self.after
        for corrupt in (lambda raw: b"not SQLite", lambda raw: raw[:-1],
                        lambda raw: raw[:18] + b"\x02\x02" + raw[20:]):
            with self.subTest(corrupt=corrupt):
                bad = corrupt(b)
                with self.assertRaises(ValueError):
                    self.probe.verify_private_source(bad, sha256=pin(bad))
                with self.assertRaises(ValueError):
                    self.transition(b, corrupt(a))
        utf16 = images(encoding="UTF-16le")
        for raw in (a, utf16[0]):
            with self.assertRaises(ValueError):
                self.probe.verify_private_source(raw, sha256=pin(raw))
        for pair in ((b, b), (a, b), utf16):
            with self.assertRaises(ValueError):
                self.transition(*pair)

    def test_legacy_version_and_exact_catalog_are_required_even_without_schema_delta(self):
        self.assert_bad_source(
            "PRAGMA user_version=18", "PRAGMA user_version=20",
            "ALTER TABLE trader_materials ADD COLUMN extra TEXT",
            "CREATE INDEX idx_current_prices_price_id ON current_prices(price_id)",
            "DROP TRIGGER traders_ai; CREATE TRIGGER traders_ai AFTER INSERT ON traders BEGIN SELECT 1; END;",
            "DROP VIEW v_current_prices; CREATE VIEW v_current_prices AS SELECT 1")

    def test_old_fingerprint_pins_rowid_to_material_and_all_default_values(self):
        self.assert_bad_source(
            "DELETE FROM trader_materials WHERE rowid=1093",
            "INSERT INTO trader_materials SELECT 15757,8001,accepts,conditions,valid_from,valid_to,"
            "observed_at,updated_at FROM trader_materials WHERE rowid=1070",
            "UPDATE trader_materials SET rowid=1 WHERE rowid=1070;"
            "UPDATE trader_materials SET rowid=1070 WHERE rowid=1093;"
            "UPDATE trader_materials SET rowid=1093 WHERE rowid=1",
            *(f"UPDATE trader_materials SET {change} WHERE rowid=1070" for change in (
                "accepts=0", "conditions=' '", "conditions=X''", "valid_from=''", "valid_to=''",
                f"observed_at='{NEW}'", f"updated_at='{NEW}'")))

    def test_trader_identity_retired_alias_and_material_mapping(self):
        self.assert_bad_source(
            "INSERT INTO traders(id,slug,name,first_seen_at,updated_at) "
            "SELECT 15757,'recreated',name,first_seen_at,updated_at FROM traders WHERE id=435",
            "UPDATE traders SET slug='be-sitz-schoneiche-hein-schrotthandel' WHERE id=435",
            "UPDATE traders SET slug=upper(slug) WHERE id=434",
            "UPDATE traders SET first_seen_at='2026-09-27T12:34:13.488753537+00:00' WHERE id=434",
            "UPDATE materials SET slug='swap' WHERE id=13; UPDATE materials SET slug='blei' WHERE id=14;"
            "UPDATE materials SET slug='zinn' WHERE id=13")

    def test_coverage_requires_every_positive_unbounded_unowned_pair(self):
        key = " WHERE trader_id=434 AND material_id=13"
        self.assert_bad_source(
            "DELETE FROM trader_materials" + key,
            *(f"UPDATE trader_materials SET {change}" + key for change in (
                "accepts=0", "accepts=2", "accepts=1.5", "conditions=CAST(conditions AS BLOB)",
                f"valid_from='{OLD}'", f"valid_to='{NEW}'",
                "updated_at='2026-10-02T14:15:16.123456790+00:00'")),
            *(f"INSERT INTO article_acceptance_owners VALUES ({trader},13,'test','owned','','{NEW}')"
              for trader in (15757, 434)))

    def test_coverage_requires_strictly_newer_calendar_valid_utc_nanoseconds(self):
        update = ("UPDATE trader_materials SET observed_at={0}, updated_at={0} "
                  "WHERE trader_id=434 AND material_id=14")
        later = "'2026-09-29T13:16:25.493609988+00:00'"
        before, after = images(before_sql=update.format(later))
        source = self.probe.verify_private_source(before, sha256=pin(before))
        self.assertEqual(source["covered_by_newer_acceptances"], 24)
        self.assertEqual(self.transition(before, after)["removed_acceptances"], 24)
        self.assert_bad_source(*(update.format(value) for value in (
            f"'{OLD}'", "'2026-09-29T13:16:25.493609986+00:00'", "'2026-11-31T01:02:03.123456789+00:00'",
            "'2026-11-01T01:02:03.123456+00:00'", "'2026-11-01T01:02:03.123456789Z'",
            "'2026-11-01T01:02:03.123456789+01:00'", f"CAST('{NEW}' AS BLOB)")))

    def test_other_foreign_key_errors_and_unconstrained_retired_references(self):
        self.assert_bad_source(
            "UPDATE current_prices SET price_id=999",
            "UPDATE prices SET trader_id=15757",
            "UPDATE current_prices SET trader_id=15757",
            "UPDATE current_prices_new SET trader_id=15757",
            f"INSERT INTO source_article_snapshots VALUES (1,15757,'test','owner','{NEW}','{{}}')",
            f"INSERT INTO hofmann_tin_cutovers VALUES (15757,13,'test','{NEW}',NULL)")

    def test_partial_or_wrong_deletions_even_with_the_right_count(self):
        for remove in (REMOVE + " AND rowid<>1093",
                       "DELETE FROM trader_materials WHERE rowid BETWEEN 1071 AND 1094",
                       REMOVE + "; DELETE FROM trader_materials WHERE trader_id=435"):
            with self.subTest(remove=remove):
                pair = images(remove=remove)
                with self.assertRaises(ValueError):
                    self.transition(*pair)

    def test_no_collateral_data_storage_class_rowid_or_schema_change(self):
        for sql in (
            "UPDATE trader_materials SET conditions='' WHERE trader_id=434 AND material_id=13",
            "UPDATE trader_materials SET rowid=1070 WHERE trader_id=435",
            "UPDATE trader_materials SET accepts=0 WHERE trader_id=435",
            "INSERT INTO trader_materials(trader_id, material_id, observed_at, updated_at) "
            f"VALUES (435,9,'{NEW}','{NEW}')",
            "UPDATE article_acceptance_owners SET owner='changed' WHERE trader_id=435",
            "UPDATE traders SET name='renamed' WHERE id=435",
            "UPDATE materials SET description='changed' WHERE id=8001",
            "UPDATE prices SET price=11.000000000000002",
            "UPDATE current_prices SET rowid=rowid+1",
            "UPDATE current_prices_new SET variant='changed'",
            "UPDATE traders_fts_docsize SET sz=X'000000' WHERE id=434",
            "INSERT INTO traders_fts_config(k,v) VALUES ('automerge',8)",
            "UPDATE sqlite_sequence SET seq=seq+1 WHERE name='prices'",
            "UPDATE sqlite_sequence SET seq=CAST(seq AS REAL) WHERE name='prices'",
            "UPDATE current_prices_new SET price_id=999",
            "DROP INDEX idx_traders_city", "PRAGMA user_version=20",
        ):
            with self.subTest(sql=sql):
                pair = images(after_sql=sql)
                with self.assertRaises(ValueError):
                    self.transition(*pair)


if __name__ == "__main__":
    unittest.main()
