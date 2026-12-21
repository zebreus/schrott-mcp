"""Synthetic SQLite read-path tests; never call the probe's main()."""

import importlib.util
import sqlite3
import tempfile
import unittest
from contextlib import closing, contextmanager
from pathlib import Path
from unittest.mock import Mock, patch


PROBE = Path(__file__).resolve().parents[3] / "scripts/probe_release.py"
spec = importlib.util.spec_from_file_location("query_only_probe", PROBE)
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


class ObservedConnection(sqlite3.Connection):
    """Use native SQLite, with injectable failures and observed data access."""

    def execute(self, sql, *args):
        normalized = "".join(sql.upper().split())
        stage = "set_error" if "QUERY_ONLY=" in normalized else (
            "read_error" if normalized == "PRAGMAQUERY_ONLY" else None)
        if stage and self.fault == stage:
            raise sqlite3.OperationalError("injected pragma error")
        if stage == "set_error" and self.fault == "off":
            return super().execute("PRAGMA query_only=OFF")
        if stage == "read_error":
            if self.fault == "fetch_error":
                return Mock(fetchone=Mock(side_effect=sqlite3.OperationalError("injected fetch error")))
            if isinstance(self.fault, tuple):
                return Mock(fetchone=Mock(return_value=self.fault[1]))
        if sql.lstrip().upper().startswith("SELECT"):
            self.events.append(("select", tuple(super().execute("PRAGMA query_only").fetchone())))
        return super().execute(sql, *args)

    def backup(self, target, *args, **kwargs):
        self.events.append(("backup", tuple(super().execute("PRAGMA query_only").fetchone())))
        if self.fault == "backup_error":
            raise sqlite3.OperationalError("injected backup error")
        return super().backup(target, *args, **kwargs)


class QueryOnlyTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.source = Path(temporary.name) / "quelle #?%ä"
        self.destination = Path(temporary.name) / "ziel #?%ä"
        self.source.mkdir()
        self.destination.mkdir()
        for name in ("public.db", "internal.db"):
            with closing(sqlite3.connect(self.source / name)) as db:
                db.executescript("""
                    CREATE TABLE traders (slug TEXT PRIMARY KEY, name TEXT, trader_type TEXT,
                        state TEXT, city TEXT, street TEXT, postcode TEXT, phone TEXT, email TEXT,
                        opening_hours TEXT, website TEXT, website_status TEXT, status TEXT,
                        description TEXT, lat REAL, lon REAL, dropoff_json TEXT, pickup_json TEXT,
                        certifications TEXT, notes TEXT, extra_json TEXT, updated_at TEXT);
                """)
                db.executemany("INSERT INTO traders (slug, name, notes) VALUES (?, ?, ?)",
                               (("a", "Hafen", name), ("b", "Mitte", None)))
                db.commit()

    @contextmanager
    def connections(self, faults):
        real_connect = sqlite3.connect
        sources = {(self.source / n).resolve().as_uri() + "?mode=ro": n
                   for n in ("public.db", "internal.db")}
        destinations = {self.destination / n for n in ("public.db", "internal.db")}
        opened = []

        def connect(database, **options):
            if not ((database in sources and options == {"uri": True}) or
                    (database in destinations and not options)):
                raise AssertionError(f"unexpected SQLite open: {database!r}, {options!r}")
            db = real_connect(database, factory=ObservedConnection, **options)
            db.fault = faults.get(sources.get(database))
            db.events = []
            opened.append(db)
            return db

        with patch.object(probe, "PROD", self.source), patch.object(
                probe, "PRISTINE", self.destination), patch.object(
                probe.sqlite3, "connect", side_effect=connect):
            yield opened

    def assert_closed(self, *connections):
        for db in connections:
            with self.assertRaises(sqlite3.ProgrammingError):
                sqlite3.Connection.execute(db, "PRAGMA query_only")

    def test_bad_readbacks_and_pragma_errors_fail_before_access(self):
        target = self.destination / "public.db"
        faults = ("off", "set_error", "read_error", "fetch_error", ("value", None),
                  ("value", ()), ("value", (2,)), ("value", (1, 0)),
                  ("value", (1.0,)), ("value", (True,)), ("value", [1]))
        for path in ("snapshot", "rows"):
            for fault in faults:
                with self.subTest(path=path, fault=fault):
                    target.write_bytes(b"previous private backup")
                    error = sqlite3.OperationalError if fault in ("set_error", "read_error", "fetch_error") else RuntimeError
                    with self.connections({"public.db": fault}) as opened:
                        with self.assertRaisesRegex(error, "injected|query_only"):
                            if path == "snapshot":
                                probe.snapshot_production()
                            else:
                                probe.rows_of(self.source / "public.db", ["a"])
                    self.assertEqual(target.read_bytes(), b"previous private backup")
                    self.assertEqual(len(opened), 1)
                    self.assertEqual(opened[0].events, [])
                    self.assert_closed(*opened)

    def test_second_source_failure_preserves_its_backup_without_pair_atomicity(self):
        first, second = (self.destination / name for name in ("public.db", "internal.db"))
        first.write_bytes(b"old public backup")
        second.write_bytes(b"old internal backup")
        with self.connections({"internal.db": "off"}) as opened:
            with self.assertRaisesRegex(RuntimeError, "query_only"):
                probe.snapshot_production()
        self.assertEqual(second.read_bytes(), b"old internal backup")
        self.assertEqual(len(opened), 3)
        self.assertEqual(opened[0].events, [("backup", (1,))])
        self.assertEqual(opened[2].events, [])
        self.assert_closed(*opened)
        with closing(sqlite3.connect(first)) as db:
            self.assertEqual(db.execute("SELECT notes FROM traders WHERE slug='a'").fetchone(), ("public.db",))

    def test_later_select_and_backup_errors_close_connections(self):
        for path in ("rows", "snapshot"):
            with self.subTest(path=path):
                with self.connections({"public.db": "backup_error"}) as opened:
                    error = sqlite3.ProgrammingError if path == "rows" else sqlite3.OperationalError
                    with self.assertRaises(error):
                        if path == "rows":
                            probe.rows_of(self.source / "public.db", [object()])
                        else:
                            probe.snapshot_production()
                self.assertEqual(len(opened), 1 if path == "rows" else 2)
                self.assertEqual(opened[0].events, [("select" if path == "rows" else "backup", (1,))])
                self.assert_closed(*opened)

    def test_real_sqlite_and_instrumented_controls(self):
        originals = {n: (self.source / n).read_bytes() for n in ("public.db", "internal.db")}
        with patch.object(probe, "PROD", self.source), patch.object(probe, "PRISTINE", self.destination):
            manifest = probe.snapshot_production()
            rows = probe.rows_of(self.source / "public.db")
            selected = probe.rows_of(self.source / "public.db", ["b"])
        self.assertEqual(set(manifest["files"]), {"public.db", "internal.db"})
        self.assertEqual(set(rows), {"a", "b"})
        self.assertEqual((rows["a"]["name"], rows["a"]["notes"]), ("Hafen", "public.db"))
        self.assertEqual(set(selected), {"b"})
        self.assertEqual(selected["b"]["name"], "Mitte")
        for name in ("public.db", "internal.db"):
            self.assertEqual((self.source / name).read_bytes(), originals[name])
            with closing(sqlite3.connect(self.destination / name)) as db:
                self.assertEqual(db.execute("SELECT notes FROM traders WHERE slug='a'").fetchone(), (name,))
        with self.connections({}) as opened:
            probe.snapshot_production()
            probe.rows_of(self.source / "public.db")
        self.assertEqual(len(opened), 5)
        for index, event in ((0, "backup"), (2, "backup"), (4, "select")):
            self.assertEqual(opened[index].events, [(event, (1,))])
        self.assert_closed(*opened)


if __name__ == "__main__":
    unittest.main()
