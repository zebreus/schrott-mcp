"""Negative controls for writer exclusion. All DBs are disposable synthetic fixtures."""

from contextlib import closing
from pathlib import Path
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from test_probe_orphan_acceptances import images, pin


# The child has its own connection. Never interpret a timeout, missing fixture,
# failed update or failed commit as a successful writer-exclusion check.
WRITER = """
from contextlib import closing
import sqlite3, sys
with closing(sqlite3.connect(sys.argv[1], uri=True, timeout=0, isolation_level=None)) as db:
    try:
        db.execute('BEGIN IMMEDIATE')
    except sqlite3.OperationalError as e:
        if e.sqlite_errorcode != sqlite3.SQLITE_BUSY:
            raise
        print('busy')
    else:
        updated = db.execute('UPDATE prices SET price=12.0 WHERE id=101 AND price=11.0')
        if updated.rowcount != 1:
            raise ValueError('unexpected synthetic price')
        db.commit()
        print('committed')
"""


class WriterWindowTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
        try:
            from scripts.release import execute_orphan_acceptances, probe_orphan_acceptances
        finally:
            sys.path.pop(0)
        cls.files = execute_orphan_acceptances
        cls.probe = probe_orphan_acceptances
        cls.fixture, _ = images()

    def setUp(self):
        directory = TemporaryDirectory(dir="/tmp/opencode")
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def writer(self, source):
        child = subprocess.run([sys.executable, "-IB", "-c", WRITER, source.as_uri() + "?mode=rw"],
                               check=True, capture_output=True, text=True, timeout=10)
        return child.stdout.strip()

    def backup(self, source, name):
        dest = self.root / name
        self.assertFalse(dest.exists())
        with (closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as reader,
              closing(sqlite3.connect(dest)) as copy):
            reader.execute("PRAGMA query_only=ON")
            self.assertEqual(reader.execute("PRAGMA query_only").fetchone(), (1,))
            reader.backup(copy)
            # The probe accepts closed, self-contained rollback-format images,
            # not a raw copy of the main file of a WAL database.
            self.assertEqual(copy.execute("PRAGMA journal_mode=DELETE").fetchone(), ("delete",))
        return dest.read_bytes()

    def test_writer_reservation_ends_at_commit_not_at_connection_close(self):
        for mode in ("wal", "delete"):
            with self.subTest(mode=mode):
                source = self.root / f"{mode}.db"
                source.write_bytes(self.fixture)
                with closing(sqlite3.connect(source, isolation_level=None)) as holder:
                    self.assertEqual(holder.execute(f"PRAGMA journal_mode={mode}").fetchone(), (mode,))
                    holder.execute("BEGIN IMMEDIATE")
                    self.assertEqual(self.writer(source), "busy")
                    self.assertEqual(holder.execute("SELECT price FROM prices WHERE id=101").fetchone(), (11.0,))
                    holder.commit()
                    self.assertEqual(self.writer(source), "committed")
                    self.assertEqual(holder.execute("SELECT price FROM prices WHERE id=101").fetchone(), (12.0,))

    def test_private_receipt_does_not_cover_changes_since_online_backup(self):
        source = self.root / "synthetic-source.db"
        source.write_bytes(self.fixture)
        with closing(sqlite3.connect(source, isolation_level=None)) as live:
            self.assertEqual(live.execute("PRAGMA journal_mode=WAL").fetchone(), ("wal",))
            before = self.backup(source, "before.db")
            self.assertEqual(self.writer(source), "committed")
            store = self.files.prepare_private_store(self.root)
            result = self.files.run_private_file_migration(store, before=before, before_sha256=pin(before))
            self.assertEqual(result["removed_this_run"], 24)
            self.assertEqual(pin((store / "receipts/receipt.json").read_bytes()), result["receipt_sha256"])
            self.assertIs(result["writer_exclusion_proved"], False)
            self.assertIs(result["release_authorized"], False)
            self.assertEqual(live.execute("SELECT price FROM prices WHERE id=101").fetchone(), (12.0,))
            self.assertEqual(live.execute("SELECT count(*) FROM trader_materials WHERE trader_id=15757").fetchone(), (24,))
            fresh = self.backup(source, "fresh.db")
        after = (store / "work/public.db").read_bytes()
        with self.assertRaisesRegex(ValueError, "^unexpected_delta:prices$"):
            self.probe.verify_private_transition(fresh, after, before_sha256=pin(fresh), after_sha256=pin(after))
