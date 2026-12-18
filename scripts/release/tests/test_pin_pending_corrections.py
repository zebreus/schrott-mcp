"""Offline synthetic tests for the pending-corrections pin generator."""
import contextlib
import hashlib
import importlib.util
import io
import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.dont_write_bytecode = True
SCRIPTS = Path(__file__).resolve().parents[2]
PIN = SCRIPTS / "release" / "pin_pending_corrections.py"
GATE = SCRIPTS / "verify-pending-corrections.py"
TREE = "f" * 40


class PendingPinnerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir="/tmp/opencode")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.scripts = self.root / "scripts"
        (self.scripts / "release").mkdir(parents=True)
        self.pin_path = self.scripts / "release" / PIN.name
        shutil.copyfile(PIN, self.pin_path)
        shutil.copyfile(GATE, self.scripts / GATE.name)
        spec = importlib.util.spec_from_file_location("fixture_pending_pinner", self.pin_path)
        self.pin = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.pin)
        self.slugs = self.pin.gate_slugs((self.scripts / GATE.name).read_text(encoding="utf-8"))
        self.assertEqual(len(self.slugs), 7)
        self.manifest = self.root / "manifest.json"

    def make_rehearsal(self, path, prefix, offset=0):
        expected = {}
        with contextlib.closing(sqlite3.connect(path)) as db:
            db.execute("CREATE TABLE traders (slug TEXT PRIMARY KEY, notes TEXT, extra_json TEXT)")
            for i, slug in enumerate(self.slugs):
                notes = f"{prefix} notes {i}"
                seed_hash = f"{offset + i:016x}"
                db.execute("INSERT INTO traders VALUES (?, ?, ?)",
                           (slug, notes, json.dumps({"seed_hash": seed_hash})))
                expected[slug] = {"seed_hash": seed_hash,
                                  "notes_sha256": hashlib.sha256(notes.encode()).hexdigest()}
            db.commit()
        return expected

    def command(self, rehearsal, release):
        self.manifest.write_text(json.dumps({"repository_head": release, "repository_tree": TREE}),
                                 encoding="utf-8")
        return [sys.executable, "-B", str(self.pin_path), "--release", release, "--tree", TREE,
                "--rehearsal", str(rehearsal), "--manifest", str(self.manifest),
                "--short", release[:8]]

    def expectations(self, release):
        return json.loads((self.scripts / f"pending-corrections-{release[:8]}-seed-expectations.json")
                          .read_text(encoding="utf-8"))

    def test_literal_uri_metacharacters_use_rehearsal_not_decoy(self):
        for name, decoy_name, digit in (("question?candidate.db", "question", "a"),
                                        ("hash#candidate.db", "hash", "b"),
                                        ("both?#candidate.db", "both", "c")):
            with self.subTest(name=name):
                rehearsal = self.root / name
                decoy = self.root / decoy_name
                expected = self.make_rehearsal(rehearsal, "actual", offset=100)
                decoy_expected = self.make_rehearsal(decoy, "decoy", offset=200)
                self.assertNotEqual(expected, decoy_expected)
                before = rehearsal.read_bytes(), decoy.read_bytes()
                release = digit * 40
                command = self.command(rehearsal, release)
                result = subprocess.run(command, cwd=self.root, capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr or result.stdout)
                self.assertEqual(json.loads(result.stdout)["selfcheck"],
                                 "syntax_and_pin_substitutions_only")
                pinned = self.expectations(release)
                self.assertEqual(pinned["traders"], expected)
                self.assertEqual(pinned["rehearsal_manifest_sha256"],
                                 hashlib.sha256(self.manifest.read_bytes()).hexdigest())
                self.assertEqual((rehearsal.read_bytes(), decoy.read_bytes()), before)

    def test_all_seed_reads_share_explicit_read_only_snapshot(self):
        rehearsal = self.root / "snapshot-fixture.db"
        expected = self.make_rehearsal(rehearsal, "before", offset=300)
        release = "d" * 40
        command = self.command(rehearsal, release)
        original_connect = sqlite3.connect
        writer = original_connect(rehearsal)
        self.addCleanup(writer.close)
        self.assertEqual(writer.execute("PRAGMA journal_mode=WAL").fetchone()[0], "wal")
        writer.commit()
        newer_notes = "concurrent committed change"
        observations = {"select_in_transaction": [], "query_only": [], "closed": 0,
                        "writer_committed": False, "connect": []}

        class TrackingConnection(sqlite3.Connection):
            def execute(connection, sql, parameters=()):
                if sql.startswith("SELECT notes, extra_json"):
                    observations["select_in_transaction"].append(connection.in_transaction)
                cursor = super().execute(sql, parameters)
                if sql == "PRAGMA query_only=ON":
                    observations["query_only"].append(
                        super().execute("PRAGMA query_only").fetchone()[0])
                if (sql.startswith("SELECT notes, extra_json")
                        and not observations["writer_committed"]):
                    writer.execute("UPDATE traders SET notes=? WHERE slug=?",
                                   (newer_notes, self.slugs[1]))
                    writer.commit()
                    observations["writer_committed"] = True
                return cursor

            def close(connection):
                observations["closed"] += 1
                super().close()

        def connect(database, *args, **kwargs):
            observations["connect"].append((database, kwargs.get("uri")))
            return original_connect(database, *args, factory=TrackingConnection, **kwargs)

        with mock.patch.object(sys, "argv", command[2:]), \
                mock.patch.object(sqlite3, "connect", side_effect=connect), \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(self.pin.main(), 0)
        self.assertTrue(observations["writer_committed"])
        self.assertEqual(self.expectations(release)["traders"], expected)
        self.assertEqual(observations["connect"], [(rehearsal.resolve().as_uri() + "?mode=ro", True)])
        self.assertEqual(observations["query_only"], [1])
        self.assertEqual(observations["select_in_transaction"], [True] * len(self.slugs))
        self.assertEqual(observations["closed"], 1)
        self.assertEqual(writer.execute("SELECT notes FROM traders WHERE slug=?",
                                        (self.slugs[1],)).fetchone()[0], newer_notes)
        self.assertNotEqual(expected[self.slugs[1]]["notes_sha256"],
                            hashlib.sha256(newer_notes.encode()).hexdigest())

    def test_read_only_connection_closes_on_seed_error(self):
        rehearsal = self.root / "missing-row.db"
        self.make_rehearsal(rehearsal, "fixture")
        with contextlib.closing(sqlite3.connect(rehearsal)) as writer:
            writer.execute("DELETE FROM traders WHERE slug=?", (self.slugs[-1],))
            writer.commit()
        command = self.command(rehearsal, "e" * 40)
        original_connect = sqlite3.connect
        connections = []

        class TrackingConnection(sqlite3.Connection):
            closed = False

            def close(connection):
                connection.closed = True
                super().close()

        def connect(database, *args, **kwargs):
            connection = original_connect(database, *args, factory=TrackingConnection, **kwargs)
            connections.append(connection)
            return connection

        with mock.patch.object(sys, "argv", command[2:]), \
                mock.patch.object(sqlite3, "connect", side_effect=connect):
            with self.assertRaises(SystemExit):
                self.pin.main()
        self.assertEqual(len(connections), 1)
        self.assertTrue(connections[0].closed)
        self.assertFalse((self.scripts / "verify-pending-corrections-eeeeeeee.py").exists())
        self.assertFalse((self.scripts / "pending-corrections-eeeeeeee-seed-expectations.json").exists())


if __name__ == "__main__":
    unittest.main()
