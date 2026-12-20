"""Offline synthetic tests for release-cycle input and format guards.

Only extracted script sections execute. Startup and branch fixtures run
restricted with a nonexistent executable path. The Python gates receive
in-memory manifests or temporary files in an isolated shell fixture. No
release cycle, filesystem export, service, network, or Cargo is invoked.
"""

import json
import subprocess
import sys
import unittest
from pathlib import Path


CYCLE = Path(__file__).resolve().parents[1] / "run_cycle.sh"
START = "ROOT=/root/Documents/schrott-mcp\n"
STOP = "# Cycle lock:"
PATH_EXPORT = "export PATH=/root/.cargo/bin:/usr/bin:/bin\n"
PROBE_ASSIGNMENT = 'PROBE_DIR="$ROOT/target/predeploy-$SHORT"\n'
FORMAT_START = '/usr/bin/python3 -I - "$PROBE_DIR/predeploy-probe-manifest.json" <<\'PY\'\n'
FORMAT_END = "\nPY\n"
DELTA_START = "DELTA_ROWS=$("
DELTA_END = '\nif [ "$DELTA_ROWS" = "0" ]; then'
DELTA_GATE_ECHO = 'echo "== effective delta assurance gate =="\n'
DELTA_GATE_START = '/usr/bin/python3 -I - "$PROBE_DIR/predeploy-probe-manifest.json" <<\'PYDELTA\'\n'
DELTA_GATE_END = "\nPYDELTA\n"
COMMIT = "0123456789abcdef0123456789abcdef01234567"
ACCEPTED = "SYNTHETIC_STARTUP_ACCEPTED"
PROBE_USED = "SYNTHETIC_PROBE_PATH_USED"
CD_CALLED = "SYNTHETIC_CD_CALLED"
GIT_CALLED = "SYNTHETIC_GIT_CALLED"
GIT_VERIFIED = "SYNTHETIC_GIT_VERIFIED"

STARTUP_FIXTURE = r'''
cd() {
  printf 'SYNTHETIC_CD_CALLED\n' >&2
  [[ $# == 1 && $1 == /root/Documents/schrott-mcp ]] || return 97
}
git() {
  printf 'SYNTHETIC_GIT_CALLED\n' >&2
  if [[ $# == 4 && $1 == rev-parse && $2 == --verify &&
        $3 == --end-of-options && $4 == "$SYNTHETIC_REF^{commit}" ]]; then
    printf 'SYNTHETIC_GIT_VERIFIED\n' >&2
  elif [[ $# != 2 || $1 != rev-parse || $2 != "$SYNTHETIC_REF^{commit}" ]]; then
    printf 'unexpected synthetic git invocation\n' >&2
    return 97
  fi
  printf '%s' "$SYNTHETIC_GIT_OUTPUT"
  return "$SYNTHETIC_GIT_STATUS"
}
'''

FORMAT_FIXTURE = r'''
import builtins
import io
import sys

source = sys.argv[1]
manifest_data = sys.stdin.read()
def synthetic_open(path, *args, **kwargs):
    if path != "/synthetic/predeploy-probe-manifest.json" or args or kwargs:
        raise AssertionError("unexpected open in format gate")
    return io.StringIO(manifest_data)
builtins.open = synthetic_open
sys.argv = ["synthetic-format-gate", "/synthetic/predeploy-probe-manifest.json"]
exec(compile(source, "<extracted-format-gate>", "exec"))
'''

DELTA_SHELL_FIXTURE = r'''
python3() {
  if [[ $# != 3 || $1 != -c ]]; then
    printf 'delta Python must receive source and manifest as separate arguments\n' >&2
    return 97
  fi
  printf 'SYNTHETIC_SOURCE_BEGIN\n%s\nSYNTHETIC_SOURCE_END\n' "$2" >&2
  printf 'SYNTHETIC_ARG_BEGIN\n%s\nSYNTHETIC_ARG_END\n' "$3" >&2
  printf '23\n'
}
PROBE_DIR=$SYNTHETIC_PROBE_DIR
'''

DELTA_BRANCH_FIXTURE = r'''
python3() {
  if [[ $# != 3 || $1 != -c || $2 != "$SYNTHETIC_READER_SOURCE" ||
        $3 != "$SYNTHETIC_PROBE_DIR/predeploy-probe-manifest.json" ]]; then
    printf 'unexpected delta reader invocation\n' >&2
    return 97
  fi
  printf '%s' "$SYNTHETIC_READER_STDOUT"
  return "$SYNTHETIC_READER_STATUS"
}
PROBE_DIR=$SYNTHETIC_PROBE_DIR
'''

DELTA_PYTHON_FIXTURE = r'''
import builtins
import io
import sys

source, manifest_path = sys.argv[1:]
manifest_data = sys.stdin.read()
def synthetic_open(path, *args, **kwargs):
    if path != manifest_path or args or kwargs:
        raise AssertionError("unexpected open in delta reader")
    return io.StringIO(manifest_data)
builtins.open = synthetic_open
sys.argv = ["synthetic-delta-reader", manifest_path]
exec(compile(source, "<extracted-delta-reader>", "exec"))
'''

DELTA_GATE_FIXTURE = r'''
import builtins
import io
import sys

source = sys.argv[1]
manifest_data = sys.stdin.read()
def synthetic_open(path, *args, **kwargs):
    if path != "/synthetic/predeploy-probe-manifest.json" or args or kwargs:
        raise AssertionError("unexpected open in delta gate")
    return io.StringIO(manifest_data)
builtins.open = synthetic_open
sys.argv = ["synthetic-delta-gate", "/synthetic/predeploy-probe-manifest.json"]
exec(compile(source, "<extracted-delta-gate>", "exec"))
'''


class RunCycleGuardTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = CYCLE.read_text(encoding="utf-8")
        for boundary in (START, STOP, PATH_EXPORT, PROBE_ASSIGNMENT, FORMAT_START,
                         DELTA_START, DELTA_END, DELTA_GATE_ECHO, DELTA_GATE_START,
                         DELTA_GATE_END):
            if source.count(boundary) != 1:
                raise AssertionError(f"fixture boundary must be unique: {boundary!r}")
        start = source.index(START)
        stop = source.index(STOP)
        if start >= stop:
            raise AssertionError("startup must precede the disk preflight")
        startup = source[start:stop]
        if startup.count(PATH_EXPORT) != 1 or startup.count(PROBE_ASSIGNMENT) != 1:
            raise AssertionError("startup fixture must retain path boundaries")
        # Restricted Bash rejects PATH assignment; preserve a dead executable
        # path instead. The marker detects every construction of the probe path.
        cls.startup = startup.replace(PATH_EXPORT, "# synthetic PATH stays empty\n")
        cls.startup = cls.startup.replace(
            PROBE_ASSIGNMENT,
            f"printf '{PROBE_USED}\\n' >&2\n" + PROBE_ASSIGNMENT,
        )
        format_start = source.index(FORMAT_START) + len(FORMAT_START)
        format_end = source.index(FORMAT_END, format_start)
        cls.format_gate = source[format_start:format_end]
        delta_start = source.index(DELTA_START)
        delta_end = source.index(DELTA_END, delta_start)
        cls.delta_reader = source[delta_start:delta_end]
        gate_echo = source.index(DELTA_GATE_ECHO)
        gate_start = source.index(DELTA_GATE_START, gate_echo) + len(DELTA_GATE_START)
        gate_end = source.index(DELTA_GATE_END, gate_start)
        cls.delta_gate = source[gate_start:gate_end]
        probe = source.index('/usr/bin/python3 -I "$PROBE_DIR/probe_release.py"')
        if not (probe < format_start < format_end < gate_echo < gate_start < gate_end < delta_start):
            raise AssertionError("delta gate must run after the probe/format gate and before delta reader")
        for marker in ('echo "== release-pinned wave E expectations =="',
                       "scripts/release/make_wave_e_expectations.py",
                       "scripts/release/install_wave_e_verifier.py",
                       "scripts/release/pin_digests.py",
                       "scripts/make_release_delta_expectations.py",
                       "scripts/install_release_delta_verifier.py",
                       "scripts/release/pin_pending_corrections.py"):
            if not gate_end < source.index(marker):
                raise AssertionError(f"delta gate must run before {marker}")
        gate_shell_end = source.index(DELTA_GATE_END, gate_echo) + len(DELTA_GATE_END)
        cls.delta_gate_shell = source[gate_echo:gate_shell_end]
        cls.launcher = source[:start]

    def run_startup(self, short, *, git_output=COMMIT + "\n", git_status=0,
                    ref="HEAD"):
        env = {
            "PATH": "/nonexistent-synthetic-guard-path",
            "LC_ALL": "C",
            "SYNTHETIC_REF": ref,
            "SYNTHETIC_GIT_OUTPUT": git_output,
            "SYNTHETIC_GIT_STATUS": str(git_status),
        }
        return subprocess.run(
            ["/bin/bash", "--noprofile", "--norc", "--restricted", "-c",
             "set -euo pipefail\n" + STARTUP_FIXTURE + self.startup
             + f"\nprintf '{ACCEPTED}\\n'\n", "synthetic-cycle", ref, short,
             "/synthetic/slugs.json"],
            env=env, capture_output=True, text=True, timeout=5,
        )

    def assert_startup_rejected_before_path(self, result):
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertNotIn(ACCEPTED, result.stdout)
        self.assertNotIn(PROBE_USED, result.stderr)

    def test_invalid_short_fails_before_path_git_and_directory_change(self):
        invalid = [
            "", "0", "012345", "0" * 41, "012345g", "ABCDEF0", "abcdefA",
            "0123456/../other", "../0123456", "0123456/", "0123456 ",
            " 0123456", "0123456\t", "0123456\nnext", "0123456'",
            "0123456'; print('injected'); #", "0123456; echo injected",
            "$(echo injected)", "`echo injected`", "-0123456", "０１２３４５６",
        ]
        for short in invalid:
            with self.subTest(short=repr(short)):
                result = self.run_startup(short)
                self.assert_startup_rejected_before_path(result)
                self.assertNotIn(CD_CALLED, result.stderr)
                self.assertNotIn(GIT_CALLED, result.stderr)

    def test_every_valid_prefix_length_is_accepted_after_resolution(self):
        for length in range(7, 41):
            with self.subTest(length=length):
                result = self.run_startup(COMMIT[:length])
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn(GIT_VERIFIED, result.stderr)
                self.assertIn(PROBE_USED, result.stderr)
                self.assertIn(ACCEPTED, result.stdout)
                self.assertLess(result.stderr.index(GIT_CALLED),
                                result.stderr.index(PROBE_USED))

    def test_valid_hex_that_is_not_the_entire_commit_prefix_is_rejected(self):
        for short in ("abcdef0", COMMIT[:7] + "f", COMMIT[:-1] + "8"):
            with self.subTest(short=short):
                result = self.run_startup(short)
                self.assert_startup_rejected_before_path(result)
                self.assertIn(GIT_CALLED, result.stderr)

    def test_failed_or_malformed_git_resolution_fails_explicitly_before_path(self):
        cases = [
            (1, COMMIT + "\n"), (7, ""),
            (0, ""), (0, COMMIT[:-1] + "\n"), (0, COMMIT + "0\n"),
            (0, COMMIT.upper() + "\n"), (0, "g" + COMMIT[1:] + "\n"),
            (0, " " + COMMIT + "\n"), (0, COMMIT + " \n"),
            (0, COMMIT[:20] + "\n" + COMMIT[20:] + "\n"),
            (0, COMMIT + "'; echo injected\n"),
        ]
        for status, output in cases:
            with self.subTest(status=status, output=repr(output)):
                result = self.run_startup(COMMIT[:7], git_output=output,
                                          git_status=status)
                self.assert_startup_rejected_before_path(result)
                self.assertIn(GIT_CALLED, result.stderr)
                self.assertIn("COMMIT:", result.stdout + result.stderr)

    def test_candidate_ref_is_peeled_and_not_interpreted_as_git_options(self):
        result = self.run_startup(COMMIT[:7], ref="--synthetic-option")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(GIT_VERIFIED, result.stderr)
        self.assertIn(ACCEPTED, result.stdout)

    def delta_python_invocation(self):
        probe_dir = "/synthetic/probe's release #1"
        manifest_path = probe_dir + "/predeploy-probe-manifest.json"
        env = {
            "PATH": "/nonexistent-synthetic-guard-path",
            "LC_ALL": "C",
            "SYNTHETIC_PROBE_DIR": probe_dir,
        }
        shell_result = subprocess.run(
            ["/bin/bash", "--noprofile", "--norc", "--restricted", "-c",
             "set -euo pipefail\n" + DELTA_SHELL_FIXTURE + self.delta_reader
             + '\nprintf "SYNTHETIC_DELTA_ROWS=%s\\n" "$DELTA_ROWS"\n'],
            env=env, capture_output=True, text=True, timeout=5,
        )
        self.assertEqual(shell_result.returncode, 0,
                         shell_result.stdout + shell_result.stderr)
        self.assertIn("SYNTHETIC_DELTA_ROWS=23\n", shell_result.stdout)
        source = shell_result.stderr.split("SYNTHETIC_SOURCE_BEGIN\n", 1)[1].split(
            "\nSYNTHETIC_SOURCE_END\n", 1)[0]
        arg = shell_result.stderr.split("SYNTHETIC_ARG_BEGIN\n", 1)[1].split(
            "\nSYNTHETIC_ARG_END\n", 1)[0]
        self.assertEqual(arg, manifest_path)
        self.assertNotIn(probe_dir, source)
        return source, arg, env

    def run_delta_json(self, manifest_json):
        source, arg, env = self.delta_python_invocation()
        result = subprocess.run(
            [sys.executable, "-I", "-c", DELTA_PYTHON_FIXTURE, source, arg],
            input=manifest_json, env=env, capture_output=True, text=True, timeout=5,
        )
        return source, env, result

    def replay_delta_branch(self, source, env, reader_result):
        # Replay the extracted reader's stdout/status through the actual shell
        # assignment and condition. Branch bodies are builtin-only sentinels.
        env = dict(env, SYNTHETIC_READER_SOURCE=source,
                   SYNTHETIC_READER_STDOUT=reader_result.stdout,
                   SYNTHETIC_READER_STATUS=str(reader_result.returncode))
        return subprocess.run(
            ["/bin/bash", "--noprofile", "--norc", "--restricted", "-c",
             "set -euo pipefail\n" + DELTA_BRANCH_FIXTURE + self.delta_reader
             + DELTA_END + "\nprintf 'SYNTHETIC_SKIP_BRANCH\\n'\nelse\n"
             + "printf 'SYNTHETIC_GENERATE_BRANCH\\n'\nfi\n"],
            env=env, capture_output=True, text=True, timeout=5,
        )

    def assert_delta_rejected_before_branches(self, manifest_json):
        source, env, reader = self.run_delta_json(manifest_json)
        branch = self.replay_delta_branch(source, env, reader)
        detail = (f"reader status={reader.returncode}, stdout={reader.stdout!r}; "
                  f"branch status={branch.returncode}, stdout={branch.stdout!r}")
        self.assertNotEqual(reader.returncode, 0, detail)
        self.assertEqual(reader.stdout, "", detail)
        self.assertNotEqual(branch.returncode, 0, detail)
        self.assertNotIn("SYNTHETIC_SKIP_BRANCH", branch.stdout)
        self.assertNotIn("SYNTHETIC_GENERATE_BRANCH", branch.stdout)

    def test_delta_reader_passes_quote_space_and_hash_path_as_data(self):
        _, _, result = self.run_delta_json(
            json.dumps({"effective_delta": {"changed_trader_count": 23}}))
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(result.stdout, "23\n")

    def test_delta_reader_rejects_string_zero_before_skip(self):
        self.assert_delta_rejected_before_branches(
            '{"effective_delta":{"changed_trader_count":"0"}}')

    def test_delta_reader_rejects_invalid_values_before_either_branch(self):
        invalid_values = [
            "1", "", False, True, 0.0, -0.0, 1.0, -1, None,
            [], [0], {}, {"count": 0},
        ]
        for value in invalid_values:
            with self.subTest(value=value):
                manifest = {"effective_delta": {"changed_trader_count": value}}
                self.assert_delta_rejected_before_branches(json.dumps(manifest))
        malformed = [
            "", "{", '{"effective_delta":{"changed_trader_count":0}',
            "null", "[]", "{}", '{"effective_delta":null}',
            '{"effective_delta":[]}', '{"effective_delta":"invalid"}',
            '{"effective_delta":{}}',
        ]
        for manifest_json in malformed:
            with self.subTest(manifest=manifest_json):
                self.assert_delta_rejected_before_branches(manifest_json)

    def test_delta_reader_valid_counts_select_expected_branch(self):
        for count in (0, 1, 23, 2**64):
            with self.subTest(count=count):
                manifest = {"effective_delta": {"changed_trader_count": count}}
                source, env, reader = self.run_delta_json(json.dumps(manifest))
                self.assertEqual(reader.returncode, 0, reader.stdout + reader.stderr)
                self.assertEqual(reader.stdout, f"{count}\n")
                branch = self.replay_delta_branch(source, env, reader)
                self.assertEqual(branch.returncode, 0, branch.stdout + branch.stderr)
                expected = ("SYNTHETIC_SKIP_BRANCH\n" if count == 0
                            else "SYNTHETIC_GENERATE_BRANCH\n")
                self.assertEqual(branch.stdout, expected)

    def run_delta_gate_json(self, manifest_json):
        return subprocess.run(
            [sys.executable, "-I", "-c", DELTA_GATE_FIXTURE, self.delta_gate],
            input=manifest_json, env={"PATH": "/nonexistent-synthetic-guard-path", "LC_ALL": "C"},
            capture_output=True, text=True, timeout=5,
        )

    @staticmethod
    def delta_gate_manifest(**overrides):
        delta = {
            "seed_rows_total": 1,
            "seed_rows_with_clear_fields": 0,
            "changed_trader_count": 1,
            "changed_rows": [{"slug": "ni-test-example", "fields": ["street"]}],
            "changed_field_row_counts": {"street": 1},
            "unexplained_changes": [],
            "partial_projected_seed_check_ok": True,
            "partial_projected_seed_check_scope": (
                "partial projected check; notes, extra_json, updated_at and tables excluded"),
            "full_audit_implemented": True,
            "all_changes_explained_by_seed": True,
        }
        delta.update(overrides)
        return {
            **{phase + "_boot": {
                "label": phase, "seed_rows_written": int(phase == "first"),
                "health_response": '{"ok":true,"service":"schrott-mcp"}', "health_ok": True,
                "health_http_status": 200, "terminated_by_probe_sigterm": True, "exit_code": -15,
                "listener_address": f"127.0.0.1:{port}",
            } for phase, port in (("first", 46971), ("second", 46972))},
            "verified_trader_identities": 2,
            "verified_price_history_rows": 3,
            "verified_price_reference_rows": {"current_prices": 4, "trader_materials": 5},
            "source_counts": {"traders": 2, "prices": 3, "current_prices": 4, "trader_materials": 5},
            "after_first_boot_counts": {"traders": 2, "prices": 3, "current_prices": 4, "trader_materials": 5},
            "after_second_boot_counts": {"traders": 2, "prices": 3, "current_prices": 4, "trader_materials": 5},
            "effective_delta": delta,
            "clear_directive_check": {
                "cleared_rows_checked": 0, "violations": [], "all_clears_applied": True,
            },
        }

    def run_delta_gate(self, manifest):
        return self.run_delta_gate_json(json.dumps(manifest))

    def assert_delta_gate_rejected(self, manifest):
        result = self.run_delta_gate(manifest)
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("DELTA-GATE FEHLGESCHLAGEN", result.stdout + result.stderr)
        self.assertNotIn("DELTA-GATE OK", result.stdout + result.stderr)

    def test_delta_gate_accepts_only_consistent_full_audit_evidence(self):
        result = self.run_delta_gate(self.delta_gate_manifest())
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("DELTA-GATE OK (changed_trader_count 1)", result.stdout)
        empty = self.delta_gate_manifest(changed_trader_count=0, changed_rows=[],
                                         changed_field_row_counts={})
        result = self.run_delta_gate(empty)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_delta_gate_rejects_missing_mistyped_false_and_contradictory_evidence(self):
        cases = [
            {},
            {"effective_delta": None},
            {"effective_delta": []},
            {"effective_delta": {}},
            self.delta_gate_manifest(changed_trader_count="1"),
            self.delta_gate_manifest(changed_trader_count=True),
            self.delta_gate_manifest(changed_trader_count=1.0),
            self.delta_gate_manifest(changed_trader_count=-1),
            self.delta_gate_manifest(changed_rows=[]),
            self.delta_gate_manifest(changed_rows=[{"slug": "ni-test-example"}]),
            self.delta_gate_manifest(changed_rows=[{"slug": " ", "fields": ["street"]}]),
            self.delta_gate_manifest(changed_rows=[{"slug": "ni-test-example", "fields": ["slug"]}],
                                     changed_field_row_counts={"slug": 1}),
            self.delta_gate_manifest(changed_rows=[{"slug": "ni-test-example", "fields": "street"}]),
            self.delta_gate_manifest(changed_rows=[{"slug": "ni-test-example", "fields": []}],
                                     changed_field_row_counts={}),
            self.delta_gate_manifest(
                changed_rows=[{"slug": "ni-test-example", "fields": ["__new_row__"]}],
                changed_field_row_counts={"__new_row__": 1}),
            self.delta_gate_manifest(changed_field_row_counts={"city": 1}),
            self.delta_gate_manifest(changed_field_row_counts={"street": "1"}),
            self.delta_gate_manifest(
                changed_rows=[{"slug": "ni-test-example",
                               "fields": ["street", "street"]}],
                changed_field_row_counts={"street": 2}),
            self.delta_gate_manifest(
                changed_rows=[{"slug": "ni-test-example", "fields": [""]}],
                changed_field_row_counts={"": 1}),
            self.delta_gate_manifest(
                changed_rows=[{"slug": "ni-test-example", "fields": ["invented"]}],
                changed_field_row_counts={"invented": 1}),
            self.delta_gate_manifest(partial_projected_seed_check_scope=""),
            self.delta_gate_manifest(unexplained_changes=[
                {"slug": "ni-other", "field": "street"}]),
            self.delta_gate_manifest(changed_rows=[
                {"slug": "ni-test-example", "fields": ["street"]},
                {"slug": "ni-test-example", "fields": ["city"]},
            ], changed_trader_count=2, seed_rows_total=2,
                changed_field_row_counts={"street": 1, "city": 1}),
            self.delta_gate_manifest(unexplained_changes=[
                {"slug": "ni-test-example", "field": "street"}]),
            self.delta_gate_manifest(unexplained_changes="none"),
            self.delta_gate_manifest(partial_projected_seed_check_ok=False),
            self.delta_gate_manifest(partial_projected_seed_check_ok="true"),
            self.delta_gate_manifest(all_changes_explained_by_seed=False),
            self.delta_gate_manifest(all_changes_explained_by_seed=None),
            self.delta_gate_manifest(full_audit_implemented=False),
            self.delta_gate_manifest(full_audit_implemented="false"),
        ]
        missing = self.delta_gate_manifest()
        del missing["effective_delta"]["full_audit_implemented"]
        cases.append(missing)
        missing = self.delta_gate_manifest()
        del missing["effective_delta"]["partial_projected_seed_check_ok"]
        cases.append(missing)
        missing = self.delta_gate_manifest()
        del missing["effective_delta"]["all_changes_explained_by_seed"]
        cases.append(missing)
        missing = self.delta_gate_manifest()
        del missing["effective_delta"]["changed_field_row_counts"]
        cases.append(missing)
        missing = self.delta_gate_manifest()
        del missing["effective_delta"]["partial_projected_seed_check_scope"]
        cases.append(missing)
        for manifest in cases:
            with self.subTest(manifest=json.dumps(manifest)):
                self.assert_delta_gate_rejected(manifest)
        for manifest_json in ("", "{", "null", "[]"):
            with self.subTest(manifest_json=manifest_json):
                result = self.run_delta_gate_json(manifest_json)
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("DELTA-GATE FEHLGESCHLAGEN", result.stdout + result.stderr)
        valid = json.dumps(self.delta_gate_manifest())
        duplicate = valid.replace('"full_audit_implemented": true',
                                  '"full_audit_implemented": false, "full_audit_implemented": true')
        with self.subTest(manifest_json="duplicate keys"):
            result = self.run_delta_gate_json(duplicate)
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("DELTA-GATE FEHLGESCHLAGEN", result.stdout + result.stderr)
        nan_manifest = '{"extra":NaN,' + valid[1:]
        with self.subTest(manifest_json="NaN constant"):
            result = self.run_delta_gate_json(nan_manifest)
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("DELTA-GATE FEHLGESCHLAGEN", result.stdout + result.stderr)

    def test_delta_gate_requires_identities_verified_across_both_boots(self):
        for key in ("verified_trader_identities", "source_counts", "after_first_boot_counts",
                    "after_second_boot_counts"):
            bad = self.delta_gate_manifest()
            del bad[key]
            self.assert_delta_gate_rejected(bad)
            for value in (0, 1, True, 2.0, None):
                with self.subTest(key=key, value=value):
                    bad = self.delta_gate_manifest()
                    if key == "verified_trader_identities":
                        bad[key] = value
                    else:
                        bad[key]["traders"] = value
                    self.assert_delta_gate_rejected(bad)

    def test_price_history_comparison_must_cover_all_three_counts(self):
        for phase in (None, "source_counts", "after_first_boot_counts", "after_second_boot_counts"):
            for value in (None, 0, 2, True, 3.0, "3"):
                with self.subTest(phase=phase, value=value):
                    manifest = self.delta_gate_manifest()
                    record = manifest[phase] if phase else manifest
                    key = "prices" if phase else "verified_price_history_rows"
                    if value is None:
                        del record[key]
                    else:
                        record[key] = value
                    self.assert_delta_gate_rejected(manifest)

    def test_delta_gate_requires_reference_comparison_evidence(self):
        manifest = self.delta_gate_manifest()
        del manifest["verified_price_reference_rows"]
        self.assert_delta_gate_rejected(manifest)

    def test_reference_comparison_must_cover_both_tables_in_all_phases(self):
        phases = ("verified_price_reference_rows", "source_counts", "after_first_boot_counts",
                  "after_second_boot_counts")
        for table in ("current_prices", "trader_materials"):
            for phase in phases:
                for value in (None, 0, 1, True, 4.0, "4"):
                    with self.subTest(table=table, phase=phase, value=value):
                        manifest = self.delta_gate_manifest()
                        if value is None:
                            del manifest[phase][table]
                        else:
                            manifest[phase][table] = value
                        self.assert_delta_gate_rejected(manifest)
            # Agreement alone is insufficient: only positive JSON integers count.
            for value in (0, -1, True, 4.0, "4"):
                with self.subTest(table=table, all_phases=value):
                    manifest = self.delta_gate_manifest()
                    for phase in phases:
                        manifest[phase][table] = value
                    self.assert_delta_gate_rejected(manifest)
        manifest = self.delta_gate_manifest()
        manifest["verified_price_reference_rows"]["other"] = 1
        self.assert_delta_gate_rejected(manifest)

    def test_identity_count_does_not_substitute_for_successful_boots(self):
        for phase in ("first", "second"):
            key = phase + "_boot"
            bad = self.delta_gate_manifest()
            del bad[key]
            self.assert_delta_gate_rejected(bad)
            for field, value in (("label", "other"), ("seed_rows_written", None),
                                 ("seed_rows_written", True), ("seed_rows_written", -1),
                                 ("health_ok", False), ("health_http_status", 500),
                                 ("listener_address", None), ("health_http_status", 200.0),
                                 ("health_response", '{"ok":false,"ok":true,"service":"schrott-mcp"}'),
                                 ("health_response", '{"ok":false,"service":"schrott-mcp"}'),
                                 ("health_response", '{"ok":true,"service":"other"}'),
                                 ("terminated_by_probe_sigterm", False), ("exit_code", 1),
                                 ("exit_code", -9)):
                with self.subTest(phase=phase, field=field, value=value):
                    bad = self.delta_gate_manifest()
                    bad[key][field] = value
                    self.assert_delta_gate_rejected(bad)
        bad = self.delta_gate_manifest()
        bad["second_boot"]["seed_rows_written"] = 1
        self.assert_delta_gate_rejected(bad)
        bad = self.delta_gate_manifest()
        bad["first_boot"]["seed_rows_written"] = 2  # fixture contains only one seed row
        self.assert_delta_gate_rejected(bad)

    def test_delta_gate_requires_consistent_seed_and_clear_counts(self):
        for overrides in ({"seed_rows_total": False}, {"seed_rows_total": 0},
                          {"seed_rows_total": 1.0}, {"seed_rows_with_clear_fields": -1},
                          {"seed_rows_with_clear_fields": 1}, {"seed_rows_with_clear_fields": 2},
                          {"seed_rows_with_clear_fields": False}):
            with self.subTest(overrides=overrides):
                self.assert_delta_gate_rejected(self.delta_gate_manifest(**overrides))
        for key in ("seed_rows_total", "seed_rows_with_clear_fields"):
            missing = self.delta_gate_manifest()
            del missing["effective_delta"][key]
            self.assert_delta_gate_rejected(missing)
        missing = self.delta_gate_manifest()
        del missing["clear_directive_check"]
        self.assert_delta_gate_rejected(missing)
        for overrides in ({"all_clears_applied": False}, {"all_clears_applied": 1},
                          {"violations": [{}]}, {"cleared_rows_checked": False}):
            with self.subTest(overrides=overrides):
                bad = self.delta_gate_manifest()
                bad["clear_directive_check"].update(overrides)
                self.assert_delta_gate_rejected(bad)
        good = self.delta_gate_manifest(seed_rows_with_clear_fields=1)
        good["clear_directive_check"]["cleared_rows_checked"] = 1
        self.assertEqual(self.run_delta_gate(good).returncode, 0)

    def test_delta_gate_shell_ignores_imported_python3_function(self):
        import tempfile

        fake = '() { printf "DELTA-GATE OK fake\\n"; }'
        env = {"PATH": "/nonexistent-synthetic-guard-path", "LC_ALL": "C",
               "BASH_FUNC_python3%%": fake}
        with tempfile.TemporaryDirectory() as name:
            probe_dir = Path(name)
            env["PROBE_DIR"] = str(probe_dir)
            command = "set -euo pipefail\n" + self.delta_gate_shell
            missing = subprocess.run(
                ["/bin/bash", "--noprofile", "--norc", "-c", command],
                env=env, capture_output=True, text=True, timeout=5)
            self.assertNotEqual(missing.returncode, 0, missing.stdout + missing.stderr)
            self.assertIn("DELTA-GATE FEHLGESCHLAGEN", missing.stdout + missing.stderr)
            self.assertNotIn("DELTA-GATE OK fake", missing.stdout + missing.stderr)
            (probe_dir / "predeploy-probe-manifest.json").write_text(
                json.dumps(self.delta_gate_manifest()), encoding="utf-8")
            valid = subprocess.run(
                ["/bin/bash", "--noprofile", "--norc", "-c", command],
                env=env, capture_output=True, text=True, timeout=5)
            self.assertEqual(valid.returncode, 0, valid.stdout + valid.stderr)
            self.assertIn("DELTA-GATE OK (changed_trader_count 1)", valid.stdout)
            self.assertNotIn("DELTA-GATE OK fake", valid.stdout + valid.stderr)

    def test_clean_launcher_and_gate_with_inherited_environment(self):
        import tempfile

        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            script = root / "cycle.sh"
            script.write_text(
                self.launcher
                + '[[ $- == *p* && ! -v SYNTHETIC_CALLER && ! -v SCHROTT_CYCLE_CLEAN_ENV ]]\n'
                + '[[ $PATH == /usr/bin:/bin && $1 == "test arg" ]]\n'
                + 'if declare -F python3; then exit 90; fi\n'
                + 'PROBE_DIR=$2\n' + self.delta_gate_shell
                + 'echo SYNTHETIC_AFTER_GATE\n', encoding="utf-8")
            script.chmod(0o700)
            env = {
                "PATH": "/nonexistent-synthetic-guard-path",
                "SYNTHETIC_CALLER": "1", "SCHROTT_CYCLE_CLEAN_ENV": "1",
                "BASH_FUNC_python3%%": "() { return 97; }",
            }
            manifest = root / "predeploy-probe-manifest.json"
            for prefix in ([], ["/bin/bash"]):
                with self.subTest(prefix=prefix):
                    command = [*prefix, str(script), "test arg", str(root)]
                    manifest.unlink(missing_ok=True)
                    for data in (None, self.delta_gate_manifest(full_audit_implemented=False)):
                        if data is not None:
                            manifest.write_text(json.dumps(data), encoding="utf-8")
                        bad = subprocess.run(command, env=env, capture_output=True, text=True, timeout=10)
                        self.assertNotEqual(bad.returncode, 0, bad.stdout + bad.stderr)
                        self.assertIn("DELTA-GATE FEHLGESCHLAGEN", bad.stdout + bad.stderr)
                        self.assertNotIn("SYNTHETIC_AFTER_GATE", bad.stdout)
                    manifest.write_text(json.dumps(self.delta_gate_manifest()), encoding="utf-8")
                    good = subprocess.run(command, env=env, capture_output=True, text=True, timeout=10)
                    self.assertEqual(good.returncode, 0, good.stdout + good.stderr)
                    self.assertIn("DELTA-GATE OK (changed_trader_count 1)", good.stdout)
                    self.assertIn("SYNTHETIC_AFTER_GATE", good.stdout)

    def run_format_json(self, manifest_json):
        return subprocess.run(
            [sys.executable, "-I", "-c", FORMAT_FIXTURE, self.format_gate],
            input=manifest_json,
            env={"PATH": "/nonexistent-synthetic-guard-path", "LC_ALL": "C"},
            capture_output=True, text=True, timeout=5,
        )

    def run_format_gate(self, manifest):
        return self.run_format_json(json.dumps(manifest))

    @staticmethod
    def manifest(fmt):
        return {"build_binding": {"format_check": fmt}}

    def test_format_accepts_only_boolean_true_and_numeric_zero(self):
        for zero in (0, 0.0, -0.0):
            with self.subTest(zero=zero):
                result = self.run_format_gate(self.manifest(
                    {"passed": True, "exit_code": zero}))
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("FORMAT-GATE OK", result.stdout)
        for number in ("0e-400", "-0e+999", "0.000e-400"):
            with self.subTest(number=number):
                manifest_json = ('{"build_binding":{"format_check":'
                                 '{"passed":true,"exit_code":' + number + '}}}')
                result = self.run_format_json(manifest_json)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("FORMAT-GATE OK", result.stdout)

    def test_format_rejects_nonzero_numbers_that_float_would_underflow(self):
        for number in ("1e-400", "-1e-400", "0." + "0" * 400 + "1"):
            with self.subTest(number=number):
                manifest_json = ('{"build_binding":{"format_check":'
                                 '{"passed":true,"exit_code":' + number + '}}}')
                result = self.run_format_json(manifest_json)
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertNotIn("FORMAT-GATE OK", result.stdout)

    def test_format_rejects_missing_truthy_and_inconsistent_values(self):
        formats = [
            {}, {"exit_code": 0}, {"passed": True},
            {"passed": False, "exit_code": 0},
            {"passed": 1, "exit_code": 0},
            {"passed": 1.0, "exit_code": 0},
            {"passed": "true", "exit_code": 0},
            {"passed": [True], "exit_code": 0},
            {"passed": True, "exit_code": None},
            {"passed": True, "exit_code": False},
            {"passed": True, "exit_code": True},
            {"passed": True, "exit_code": 1},
            {"passed": True, "exit_code": -1},
            {"passed": True, "exit_code": 0.5},
            {"passed": True, "exit_code": "0"},
            {"passed": True, "exit_code": "0.0"},
            {"passed": True, "exit_code": []},
            {"passed": True, "exit_code": {}},
            {"passed": True, "exit_code": float("nan")},
            {"passed": True, "exit_code": float("inf")},
        ]
        manifests = [
            {}, [], {"build_binding": {}}, {"build_binding": "invalid"},
            self.manifest(None), self.manifest("invalid"), self.manifest(True),
        ]
        manifests.extend(self.manifest(fmt) for fmt in formats)
        for manifest in manifests:
            with self.subTest(manifest=manifest):
                result = self.run_format_gate(manifest)
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertNotIn("FORMAT-GATE OK", result.stdout)


if __name__ == "__main__":
    unittest.main()
