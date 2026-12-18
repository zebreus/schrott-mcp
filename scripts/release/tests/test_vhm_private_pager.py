"""SQL pager checks on self-created VHM images only; no file database."""

from contextlib import closing
import sqlite3
import traceback
import unittest
from unittest.mock import patch

from test_vhm_private_snapshot import (
    LEGACY_BEFORE, LEGACY_INITIALIZED, add_filler, image, injected_connection,
    make_fixture, oracle, pin, snapshot,
)


def extract(raw, phase="before"):
    return snapshot.extract_pager_projection(raw, phase=phase, sha256=pin(raw))


def pager_rows(raw):
    pages = int.from_bytes(raw[28:32], "big")
    size = len(raw) // pages
    return [(n + 1, raw[n * size:(n + 1) * size]) for n in range(pages)]


def scripted_pager(read):
    # Exercise refusal paths even on builds without the optional virtual table.
    class ScriptedConnection(sqlite3.Connection):
        scans = 0

        def execute(db, sql, parameters=()):
            if "sqlite_dbpage(" in sql:
                db.scans += 1
                return read(db.scans)
            return super().execute(sql, parameters)

    return injected_connection(ScriptedConnection)


class PagerContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.doc = make_fixture()[0]
        cls.raw = image(cls.doc, LEGACY_BEFORE)
        cls.rows = pager_rows(cls.raw)

    def test_bad_input_pin_header_and_phase_open_nothing(self):
        with patch.object(snapshot.sqlite3, "connect") as connect:
            for raw, phase, digest, code in (
                    (bytearray(self.raw), "before", pin(self.raw), "unsupported_input"),
                    (self.raw, "before", "0" * 64, "input_digest_mismatch"),
                    (self.raw[:-1], "before", pin(self.raw[:-1]), "unsupported_image_size"),
                    (self.raw, "rust-fresh", pin(self.raw), "unsupported_phase")):
                with self.subTest(code=code), self.assertRaisesRegex(
                        snapshot.SnapshotError, f"^{code}$"):
                    snapshot.extract_pager_projection(raw, phase=phase, sha256=digest)
            connect.assert_not_called()

    def assert_pager_unavailable(self, detail):
        with self.assertRaisesRegex(snapshot.SnapshotError, "^snapshot_pager_unavailable$") as failure:
            extract(self.raw)
        error = failure.exception
        self.assertNotIn(detail, "".join(traceback.format_exception(error)))
        self.assertIsNone(error.__cause__)
        self.assertIsNone(error.__context__)

    def test_unavailable_or_interrupted_scan_never_falls_back(self):
        detail = "synthetic detail must not escape"
        for fail_at in (1, 2):
            def read(scan):
                yield self.rows[0]
                if scan == fail_at:
                    raise sqlite3.OperationalError(detail)
                yield from self.rows[1:]

            with self.subTest(fail_at=fail_at), scripted_pager(read) as opened:
                self.assert_pager_unavailable(detail)
                self.assertEqual(opened[0].scans, fail_at)
                with self.assertRaises(sqlite3.ProgrammingError):
                    opened[0].execute("SELECT 1")

    def test_missing_module_does_not_change_the_serialization_only_reader(self):
        detail = "no such table: main.sqlite_dbpage"

        def unavailable(scan):
            raise sqlite3.OperationalError(detail)

        with scripted_pager(unavailable) as opened:
            self.assert_pager_unavailable(detail)
            actual = snapshot.extract_snapshot_projection(
                self.raw, phase="before", sha256=pin(self.raw))
            self.assertEqual(actual, self.doc)
            self.assertEqual([db.scans for db in opened], [1, 0])

    def test_truncated_extra_reordered_or_malformed_pages_at_either_scan(self):
        rows = self.rows
        number, data = rows[-1]
        for fault, bad in (
                ("empty", []), ("truncated", rows[:-1]),
                ("extra", rows + [(number + 1, data)]),
                ("duplicate", rows[:-1] + [(number - 1, data)]),
                ("reordered", [rows[1], rows[0], *rows[2:]]),
                ("missing field", rows[:-1] + [(number,)]),
                ("extra field", rows[:-1] + [(number, data, None)]),
                ("float pgno", rows[:-1] + [(float(number), data)]),
                ("mutable", rows[:-1] + [(number, bytearray(data))]),
                ("short", rows[:-1] + [(number, data[:-1])]),
                ("changed", rows[:-1] + [(number, data[:-1] + bytes([data[-1] ^ 1]))])):
            for fail_at in (1, 2):
                with self.subTest(fault=fault, fail_at=fail_at), scripted_pager(
                        lambda scan: bad if scan == fail_at else rows) as opened:
                    with self.assertRaisesRegex(snapshot.SnapshotError, "^snapshot_pager_mismatch$"):
                        extract(self.raw)
                    self.assertEqual(opened[0].scans, fail_at)

    def test_shadowing_catalog_entry_is_refused_before_any_scan(self):
        class ShadowedConnection(sqlite3.Connection):
            def execute(db, sql, parameters=()):
                if "sqlite_dbpage(" in sql:
                    self.fail("must not query a shadowing object")
                if "main.sqlite_schema" in sql and "sqlite_dbpage" in sql:
                    self.assertIn("COLLATE NOCASE", sql)
                    return super().execute("SELECT 1")
                return super().execute(sql, parameters)

        with injected_connection(ShadowedConnection), self.assertRaisesRegex(
                snapshot.SnapshotError, "^snapshot_pager_shadowed$"):
            extract(self.raw)

    def test_counted_changes_take_precedence_over_the_last_pager_scan(self):
        project = snapshot.adapter._extract

        def counted_write(db, *args, **kwargs):
            result = project(db, *args, **kwargs)
            db.execute("PRAGMA query_only=OFF")
            db.execute("UPDATE prices SET notes='synthetic change' WHERE id=900006")
            db.execute("PRAGMA query_only=ON")
            return result

        with scripted_pager(lambda scan: self.rows) as opened, patch.object(
                snapshot.adapter, "_extract", counted_write), self.assertRaisesRegex(
                snapshot.SnapshotError, "^snapshot_write_detected$"):
            extract(self.raw)
        self.assertEqual(opened[0].scans, 1)

    def test_trigger_and_typed_limits_remain_mandatory(self):
        def extra(db):
            db.execute("CREATE TRIGGER extra AFTER INSERT ON traders BEGIN SELECT 1; END")

        raw = image(self.doc, LEGACY_BEFORE, extra)
        with scripted_pager(lambda scan: pager_rows(raw)), self.assertRaisesRegex(
                snapshot.SnapshotError, "^unexpected_schema_objects$"):
            extract(raw)
        with scripted_pager(lambda scan: self.rows), patch.object(
                snapshot.adapter, "_MAX_ROWS", 1), self.assertRaisesRegex(
                snapshot.SnapshotError, "^row_limit$"):
            extract(self.raw)


class NativePagerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with closing(sqlite3.connect(":memory:")) as db:
            if ("sqlite_dbpage",) not in db.execute("PRAGMA module_list").fetchall():
                raise unittest.SkipTest("SQLite build lacks the optional sqlite_dbpage module")
        before, after, _ = make_fixture()
        cls.cases = (("before", before, image(before, LEGACY_BEFORE, add_filler)),
                     ("after", after, image(after, LEGACY_INITIALIZED, add_filler)))

    def test_real_scans_and_serialization_bracket_both_inventories(self):
        check = snapshot.fts_contract.check_synthetic_fts_schema
        project = snapshot.adapter._extract
        for phase, doc, raw in self.cases:
            with self.subTest(phase=phase):
                events = []
                pages = int.from_bytes(raw[28:32], "big")
                self.assertGreater(len(raw), 8 * 1024 * 1024)

                class RecordingConnection(sqlite3.Connection):
                    def serialize(db, *, name):
                        self.assertEqual(name, "main")
                        events.append("serialize")
                        return super().serialize(name=name)

                    def execute(db, sql, parameters=()):
                        if "sqlite_dbpage(" in sql:
                            self.assertIn("main.sqlite_dbpage('main') ORDER BY pgno LIMIT ?", sql)
                            self.assertEqual(parameters, (pages + 1,))
                            self.assertTrue(db.in_transaction)
                            self.assertEqual(super().execute("PRAGMA query_only").fetchone(), (1,))
                            events.append("pager")
                        if sql in ("BEGIN", "COMMIT", "ROLLBACK"):
                            events.append(sql)
                        return super().execute(sql, parameters)

                def inventory(*args, **kwargs):
                    events.append("inventory")
                    return check(*args, **kwargs)

                def projection(*args, **kwargs):
                    events.append("projection")
                    return project(*args, **kwargs)

                with injected_connection(RecordingConnection) as opened, patch.object(
                        snapshot.fts_contract, "check_synthetic_fts_schema", inventory), patch.object(
                        snapshot.adapter, "_extract", projection):
                    actual = extract(raw, phase)
                self.assertEqual(oracle.canonical_json_bytes(actual), oracle.canonical_json_bytes(doc))
                self.assertEqual(events, ["BEGIN", "serialize", "pager", "inventory", "projection",
                                          "inventory", "inventory", "serialize", "pager"])
                self.assertEqual(len(opened), 1)
                with self.assertRaises(sqlite3.ProgrammingError):
                    opened[0].execute("SELECT 1")

    def test_dirty_foreign_blob_page_is_refused_even_with_equal_serialization(self):
        project = snapshot.adapter._extract

        def change_blob(db, *args, **kwargs):
            result = project(db, *args, **kwargs)
            db.execute("PRAGMA query_only=OFF")
            with db.blobopen("prices", "notes", 2000000) as blob:
                blob.write(b"g" * len(blob))
            db.execute("PRAGMA query_only=ON")
            self.assertEqual(db.total_changes, 0)
            self.assertEqual(db.execute("SELECT notes FROM prices WHERE id=2000000").fetchone(),
                             ("g" * 768,))
            return result

        for phase, _, raw in self.cases:
            with self.subTest(phase=phase):
                class EqualSerialization(sqlite3.Connection):
                    def serialize(db, *, name):
                        # Isolate the pager guard even if another SQLite build
                        # would also expose an uncommitted change via serialize.
                        return raw

                with injected_connection(EqualSerialization), patch.object(
                        snapshot.adapter, "_extract", change_blob), self.assertRaisesRegex(
                        snapshot.SnapshotError, "^snapshot_pager_mismatch$"):
                    extract(raw, phase)

    def test_real_minimum_and_maximum_page_sizes(self):
        connect = sqlite3.connect
        for size in (512, 65536):
            def configured(*args, **kwargs):
                db = connect(*args, **kwargs)
                db.execute(f"PRAGMA page_size={size}")
                return db

            with self.subTest(size=size):
                doc = self.cases[0][1]
                with patch.object(sqlite3, "connect", configured):
                    raw = image(doc, LEGACY_BEFORE)
                self.assertEqual(int.from_bytes(raw[16:18], "big"), size if size == 512 else 1)
                self.assertEqual(extract(raw), doc)


if __name__ == "__main__":
    unittest.main()
