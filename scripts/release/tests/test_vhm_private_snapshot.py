"""Synthetic >8 MiB snapshot projection tests. No production inputs."""

from contextlib import contextmanager
from hashlib import sha256
from pathlib import Path
import sqlite3
import sys
import unittest
from unittest.mock import patch

from test_vhm_private_fts import FTS_DDL, TRIGGERS
from test_vhm_private_images import encoded, pins
from test_vhm_private_oracle import make_fixture, oracle
from test_vhm_private_sqlite import (
    LEGACY_BEFORE, LEGACY_INITIALIZED, insert, sample,
)

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
try:
    from scripts.release import vhm_private_images as images
    from scripts.release import vhm_private_snapshot as snapshot
finally:
    sys.path.pop(0)


def pin(raw):
    return sha256(raw).hexdigest()


def add_fts(db):
    db.executescript(FTS_DDL + TRIGGERS)


def add_filler(db, rows=14000):
    # Irrelevant foreign history: outside the pair/URL/owner scope, so the
    # projection stays small while the image grows past the old 8 MiB limit.
    row = dict(
        variant="synthetic", price=11.0, currency="EUR", unit="EUR/kg",
        price_kind="exact", price_min=None, price_max=None, confidence=None,
        source_type="synthetic", published=1,
        source_url="https://synthetic.invalid/other",
        observed_at="2026-12-08T00:00:00+00:00", published_at=None,
        valid_from=None, valid_to=None, notes="f" * 768,
        extra_json='{"snapshot_owner":"other"}',
        ingested_at="2026-12-08T00:00:00+00:00")
    columns = ",".join(row)
    db.executemany(
        f"INSERT INTO prices (id, trader_id, material_id, {columns}) "
        f"VALUES (?, ?, ?, {','.join('?' for _ in row)})",
        [(2_000_000 + n, 999999, 888888, *row.values()) for n in range(rows)])


@contextmanager
def fts_sample(doc, change=None):
    def build(db):
        add_fts(db)
        if change:
            change(db)

    with sample(doc, LEGACY_BEFORE, change=build) as db:
        yield db


def image(doc, mode, change=None):
    def build(db):
        add_fts(db)
        if change:
            change(db)

    with sample(doc, mode, change=build) as db:
        return db.serialize()


@contextmanager
def injected_connection(factory):
    # Test-only native subclass injection. Pin the exact injected class for
    # the existing FTS checks; do not loosen the production connection checks.
    connect = sqlite3.connect
    opened = []

    def capture(*args, **kwargs):
        db = connect(*args, factory=factory, **kwargs)
        opened.append(db)
        return db

    with patch.object(snapshot.sqlite3, "Connection", factory), patch.object(
            snapshot.sqlite3, "connect", side_effect=capture):
        yield opened


class SnapshotTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        before, after, _ = make_fixture()
        cls.before_doc, cls.after_doc = before, after
        cls.before_raw = image(before, LEGACY_BEFORE, add_filler)
        cls.after_raw = image(after, LEGACY_INITIALIZED, add_filler)

    def extract(self, raw, phase):
        return snapshot.extract_snapshot_projection(raw, phase=phase, sha256=pin(raw))

    def assert_code(self, code, raw, phase="before"):
        with self.assertRaisesRegex(snapshot.SnapshotError, f"^{code}$"):
            snapshot.extract_snapshot_projection(raw, phase=phase, sha256=pin(raw))

    def test_small_projection_from_snapshot_above_8_mib(self):
        self.assertGreater(len(self.before_raw), 8 * 1024 * 1024)
        self.assertGreater(len(self.after_raw), 8 * 1024 * 1024)
        for raw, doc, phase in ((self.before_raw, self.before_doc, "before"),
                                (self.after_raw, self.after_doc, "after")):
            with self.subTest(phase=phase):
                actual = self.extract(raw, phase)
                self.assertEqual(oracle.canonical_json_bytes(actual),
                                 oracle.canonical_json_bytes(doc))
                # The old image verifier keeps its 8 MiB limit untouched.
                with self.assertRaisesRegex(images.ImageError, "^unsupported_input$"):
                    images.verify_legacy_images(
                        raw, raw, encoded(doc), **pins(raw, raw, encoded(doc)))

    def test_input_bytes_are_unchanged_and_reusable(self):
        digest = pin(self.before_raw)
        first = self.extract(self.before_raw, "before")
        second = self.extract(self.before_raw, "before")
        self.assertEqual(first, second)
        self.assertEqual(pin(self.before_raw), digest)

    def test_owned_connection_is_memory_only_and_closed(self):
        connect = sqlite3.connect
        opened = []

        def capture(target, **options):
            self.assertEqual(target, ":memory:")
            db = connect(target, **options)
            opened.append(db)
            return db

        def closed(db):
            with self.assertRaises(sqlite3.ProgrammingError):
                db.execute("SELECT 1")

        with patch.object(snapshot.sqlite3, "connect", side_effect=capture):
            # Pin, header and phase refusals happen before any connection.
            wal = self.before_raw[:18] + b"\x02\x02" + self.before_raw[20:]
            for raw, phase, digest in (
                    (self.before_raw, "before", "0" * 64),
                    (wal, "before", pin(wal)),
                    (self.before_raw, "rust-fresh", pin(self.before_raw))):
                with self.assertRaises(snapshot.SnapshotError):
                    snapshot.extract_snapshot_projection(raw, phase=phase, sha256=digest)
            self.assertEqual(opened, [])
            # Success and a post-open refusal each close the owned connection.
            self.extract(self.before_raw, "before")
            with self.assertRaisesRegex(snapshot.SnapshotError, "^unexpected_schema_objects$"):
                snapshot.extract_snapshot_projection(
                    self.before_raw, phase="after", sha256=pin(self.before_raw))
        self.assertEqual(len(opened), 2)
        for db in opened:
            closed(db)

    def test_pin_phase_and_input_type_refusals(self):
        with self.assertRaisesRegex(snapshot.SnapshotError, "^input_digest_mismatch$"):
            snapshot.extract_snapshot_projection(
                self.before_raw, phase="before", sha256="0" * 64)
        for bad_phase in (None, b"before", "rust-fresh", "legacy-v19-before"):
            with self.subTest(phase=bad_phase), self.assertRaisesRegex(
                    snapshot.SnapshotError, "^unsupported_phase$"):
                snapshot.extract_snapshot_projection(
                    self.before_raw, phase=bad_phase, sha256=pin(self.before_raw))
        for bad in (bytearray(self.before_raw), memoryview(self.before_raw),
                    "fixture.db", None, b""):
            with self.subTest(bad=type(bad).__name__), self.assertRaisesRegex(
                    snapshot.SnapshotError, "^unsupported_input$"):
                snapshot.extract_snapshot_projection(
                    bad, phase="before", sha256=pin(self.before_raw))
        with patch.object(snapshot, "_MAX_IMAGE", len(self.before_raw) - 1):
            self.assert_code("unsupported_input", self.before_raw)

    def test_header_and_size_refusals(self):
        wal = self.before_raw[:18] + b"\x02\x02" + self.before_raw[20:]
        self.assert_code("unsupported_image_header", wal)
        self.assert_code("unsupported_image_size", self.before_raw[:-1])

    def test_swapped_roles_are_rejected(self):
        self.assert_code("unexpected_schema_objects", self.before_raw, phase="after")
        self.assert_code("unexpected_schema_objects", self.after_raw, phase="before")

    def test_extra_and_missing_triggers_are_rejected(self):
        def extra(db):
            db.execute("CREATE TRIGGER extra AFTER INSERT ON traders "
                       "BEGIN SELECT 1; END")

        def missing(db):
            db.execute("DROP TRIGGER traders_ai")

        for change in (extra, missing):
            with self.subTest(change=change.__name__):
                raw = image(self.before_doc, LEGACY_BEFORE, change)
                self.assert_code("unexpected_schema_objects", raw)

    def test_repinning_does_not_hide_scope_or_type_drift(self):
        def drift(db):
            db.execute("UPDATE prices SET notes='changed scoped row' WHERE id=900006")

        raw = image(self.before_doc, LEGACY_BEFORE, drift)
        self.assertNotEqual(self.extract(raw, "before")["prices"],
                            self.before_doc["prices"])

        def bad_type(db):
            db.execute("UPDATE prices SET published=1.5 WHERE id=900006")

        raw = image(self.before_doc, LEGACY_BEFORE, bad_type)
        self.assert_code("unexpected_column_type", raw)

    def test_projection_row_limits_are_retained(self):
        with patch.object(snapshot.adapter, "_MAX_ROWS", 1):
            self.assert_code("row_limit", self.before_raw)

    def test_changed_image_with_old_pin_is_refused(self):
        changed = bytearray(self.before_raw)
        changed[len(changed) // 2] ^= 1
        with self.assertRaisesRegex(snapshot.SnapshotError, "^input_digest_mismatch$"):
            snapshot.extract_snapshot_projection(
                bytes(changed), phase="before", sha256=pin(self.before_raw))

    def test_base_schema_drift_is_rejected(self):
        def drift(db):
            db.execute("ALTER TABLE prices ADD COLUMN synthetic_extra TEXT")

        raw = image(self.before_doc, LEGACY_BEFORE, drift)
        self.assert_code("unsupported_schema", raw)

    def test_scope_membership_drift_is_visible(self):
        def drift(db):
            insert(db, "prices", dict(
                id=2000001, trader_id=999999, material_id=888888, variant="synthetic",
                price=11.0, currency="EUR", unit="EUR/kg", price_kind="exact",
                price_min=None, price_max=None, confidence=None, source_type="synthetic",
                published=1, source_url="https://synthetic.invalid/other",
                observed_at="2026-12-08T00:00:00+00:00", published_at=None,
                valid_from=None, valid_to=None, notes="scope drift row",
                extra_json='{"snapshot_owner":"vhm-hartmetall-v1"}',
                ingested_at="2026-12-08T00:00:00+00:00"))

        raw = image(self.before_doc, LEGACY_BEFORE, drift)
        ids = [row["id"] for row in self.extract(raw, "before")["prices"]]
        self.assertIn(2000001, ids)
        self.assertNotIn(
            2000001, [row["id"] for row in self.before_doc["prices"]])

    def test_temp_object_in_the_transaction_is_refused(self):
        real_extract = snapshot.adapter._extract

        def inject_temp(db, phase, schema_mode, **kwargs):
            db.execute("PRAGMA query_only=OFF")
            db.execute("CREATE TEMP TABLE synthetic_temp(value)")
            db.execute("PRAGMA query_only=ON")
            return real_extract(db, phase, schema_mode, **kwargs)

        with patch.object(snapshot.adapter, "_extract", inject_temp):
            self.assert_code("temp_objects_present", self.before_raw)

    def test_private_entrypoint_validates_triggers_itself(self):
        def extra(db):
            db.execute("CREATE TRIGGER extra AFTER INSERT ON traders "
                       "BEGIN SELECT 1; END")

        with fts_sample(self.before_doc, extra) as db:
            with self.assertRaisesRegex(
                    snapshot.adapter.ProjectionError, "^unexpected_schema_objects$"):
                snapshot.adapter._extract(
                    db, "before", LEGACY_BEFORE,
                    allow_validated_pinned_triggers=True)
        with fts_sample(self.before_doc) as db:
            projection = snapshot.adapter._extract(
                db, "before", LEGACY_BEFORE, allow_validated_pinned_triggers=True)
        self.assertEqual(projection["prices"], self.before_doc["prices"])

    def test_transaction_is_not_restarted_between_checks(self):
        connect = sqlite3.connect
        for phase, raw in (("before", self.before_raw), ("after", self.after_raw)):
            with self.subTest(phase=phase):
                statements = []

                def tracking_connect(target, _statements=statements, **options):
                    db = connect(target, **options)
                    db.set_trace_callback(
                        lambda sql: _statements.append(
                            str(sql).strip().split(None, 1)[0].upper()))
                    return db

                with patch.object(snapshot.sqlite3, "connect",
                                  side_effect=tracking_connect):
                    self.extract(raw, phase)
                self.assertEqual(statements.count("BEGIN"), 1)
                self.assertEqual(statements.count("ROLLBACK"), 0)
                self.assertEqual(statements.count("COMMIT"), 0)

    def test_sqlite_serialization_brackets_the_projection_in_both_phases(self):
        for phase, raw in (("before", self.before_raw), ("after", self.after_raw)):
            with self.subTest(phase=phase):
                events = []
                real_extract = snapshot.adapter._extract

                class RecordingConnection(sqlite3.Connection):
                    def serialize(db, *, name="main"):
                        self.assertEqual(name, "main")
                        self.assertTrue(db.in_transaction)
                        self.assertEqual(db.execute("PRAGMA query_only").fetchone(), (1,))
                        result = super().serialize(name=name)
                        self.assertEqual(result, raw)
                        events.append("serialize")
                        return result

                def record_extract(*args, **kwargs):
                    events.append("projection")
                    return real_extract(*args, **kwargs)

                with injected_connection(RecordingConnection), patch.object(
                        snapshot.adapter, "_extract", side_effect=record_extract):
                    self.extract(raw, phase)
                self.assertEqual(events, ["serialize", "projection", "serialize"])

    def test_equal_projection_does_not_hide_a_different_deserialized_image(self):
        for phase, doc, mode, raw in (
                ("before", self.before_doc, LEGACY_BEFORE, self.before_raw),
                ("after", self.after_doc, LEGACY_INITIALIZED, self.after_raw)):
            with self.subTest(phase=phase):
                def foreign_drift(db):
                    add_filler(db)
                    db.execute("UPDATE prices SET notes='different foreign history' "
                               "WHERE id=2000000")

                alternate = image(doc, mode, foreign_drift)
                self.assertNotEqual(alternate, raw)
                self.assertEqual(self.extract(alternate, phase), self.extract(raw, phase))

                class SubstitutingConnection(sqlite3.Connection):
                    def deserialize(db, data, *, name="main"):
                        self.assertEqual(data, raw)
                        return super().deserialize(alternate, name=name)

                with injected_connection(SubstitutingConnection), patch.object(
                        snapshot.adapter, "_extract") as extract:
                    self.assert_code("snapshot_image_mismatch", raw, phase)
                extract.assert_not_called()

    def test_foreign_change_after_projection_is_refused_in_both_phases(self):
        real_extract = snapshot.adapter._extract

        def change_foreign_row(db, phase, schema_mode, **kwargs):
            projection = real_extract(db, phase, schema_mode, **kwargs)
            db.execute("PRAGMA query_only=OFF")
            db.execute("UPDATE prices SET notes='post-projection foreign change' WHERE id=2000000")
            db.execute("PRAGMA query_only=ON")
            return projection

        for phase, raw in (("before", self.before_raw), ("after", self.after_raw)):
            with self.subTest(phase=phase), patch.object(
                    snapshot.adapter, "_extract", side_effect=change_foreign_row):
                self.assert_code("snapshot_write_detected", raw, phase)

    def test_initial_counted_write_is_refused_before_projection(self):
        class WritingConnection(sqlite3.Connection):
            def deserialize(db, data, *, name="main"):
                super().deserialize(data, name=name)
                db.execute("UPDATE prices SET notes='initial foreign change' WHERE id=2000000")

        for phase, raw in (("before", self.before_raw), ("after", self.after_raw)):
            with self.subTest(phase=phase), injected_connection(WritingConnection), patch.object(
                    snapshot.adapter, "_extract") as extract:
                self.assert_code("snapshot_write_detected", raw, phase)
            extract.assert_not_called()

    def test_second_serialization_mismatch_is_refused_without_counted_writes(self):
        for phase, raw in (("before", self.before_raw), ("after", self.after_raw)):
            with self.subTest(phase=phase):
                class DifferentFinalSerialization(sqlite3.Connection):
                    serializations = 0

                    def serialize(db, *, name="main"):
                        db.serializations += 1
                        self.assertEqual(db.total_changes, 0)
                        actual = super().serialize(name=name)
                        if db.serializations == 2:
                            return actual[:-1] + bytes([actual[-1] ^ 1])
                        return actual

                with injected_connection(DifferentFinalSerialization):
                    self.assert_code("snapshot_image_mismatch", raw, phase)

    def test_serialization_failure_is_fixed_and_closes_the_connection(self):
        for fail_at in (1, 2):
            with self.subTest(fail_at=fail_at):
                class FailingConnection(sqlite3.Connection):
                    serializations = 0

                    def serialize(db, *, name="main"):
                        db.serializations += 1
                        if db.serializations == fail_at:
                            raise sqlite3.OperationalError("synthetic details must not escape")
                        return super().serialize(name=name)

                with injected_connection(FailingConnection) as opened:
                    self.assert_code("sqlite_image_unavailable", self.before_raw)
                self.assertEqual(len(opened), 1)
                with self.assertRaises(sqlite3.ProgrammingError):
                    opened[0].execute("SELECT 1")

    def test_missing_serialization_support_is_refused(self):
        class NoSerializationConnection(sqlite3.Connection):
            @property
            def serialize(db):
                raise AttributeError("serialize unavailable")

        with injected_connection(NoSerializationConnection) as opened:
            self.assert_code("sqlite_image_unavailable", self.before_raw)
        self.assertEqual(len(opened), 1)
        with self.assertRaises(sqlite3.ProgrammingError):
            opened[0].execute("SELECT 1")

    def test_public_adapter_still_refuses_the_pinned_triggers(self):
        with sample(self.before_doc, LEGACY_BEFORE, change=add_fts) as db:
            with self.assertRaisesRegex(
                    snapshot.adapter.ProjectionError, "^triggers_present$"):
                snapshot.adapter.extract_projection(
                    db, phase="before", schema_mode=LEGACY_BEFORE)


if __name__ == "__main__":
    unittest.main()
