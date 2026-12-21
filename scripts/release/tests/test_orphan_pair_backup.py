"""Synthetic SQLite schedules only; no external writer exclusion or release proof."""

from contextlib import closing, contextmanager
import hashlib
from pathlib import Path
import shutil
import sqlite3
from tempfile import TemporaryDirectory
import unittest


def pin(path):
    return hashlib.sha256(path.read_bytes()).digest()


class OrphanPairBackupTests(unittest.TestCase):
    @contextmanager
    def immediate(self, path, *, journal=None):
        with closing(sqlite3.connect(path, timeout=0, isolation_level=None)) as db:
            if journal is not None:
                self.assertEqual(db.execute(f"PRAGMA journal_mode={journal}").fetchone(), (journal,))
            db.execute("BEGIN IMMEDIATE")
            self.assertTrue(db.in_transaction)
            yield db
            self.assertTrue(db.in_transaction)
            db.execute("COMMIT")
            self.assertFalse(db.in_transaction)

    @contextmanager
    def sources(self, mode):
        with TemporaryDirectory(dir="/tmp/opencode") as root:
            public = Path(root) / "public.db"
            internal = Path(root) / "internal.db"
            for path in (public, internal):
                with self.immediate(path, journal=mode) as db:
                    db.execute("CREATE TABLE marker (role TEXT PRIMARY KEY, revision INTEGER NOT NULL)")
                    inserted = db.execute("INSERT INTO marker VALUES (?, 0)", (path.stem,))
                    self.assertEqual(inserted.rowcount, 1)
            yield public, internal

    def advance(self, path):
        with self.immediate(path) as db:
            updated = db.execute("UPDATE marker SET revision=1 WHERE role=? AND revision=0", (path.stem,))
            self.assertEqual(updated.rowcount, 1)

    @contextmanager
    def reader(self, path):
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True, timeout=0)) as db:
            db.execute("PRAGMA query_only=1")
            self.assertEqual(db.execute("PRAGMA query_only").fetchone(), (1,))
            yield db

    def backup(self, path, suffix=".backup"):
        dest = path.with_suffix(suffix)
        self.assertFalse(dest.exists())
        with self.reader(path) as source, closing(sqlite3.connect(dest, timeout=0)) as copy:
            source.backup(copy, sleep=0)
            # Pin closed, single-file images, not the main file of a live WAL source.
            self.assertEqual(copy.execute("PRAGMA journal_mode=DELETE").fetchone(), ("delete",))
        return dest

    def restored_pair(self, public, internal, pins):
        with TemporaryDirectory(dir="/tmp/opencode") as root:
            self.assertEqual(list(Path(root).iterdir()), [])
            first = shutil.copyfile(public, Path(root) / "public.db")
            second = shutil.copyfile(internal, Path(root) / "internal.db")
            for path in (first, second):
                if pin(path) != pins[path.stem]:
                    raise ValueError(f"{path.stem} pin mismatch")
            return self.pair(first, second)

    def revision(self, path):
        with self.reader(path) as db:
            self.assertEqual(db.execute("PRAGMA integrity_check").fetchall(), [("ok",)])
            rows = db.execute("SELECT role, revision FROM marker").fetchall()
            self.assertEqual([role for role, _ in rows], [path.stem])
            return rows[0][1]

    def pair(self, public, internal):
        return self.revision(public), self.revision(internal)

    def test_sequential_backups_can_form_a_pair_that_never_existed(self):
        for mode in ("wal", "delete"):
            with self.subTest(mode=mode), self.sources(mode) as (public, internal):
                # Single thread, no other writers: record every backup and every commit.
                history = [self.pair(public, internal)]
                first = self.backup(public)
                history.append(self.pair(public, internal))
                self.advance(public)
                history.append(self.pair(public, internal))
                self.advance(internal)
                history.append(self.pair(public, internal))
                second = self.backup(internal)
                history.append(self.pair(public, internal))

                self.assertEqual(history, [(0, 0), (0, 0), (1, 0), (1, 1), (1, 1)])
                copies = self.pair(first, second)
                self.assertEqual(copies, (0, 1))
                self.assertNotIn(copies, history)

                # Pins taken from the torn pair itself cannot detect the capture gap.
                torn_pins = {"public": pin(first), "internal": pin(second)}
                self.assertEqual(self.restored_pair(first, second, torn_pins), copies)

    def test_quiet_pair_restores_but_its_pins_reject_a_later_internal_copy(self):
        for mode in ("wal", "delete"):
            with self.subTest(mode=mode), self.sources(mode) as (public, internal):
                history = [self.pair(public, internal)]
                first = self.backup(public)
                history.append(self.pair(public, internal))
                second = self.backup(internal)
                history.append(self.pair(public, internal))

                self.assertEqual(history, [(0, 0), (0, 0), (0, 0)])
                self.assertEqual(self.pair(first, second), history[0])
                pins = {"public": pin(first), "internal": pin(second)}
                self.assertEqual(self.restored_pair(first, second, pins), (0, 0))

                self.advance(public)
                history.append(self.pair(public, internal))
                self.advance(internal)
                history.append(self.pair(public, internal))
                later = self.backup(internal, suffix=".later")
                history.append(self.pair(public, internal))
                self.assertEqual(history, [(0, 0), (0, 0), (0, 0), (1, 0), (1, 1), (1, 1)])
                self.assertEqual(self.pair(first, later), (0, 1))
                self.assertNotEqual(pin(later), pins["internal"])
                with self.assertRaisesRegex(ValueError, "^internal pin mismatch$"):
                    self.restored_pair(first, later, pins)

    def test_public_begin_immediate_allows_internal_commit(self):
        for mode in ("wal", "delete"):
            with self.subTest(mode=mode), self.sources(mode) as (public, internal):
                history = [self.pair(public, internal)]
                with self.immediate(public) as holder:
                    history.append(self.pair(public, internal))
                    self.advance(internal)
                    self.assertTrue(holder.in_transaction)
                    history.append(self.pair(public, internal))
                history.append(self.pair(public, internal))

                self.assertEqual(history, [(0, 0), (0, 0), (0, 1), (0, 1)])


if __name__ == "__main__":
    unittest.main()
