"""Offline synthetic tests for release-cycle input and format guards.

Only extracted startup, format-gate and delta-reader slices execute. Bash runs
restricted with a nonexistent executable path and builtin-only fixtures; the
probe path assignment is instrumented, not used for I/O. The Python slices
receive in-memory manifests through synthetic open functions. No release
cycle, filesystem export, service, network, or Cargo is invoked.
"""

import json
import subprocess
import sys
import unittest
from pathlib import Path


CYCLE = Path(__file__).resolve().parents[1] / "run_cycle.sh"
START = "ROOT=/root/Documents/schrott-mcp\n"
STOP = "# Der **Plattenplatz**"
PATH_EXPORT = "export PATH=/root/.cargo/bin:$PATH\n"
PROBE_ASSIGNMENT = 'PROBE_DIR="$ROOT/target/predeploy-$SHORT"\n'
FORMAT_START = 'python3 - "$PROBE_DIR/predeploy-probe-manifest.json" <<\'PY\'\n'
FORMAT_END = "\nPY\n"
DELTA_START = "DELTA_ROWS=$("
DELTA_END = '\nif [ "$DELTA_ROWS" = "0" ]; then'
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


class RunCycleGuardTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = CYCLE.read_text(encoding="utf-8")
        for boundary in (START, STOP, PATH_EXPORT, PROBE_ASSIGNMENT, FORMAT_START,
                         DELTA_START, DELTA_END):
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
