"""Three private synthetic v19 snapshots for the seed table comparison."""
import hashlib
import importlib.util
import io
import json
import shutil
import sqlite3
import tempfile
import unittest
from contextlib import closing, redirect_stdout
from pathlib import Path
from subprocess import CalledProcessError
from types import SimpleNamespace
from unittest.mock import Mock, patch


PROBE = Path(__file__).resolve().parents[3] / "scripts/probe_release.py"
spec = importlib.util.spec_from_file_location("seed_table_probe", PROBE)
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)

TRADER_FIELDS = (
    "id INTEGER PRIMARY KEY AUTOINCREMENT", "slug TEXT NOT NULL UNIQUE",
    "name TEXT NOT NULL", "trader_type TEXT NOT NULL DEFAULT 'sonstige'",
    "description TEXT NOT NULL DEFAULT ''", "street TEXT NOT NULL DEFAULT ''",
    "postcode TEXT NOT NULL DEFAULT ''", "city TEXT NOT NULL DEFAULT ''",
    "state TEXT NOT NULL DEFAULT ''", "country TEXT NOT NULL DEFAULT 'DE'",
    "lat REAL", "lon REAL", "phone TEXT NOT NULL DEFAULT ''", "email TEXT NOT NULL DEFAULT ''",
    "website TEXT NOT NULL DEFAULT ''", "website_status TEXT NOT NULL DEFAULT 'unbekannt'",
    "website_checked_at TEXT NOT NULL DEFAULT ''", "opening_hours TEXT NOT NULL DEFAULT ''",
    "dropoff_json TEXT NOT NULL DEFAULT '{}'", "pickup_json TEXT NOT NULL DEFAULT '{}'",
    "min_quantity_kg REAL", "max_quantity_kg REAL", "certifications TEXT NOT NULL DEFAULT '[]'",
    "status TEXT NOT NULL DEFAULT 'aktiv'", "notes TEXT NOT NULL DEFAULT ''",
    "extra_json TEXT NOT NULL DEFAULT '{}'", "first_seen_at TEXT NOT NULL DEFAULT 'source'",
    "updated_at TEXT NOT NULL",
)
LEGACY_FIELDS = ("accepts_dropoff INTEGER NOT NULL DEFAULT 0", "accepts_pickup INTEGER NOT NULL DEFAULT 0")
MATERIAL_FIELDS = (
    "id INTEGER PRIMARY KEY AUTOINCREMENT", "slug TEXT NOT NULL UNIQUE",
    "name_de TEXT NOT NULL", "category TEXT NOT NULL DEFAULT 'sonstige'",
    "unit TEXT NOT NULL DEFAULT 'EUR/kg'", "description TEXT NOT NULL DEFAULT ''",
    "extra_json TEXT NOT NULL DEFAULT '{}'", "updated_at TEXT NOT NULL",
)
TIMES = ("2026-12-20T17:00:00.123456789+00:00", "2026-12-20T17:00:02.123456789+00:00")
WINDOWS = (("2026-12-20T17:00:00+00:00", "2026-12-20T17:00:01.100+00:00"),
           ("2026-12-20T17:00:02+00:00", "2026-12-20T17:00:03.200+00:00"))


def execute(path, sql, args=()):
    with closing(sqlite3.connect(path)) as db:
        db.execute(sql, args)
        db.commit()


def snapshots(paths, fields=TRADER_FIELDS + LEGACY_FIELDS, other_slugs=()):
    source, first, second = paths
    with closing(sqlite3.connect(source)) as db:
        db.execute("PRAGMA user_version=19")
        db.execute(f"CREATE TABLE traders ({','.join(fields)})")
        db.execute(f"CREATE TABLE materials ({','.join(MATERIAL_FIELDS)})")
        db.execute("INSERT INTO traders (slug,name,country,min_quantity_kg,extra_json,updated_at) "
                   "VALUES ('edit','One','AT',2,'{\"review\": 1}','source')")
        db.execute("INSERT INTO traders (slug,name,updated_at) VALUES ('keep','Two','source')")
        db.executemany("INSERT INTO traders (slug,name,updated_at) VALUES (?, 'Other','source')",
                       ((slug,) for slug in other_slugs))
        db.executemany("INSERT INTO materials (slug,name_de,updated_at) VALUES (?,?,'source')",
                       (("copper", "Kupfer"), ("steel", "Stahl")))
        db.commit()
    shutil.copyfile(source, first)
    execute(first, """INSERT INTO traders (slug,name,updated_at) VALUES ('edit','One',?)
        ON CONFLICT(slug) DO UPDATE SET notes='seed note', extra_json='{"review":1}',
        country='DE', min_quantity_kg=NULL, updated_at=excluded.updated_at""", (TIMES[0],))
    for i, path in enumerate((first, second)):
        if i:
            shutil.copyfile(first, second)
        with closing(sqlite3.connect(path)) as db:
            db.executemany("""INSERT INTO materials (slug,name_de,updated_at) VALUES (?,?,?)
                ON CONFLICT(slug) DO UPDATE SET updated_at=excluded.updated_at""",
                           (("copper", "Kupfer", TIMES[i]), ("steel", "Stahl", TIMES[i])))
            db.commit()


class SeedTableTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.paths = tuple(Path(temp.name) / f"phase #{i}.db" for i in range(3))
        snapshots(self.paths)

    def compare(self, windows=WINDOWS):
        return probe.verify_seed_table_deltas(*self.paths, boot_windows=windows)

    def test_counts_raw_changes_and_separates_material_timestamps_and_sequences(self):
        result = self.compare()
        traders = result["traders"]
        self.assertEqual(len(traders["columns"]), 30)
        self.assertEqual(traders["rows"], 2)
        self.assertEqual(traders["first_vs_source"], {"changed_rows": 1, "field_row_counts": {
            "country": 1, "min_quantity_kg": 1, "notes": 1, "extra_json": 1, "updated_at": 1}})
        self.assertEqual(traders["second_vs_first"], {"changed_rows": 0, "field_row_counts": {}})
        self.assertEqual(traders["sequence_by_phase"], [2, 3, 3])
        materials = result["materials"]
        self.assertEqual(len(materials["columns"]), 8)
        self.assertEqual(materials["rows"], 2)
        for phase in ("first_vs_source", "second_vs_first"):
            self.assertEqual(materials[phase], {"changed_rows": 2, "field_row_counts": {"updated_at": 2}})
        self.assertEqual(materials["sequence_by_phase"], [2, 4, 6])

    def reject_mutation(self, index, sql, reason, args=()):
        paths = list(self.paths)
        changed = paths[index].with_name("changed.db")
        shutil.copyfile(paths[index], changed)
        paths[index] = changed
        with closing(sqlite3.connect(changed)) as db:
            if args:
                db.execute(sql, args)
            else:
                db.executescript(sql)
            db.commit()
        with self.assertRaisesRegex(ValueError, reason):
            probe.verify_seed_table_deltas(*paths, boot_windows=WINDOWS)

    def test_material_content_cannot_change_even_if_restored_by_second_boot(self):
        for phase in (1, 2):
            for field in ("category", "unit", "description", "extra_json", "name_de"):
                with self.subTest(phase=phase, field=field):
                    self.reject_mutation(phase, f"UPDATE materials SET {field}='other' WHERE id=2",
                                         "materials must change only")
            self.reject_mutation(phase, "UPDATE materials SET updated_at='other' WHERE id=2", "share one")
        self.reject_mutation(1, "UPDATE materials SET updated_at='source' WHERE id=1", "on every row")
        self.reject_mutation(2, "UPDATE materials SET updated_at=?", "on every row", (TIMES[0],))

    def test_no_identity_swaps_additions_or_deletions_in_either_table_or_phase(self):
        for table in ("traders", "materials"):
            for phase in (1, 2):
                for sql in (f"UPDATE {table} SET slug='different' WHERE id=1",
                            f"UPDATE {table} SET id=3 WHERE id=2; UPDATE {table} SET id=2 WHERE id=1; "
                            f"UPDATE {table} SET id=1 WHERE id=3",
                            f"DELETE FROM {table} WHERE id=2",
                            f"INSERT INTO {table}(slug,{'name' if table == 'traders' else 'name_de'},updated_at) "
                            "VALUES ('new','new','new')"):
                    with self.subTest(phase=phase, sql=sql):
                        self.reject_mutation(phase, sql, f"{table} identity mapping changed")
            self.reject_mutation(0, f"UPDATE {table} SET slug=X'61' WHERE id=1", "invalid .* identity")
            self.reject_mutation(0, f"DELETE FROM {table}", f"empty {table}")

    def test_second_boot_cannot_change_any_nonidentity_trader_column(self):
        for field in (TRADER_FIELDS + LEGACY_FIELDS)[2:]:
            name = field.split()[0]
            with self.subTest(name=name):
                self.reject_mutation(2, f"UPDATE traders SET {name}='different' WHERE id=1",
                                     "second boot: traders changed")
        # Equal bytes returned as BLOB, or equivalent JSON with different whitespace, are not equal text.
        for value in ("CAST(notes AS BLOB)", "notes || ' '"):
            self.reject_mutation(2, f"UPDATE traders SET notes={value} WHERE id=1", "traders changed")
        self.reject_mutation(2, "UPDATE traders SET extra_json='{\"review\": 1}' WHERE id=1", "traders changed")

    def test_first_boot_preserves_existing_metadata_and_checks_written_values(self):
        for field in ("first_seen_at", "website_checked_at", "accepts_dropoff", "accepts_pickup"):
            self.reject_mutation(1, f"UPDATE traders SET {field}='other' WHERE id=1", "preserved column")
        for change in ("country='AT'", "min_quantity_kg=2", "max_quantity_kg=0"):
            self.reject_mutation(1, f"UPDATE traders SET {change} WHERE id=1", "seed-owned")
        self.reject_mutation(1, "UPDATE traders SET name='other' WHERE id=2", "shared seed timestamp")
        self.reject_mutation(1, "UPDATE traders SET updated_at=? WHERE id=1", "shared seed timestamp", (TIMES[1],))

    def test_first_boot_cannot_write_wrong_storage_classes_or_just_a_timestamp(self):
        for assignment in ("notes=CAST(notes AS BLOB)", "extra_json=CAST(extra_json AS BLOB)", "lat='invalid'"):
            self.reject_mutation(1, f"UPDATE traders SET {assignment} WHERE id=1", "storage class")
        execute(self.paths[0], "UPDATE traders SET country='DE',min_quantity_kg=NULL,notes='seed note',"
                               "extra_json=? WHERE id=1", ('{"review":1}',))
        with self.assertRaisesRegex(ValueError, "write trigger"):
            self.compare()

    def test_unchanged_traders_need_no_seed_owned_defaults_or_writes(self):
        for path in self.paths[1:]:
            execute(path, "UPDATE traders SET country='AT',min_quantity_kg=2,notes='',extra_json=?,"
                          "updated_at='source' WHERE id=1", ('{"review": 1}',))
            execute(path, "UPDATE sqlite_sequence SET seq=2 WHERE name='traders'")
        traders = self.compare()["traders"]
        self.assertEqual(traders["first_vs_source"]["changed_rows"], 0)
        self.assertEqual(traders["sequence_by_phase"], [2, 2, 2])

    def test_sequences_must_be_unique_valid_and_follow_both_deltas(self):
        for table in ("traders", "materials"):
            for phase in (1, 2):
                self.reject_mutation(phase, f"UPDATE sqlite_sequence SET seq=seq+1 WHERE name='{table}'",
                                     f"{table} sequence does not match")
            for sql in ("DELETE FROM sqlite_sequence WHERE name=?",
                        "INSERT INTO sqlite_sequence VALUES (?,2)",
                        "UPDATE sqlite_sequence SET seq=1 WHERE name=?",
                        "UPDATE sqlite_sequence SET seq=2.0 WHERE name=?"):
                self.reject_mutation(0, sql, f"invalid {table} sequence", (table,))

    def test_high_sequence_watermarks_are_valid_but_missing_autoincrement_is_not(self):
        for path in self.paths:
            execute(path, "UPDATE sqlite_sequence SET seq=seq+100")
        self.assertEqual(self.compare()["traders"]["sequence_by_phase"], [102, 103, 103])
        fields = ",".join(MATERIAL_FIELDS).replace(" AUTOINCREMENT", "")
        self.reject_mutation(0, f"""ALTER TABLE materials RENAME TO old;
            CREATE TABLE materials ({fields}); INSERT INTO materials SELECT * FROM old;
            DROP TABLE old; INSERT INTO sqlite_sequence VALUES ('materials',102);""", "AUTOINCREMENT")

    def test_no_untouched_extra_material_and_raw_text_drives_delta(self):
        execute(self.paths[0], "UPDATE materials SET updated_at=?", (TIMES[0].replace("+00:00", "Z"),))
        self.assertEqual(self.compare()["materials"]["first_vs_source"]["changed_rows"], 2)
        for path in self.paths:
            execute(path, "INSERT INTO materials(id,slug,name_de,updated_at) VALUES (3,'old','Unused','old')")
        with self.assertRaisesRegex(ValueError, "on every row"):
            self.compare()

    def test_legacy_columns_are_optional_individually_but_cannot_appear_or_disappear(self):
        for flags in ((), LEGACY_FIELDS[:1], LEGACY_FIELDS[1:]):
            with self.subTest(flags=flags), tempfile.TemporaryDirectory() as temp:
                paths = [Path(temp) / p.name for p in self.paths]
                snapshots(paths, TRADER_FIELDS + flags)
                summary = probe.verify_seed_table_deltas(*paths, boot_windows=WINDOWS)
                self.assertEqual(len(summary["traders"]["columns"]), 28 + len(flags))
        self.reject_mutation(1, "ALTER TABLE traders DROP COLUMN accepts_pickup", "column contract changed")
        self.reject_mutation(0, "ALTER TABLE traders DROP COLUMN accepts_dropoff", "column contract changed")

    def test_unknown_missing_generated_and_non_v19_columns_fail_closed(self):
        for i in range(3):
            self.reject_mutation(i, "PRAGMA user_version=20", "expected v19")
            self.reject_mutation(i, "ALTER TABLE traders ADD COLUMN surprise TEXT", "column contract")
            self.reject_mutation(i, "ALTER TABLE materials DROP COLUMN description", "column contract")
            self.reject_mutation(i, "ALTER TABLE materials ADD COLUMN computed AS (1)", "column contract")

    def test_unreviewed_declared_type_or_nullability_even_if_constant(self):
        for field in ("notes BLOB NOT NULL DEFAULT ''", "notes TEXT DEFAULT ''"):
            with self.subTest(field=field), tempfile.TemporaryDirectory() as temp:
                paths = [Path(temp) / p.name for p in self.paths]
                snapshots(paths, tuple(field if f.startswith("notes ") else f for f in TRADER_FIELDS))
                with self.assertRaisesRegex(ValueError, "column contract"):
                    probe.verify_seed_table_deltas(*paths, boot_windows=WINDOWS)

    def test_utc_window_edges_are_inclusive_without_nanosecond_truncation(self):
        self.compare(tuple((t, t) for t in TIMES))
        for invalid in (((WINDOWS[0][0], TIMES[0].replace("789+", "788+")), WINDOWS[1]),
                        (WINDOWS[0], (TIMES[1].replace("789+", "790+"), WINDOWS[1][1])),
                        ((WINDOWS[0][0], WINDOWS[1][1]), WINDOWS[1]),
                        (WINDOWS[0][::-1], WINDOWS[1]),
                        (WINDOWS[0], (*WINDOWS[1], TIMES[1]))):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                self.compare(invalid)

    def test_material_time_requires_canonical_utc_nanoseconds(self):
        for stamp in (TIMES[1][:-6] + "Z", TIMES[1][:-6], TIMES[1].replace("+00:00", "+01:00"),
                      TIMES[1].replace("123456789", "123456"), TIMES[1].replace("12-20", "02-31"),
                      TIMES[1] + "\n", TIMES[1].encode()):
            with self.subTest(stamp=stamp):
                self.reject_mutation(2, "UPDATE materials SET updated_at=?", ".+", (stamp,))

    def test_separate_existing_files_only_and_committed_wal_is_read(self):
        source, first, second = self.paths
        alias = first.with_name("alias.db")
        with self.assertRaises(FileNotFoundError):
            probe.verify_seed_table_deltas(source, first, alias, boot_windows=WINDOWS)
        self.assertFalse(alias.exists())
        alias.hardlink_to(first)
        with self.assertRaisesRegex(ValueError, "separate private snapshot"):
            probe.verify_seed_table_deltas(source, first, alias, boot_windows=WINDOWS)
        with closing(sqlite3.connect(second)) as db:
            self.assertEqual(db.execute("PRAGMA journal_mode=WAL").fetchone(), ("wal",))
            db.execute("UPDATE traders SET extra_json='changed' WHERE id=1")
            db.commit()
            self.assertGreater(Path(str(second) + "-wal").stat().st_size, 0)
            with self.assertRaisesRegex(ValueError, "second boot: traders changed"):
                self.compare()


class SeedProbeIntegrationTests(unittest.TestCase):
    """Use main's real backups, archive, comparisons and manifest; no external processes."""

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        out = root / "probe"
        self.manifest = out / "predeploy-probe-manifest.json"
        self.prod = root / "synthetic-source"
        self.prod.mkdir()
        execute(self.prod / "internal.db", "PRAGMA user_version=1")
        self.first, self.second = root / "first.db", root / "second.db"
        other_states = "bb be bw by hb he hh mv ni rp sh sl sn st th".split()
        snapshots((self.prod / "public.db", self.first, self.second), other_slugs=other_states)
        for path in (self.prod / "public.db", self.first, self.second):
            with closing(sqlite3.connect(path)) as db:
                db.executescript("""
                    CREATE TABLE prices (
                        id INTEGER PRIMARY KEY AUTOINCREMENT,
                        trader_id INTEGER NOT NULL REFERENCES traders(id),
                        material_id INTEGER NOT NULL REFERENCES materials(id),
                        variant TEXT NOT NULL DEFAULT '', price REAL NOT NULL,
                        currency TEXT NOT NULL DEFAULT 'EUR', unit TEXT NOT NULL DEFAULT 'EUR/kg',
                        price_kind TEXT NOT NULL DEFAULT 'exact', price_min REAL, price_max REAL,
                        confidence REAL, source_type TEXT NOT NULL DEFAULT 'unbekannt',
                        published INTEGER NOT NULL DEFAULT 0, source_url TEXT NOT NULL DEFAULT '',
                        observed_at TEXT NOT NULL, published_at TEXT, valid_from TEXT, valid_to TEXT,
                        notes TEXT NOT NULL DEFAULT '', extra_json TEXT NOT NULL DEFAULT '{}',
                        ingested_at TEXT NOT NULL
                    );
                    CREATE TABLE current_prices (
                        trader_id INTEGER NOT NULL, material_id INTEGER NOT NULL,
                        variant TEXT NOT NULL DEFAULT '', price_id INTEGER NOT NULL REFERENCES prices(id),
                        updated_at TEXT NOT NULL, PRIMARY KEY (trader_id, material_id, variant)
                    );
                    CREATE TABLE trader_materials (
                        trader_id INTEGER NOT NULL REFERENCES traders(id),
                        material_id INTEGER NOT NULL REFERENCES materials(id),
                        accepts INTEGER NOT NULL DEFAULT 1, conditions TEXT NOT NULL DEFAULT '',
                        valid_from TEXT, valid_to TEXT, observed_at TEXT NOT NULL, updated_at TEXT NOT NULL,
                        PRIMARY KEY (trader_id, material_id)
                    );
                    INSERT INTO prices(id,trader_id,material_id,variant,price,observed_at,ingested_at)
                        VALUES (41,1,1,'grade',2.50,'source','source');
                    INSERT INTO current_prices VALUES (1,1,'grade',41,'source');
                    INSERT INTO trader_materials(trader_id,material_id,observed_at,updated_at)
                        VALUES (1,1,'source','source');
                """)
        self.commit = "a" * 40
        src = out / "src"
        self.catalog_path = "crates/ingestion/src/pipeline.rs"
        self.catalog_export = src / self.catalog_path
        self.catalog_export.parent.mkdir(parents=True)
        self.catalog_blob = b'''const MATERIAL_CATALOG: &[(&str, &str, &str, &str, &str)] = &[
    ("copper", "Kupfer", "sonstige", "EUR/kg", ""),
    ("steel", "Stahl", "sonstige", "EUR/kg", ""),
];
'''
        self.catalog_export.write_bytes(self.catalog_blob)
        build = out / "build"
        self.seed_dir = build / "release/build/schrott-mcp-ingestion-aabbccdd/out/seed_traders"
        self.seed_dir.mkdir(parents=True)
        for state in other_states:
            (self.seed_dir / f"{state}.json").write_text(json.dumps([{"slug": state}]))
        self.payload = self.seed_dir / "nw.json"
        self.payload.write_text('[{"slug":"edit"},{"slug":"keep"}]')
        server, worker = build / "server", build / "worker"
        server.touch()
        worker.touch()
        self.first_count = 1
        self.worker = Mock(return_value={"ok": {"rows": [["edit", None, None] + [""] * 8]}})
        self.read_projection_rows = Mock(wraps=probe.rows_of)
        self.project = Mock(wraps=probe.evaluate_effective_delta)
        state = dict(installed_binary_sha256={}, service_start_timestamp="", target_rows={}, rollout_backup_dirs=[])
        rev_parse = ("git", "-C", str(root), "rev-parse")
        cat_file = ("git", "--no-replace-objects", "-C", str(root), "cat-file")
        git_outputs = {
            (*rev_parse, self.commit): self.commit + "\n",
            (*rev_parse, self.commit + "^{tree}"): "b" * 40 + "\n",
            (*cat_file, "-t", self.commit): b"commit\n",
            (*cat_file, "blob", f"{self.commit}:{self.catalog_path}"): self.catalog_blob,
        }

        def git_output(command, *, text=False):
            output = git_outputs[tuple(command)]
            self.assertEqual(text, isinstance(output, str))
            return output

        git = SimpleNamespace(check_output=git_output, CalledProcessError=CalledProcessError)
        env = patch.dict("os.environ", RELEASE_COMMIT=self.commit)
        env.start()
        self.addCleanup(env.stop)
        mocks = patch.multiple(
            probe, ROOT=root, PROBE=out, PROD=self.prod, PRISTINE=out / "source", DATA=out / "data",
            BUILD=build, SRC=src, SERVER=server, WORKER=worker, subprocess=git,
            probe_target_slugs=Mock(return_value=[]), target_slug_file_block=Mock(return_value={}),
            production_state=Mock(return_value=state), production_fingerprint=Mock(return_value={"sha256": ""}),
            run_format_check=Mock(return_value={}), test_log_block=Mock(return_value={}),
            tree_binding=Mock(return_value={}), boot=self.boot, worker_query=self.worker,
            rows_of=self.read_projection_rows, evaluate_effective_delta=self.project,
        )
        mocks.start()
        self.addCleanup(mocks.stop)

    def boot(self, label, port, data):
        first = label == "first"
        shutil.copyfile(self.first if first else self.second, data / "public.db")
        start, stop = WINDOWS[0 if first else 1]
        return dict(started_utc=start, stopped_utc=stop, seed_rows_written=self.first_count if first else 0)

    def test_manifest_contains_both_deltas_without_granting_a_full_audit(self):
        with redirect_stdout(io.StringIO()):
            self.assertEqual(probe.main(), 0)
        result = json.loads(self.manifest.read_bytes())
        self.assertEqual(result["seed_table_deltas"]["traders"]["sequence_by_phase"], [17, 18, 18])
        self.assertEqual(result["seed_table_deltas"]["materials"]["second_vs_first"]["changed_rows"], 2)
        self.assertEqual(result["effective_delta"]["seed_rows_total"], 17)
        self.assertEqual(len(result["build_binding"]["seed_codegen_files"]), 16)
        self.assertEqual(result["verified_price_history_rows"], 1)
        self.assertEqual(result["verified_price_reference_rows"], {"current_prices": 1, "trader_materials": 1})
        self.assertEqual(result["verified_price_relations"], {
            phase: {"prices": 1, "trader_materials": 1, "current_prices": 1}
            for phase in ("source", "first boot", "second boot")})
        check = result["material_catalog_check"]
        self.assertEqual(check["commit"], self.commit)
        self.assertEqual(check["source_path"], self.catalog_path)
        self.assertEqual(check["source_sha256"], hashlib.sha256(self.catalog_blob).hexdigest())
        self.assertEqual(check["rows_by_phase"], {"source": 2, "first boot": 2, "second boot": 2})
        self.assertIs(check["exported_source_matches_commit"], True)
        self.assertIs(check["all_rows_match_expected_catalog"], True)
        self.assertIs(check["binary_catalog_binding_verified"], False)
        self.assertIs(result["effective_delta"]["full_audit_implemented"], False)
        self.assertIs(result["effective_delta"]["all_changes_explained_by_seed"], False)
        self.worker.assert_called_once()

    def assert_aborted(self, reason):
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(ValueError, reason):
            probe.main()
        self.read_projection_rows.assert_not_called()
        self.project.assert_not_called()
        self.worker.assert_not_called()
        self.assertFalse(self.manifest.exists())

    def mismatch_pointer_in_all_phases(self):
        for path in (self.prod / "public.db", self.first, self.second):
            execute(path, "UPDATE current_prices SET variant='other' WHERE price_id=41")

    def test_stably_mismatched_pointer_aborts_before_projection_worker_or_manifest(self):
        self.mismatch_pointer_in_all_phases()
        self.assert_aborted("source: current_prices has 1 missing or mismatched price links")

    def test_price_history_delta_is_rejected_before_stable_relation_defect(self):
        self.mismatch_pointer_in_all_phases()
        execute(self.first, "UPDATE prices SET notes='temporary' WHERE id=41")
        self.assert_aborted("first boot: price history changed at source ID 41")

    def test_price_reference_delta_is_rejected_before_stable_relation_defect(self):
        self.mismatch_pointer_in_all_phases()
        execute(self.first, "UPDATE current_prices SET updated_at='temporary' WHERE price_id=41")
        self.assert_aborted("first boot: current_prices changed")

    def test_bad_archived_first_state_aborts_before_projection_worker_or_manifest(self):
        execute(self.first, "UPDATE materials SET description='temporary' WHERE id=2")
        self.assert_aborted("first boot: materials")

    def test_unchanged_wrong_catalog_aborts_before_projection_worker_or_manifest(self):
        for path in (self.prod / "public.db", self.first, self.second):
            execute(path, "UPDATE materials SET description='not the seed' WHERE id=2")
        self.assert_aborted("source: material contents differ")

    def test_differing_export_aborts_before_projection_worker_or_manifest(self):
        self.catalog_export.write_bytes(self.catalog_blob + b"// different bytes\n")
        self.assert_aborted("exported material catalog differs")

    def test_catalog_match_does_not_excuse_transient_material_id_change(self):
        execute(self.first, "UPDATE materials SET id=3 WHERE id=2")
        self.assert_aborted("first boot: materials identity mapping changed")

    def test_first_boot_write_counter_must_match_raw_delta(self):
        self.first_count = 0
        self.assert_aborted("seed write count")

    def test_missing_cargo_output_is_not_an_empty_projection(self):
        self.payload.unlink()
        self.assert_aborted("seed output")

    def test_empty_state_output_fails_closed(self):
        (self.seed_dir / "bb.json").write_text('[]')
        self.assert_aborted("seed output")

    def test_unexpected_or_duplicate_seed_data_fails_closed(self):
        self.payload.write_text('[{"slug":"edit"},{"slug":"bb"}]')
        self.assert_aborted("duplicate slug")

    def test_separate_cargo_hash_directory_is_supported(self):
        other = self.seed_dir.parents[2] / "schrott-mcp-ingestion/bbccddee/out/seed_traders"
        other.parent.mkdir(parents=True)
        self.seed_dir.rename(other)
        with redirect_stdout(io.StringIO()):
            self.assertEqual(probe.main(), 0)
        result = json.loads(self.manifest.read_bytes())
        self.assertEqual(result["effective_delta"]["seed_rows_total"], 17)
        self.assertIn("/schrott-mcp-ingestion/bbccddee/", result["build_binding"]["seed_codegen_files"][0]["path"])

    def test_changed_trader_requires_seed_even_for_unprojected_content(self):
        self.payload.write_text('[{"slug":"keep"}]')
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(ValueError, "missing from generated seed"):
            probe.main()
        self.worker.assert_not_called()
        self.assertFalse(self.manifest.exists())

    def test_multiple_cargo_outputs_must_not_be_combined(self):
        other = self.seed_dir.parents[2] / "schrott-mcp-ingestion/bbccddee/out/seed_traders"
        other.mkdir(parents=True)
        (other / "th.json").write_text('[{"slug":"other"}]')
        self.assert_aborted("seed output")


if __name__ == "__main__":
    unittest.main()
