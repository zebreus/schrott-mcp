#!/usr/bin/env python3
"""Shared fail-closed scheduler-provenance primitives for release scripts.

This module uses only the standard library. The rollout mechanics load it
from separately pinned source bytes; the disabled post-rollout CLI does not
load it. It never opens a database itself: callers pass a
read-only connection (``mode=ro`` plus ``PRAGMA query_only=ON``) created by
their own code.

Contract enforced here:

* ``ingestion_runs`` must carry both ``trigger_kind`` and the nullable
  ``scheduler_invocation`` column.  A missing column (old schema) is a hard
  error, never a fallback.
* Only a row with ``trigger_kind = 'scheduler'`` and a canonical
  ``scheduler_invocation`` (32 lowercase hex digits, not all zero) equal to
  the independently determined invocation of the activation under test can
  qualify.  ``forced`` / ``manual`` / ``unknown`` rows (which carry NULL
  ``scheduler_invocation``) never qualify.
* Terminal statuses are exactly the pre-existing allowlist
  ``ok`` / ``partial`` / ``warning``.
* UTC instants are parsed and compared exactly, including up to nine
  fractional digits (nanoseconds).  No ``julianday()`` rounding is used.
"""

import re
from datetime import datetime, timedelta, timezone

TERMINAL_STATUSES = ("ok", "partial", "warning")
RUN_COLUMNS = ("id", "started_at", "finished_at", "status",
               "trigger_kind", "scheduler_invocation")
PROOF_SCHEMA_VERSION = 2

_INVOCATION_RE = re.compile(r"[0-9a-f]{32}")
_SHA256_RE = re.compile(r"[0-9a-f]{64}")
_INSTANT_RE = re.compile(
    r"([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})"
    r"(?:\.([0-9]{1,9}))?(Z|\+00:00)")
_EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)


class ProvenanceError(ValueError):
    """A fixed, non-secret diagnostic: the scheduler proof is invalid."""


def require_canonical_invocation(value, label="scheduler_invocation"):
    if (not isinstance(value, str) or _INVOCATION_RE.fullmatch(value) is None
            or value == "0" * 32):
        raise ProvenanceError(
            f"{label} must be a canonical nonzero 32-digit lowercase hex invocation id")
    return value


def require_sha256(value, label):
    if not isinstance(value, str) or _SHA256_RE.fullmatch(value) is None:
        raise ProvenanceError(f"{label} must be a lowercase SHA-256 digest")
    return value


def parse_utc_instant_ns(value, label):
    """Return the exact nanoseconds-since-epoch for a UTC RFC3339 instant.

    Accepts only ``Z`` or ``+00:00`` with zero to nine fractional digits and
    a real calendar instant.  Anything else raises :class:`ProvenanceError`.
    """
    if not isinstance(value, str):
        raise ProvenanceError(f"{label} must be an ISO 8601 UTC instant string")
    match = _INSTANT_RE.fullmatch(value)
    if match is None:
        raise ProvenanceError(f"{label} must be an ISO 8601 UTC instant (Z or +00:00)")
    year, month, day, hour, minute, second = (int(match.group(i)) for i in range(1, 7))
    fraction = match.group(7) or ""
    padded = (fraction + "000000000")[:9]
    microsecond = int(padded[:6])
    extra_ns = int(padded[6:])
    try:
        instant = datetime(year, month, day, hour, minute, second, microsecond,
                           tzinfo=timezone.utc)
    except ValueError:
        raise ProvenanceError(f"{label} is not a valid UTC instant") from None
    delta = instant - _EPOCH
    return ((delta.days * 86400 + delta.seconds) * 1_000_000_000
            + delta.microseconds * 1000 + extra_ns)


def format_utc_instant_ns(value_ns):
    """Format exact epoch nanoseconds as a nine-fraction-digit UTC instant."""
    if isinstance(value_ns, bool) or not isinstance(value_ns, int):
        raise ProvenanceError("instant must be integer nanoseconds")
    seconds, rem = divmod(value_ns, 1_000_000_000)
    instant = _EPOCH + timedelta(seconds=seconds)
    return f"{instant:%Y-%m-%dT%H:%M:%S}.{rem:09d}+00:00"


def _is_int(value):
    return isinstance(value, int) and not isinstance(value, bool)


def require_run_schema(conn):
    """Fail closed unless both provenance columns exist on ingestion_runs."""
    try:
        rows = conn.execute("PRAGMA table_info(ingestion_runs)").fetchall()
    except Exception:
        raise ProvenanceError("scheduler provenance schema is unavailable") from None
    columns = []
    for row in rows:
        values = tuple(row)
        if len(values) >= 2:
            columns.append(values[1])
    if "trigger_kind" not in columns or "scheduler_invocation" not in columns:
        raise ProvenanceError("scheduler provenance schema is unavailable")
    return columns


def _row_dict(row):
    values = tuple(row)
    if len(values) != len(RUN_COLUMNS):
        raise ProvenanceError("ingestion run row has unexpected shape")
    return dict(zip(RUN_COLUMNS, values))


def fetch_runs_after(conn, baseline_id):
    """Read all runs after *baseline_id* (ascending) from a read-only conn."""
    if not _is_int(baseline_id) or baseline_id < 0:
        raise ProvenanceError("baseline run id must be a nonnegative integer")
    require_run_schema(conn)
    rows = conn.execute(
        "SELECT id, started_at, finished_at, status, trigger_kind, "
        "scheduler_invocation FROM ingestion_runs WHERE id > ? ORDER BY id ASC",
        (baseline_id,)).fetchall()
    return [_row_dict(row) for row in rows]


def fetch_run_by_id(conn, run_id):
    """Read exactly one run row by id from a read-only conn."""
    require_run_schema(conn)
    row = conn.execute(
        "SELECT id, started_at, finished_at, status, trigger_kind, "
        "scheduler_invocation FROM ingestion_runs WHERE id = ?",
        (run_id,)).fetchone()
    if row is None:
        raise ProvenanceError("selected scheduler run is missing")
    return _row_dict(row)


def validate_run_row(row, *, baseline_id, candidate_started_ns, checked_ns,
                     allowed_invocations):
    """Validate one completed scheduler run; return its normalized dict.

    ``allowed_invocations`` is an iterable of canonical invocation ids (the
    first candidate activation, and optionally the intentional final start
    for handler-step parents).  All window comparisons are exact integer
    nanosecond comparisons.
    """
    if not isinstance(row, dict):
        raise ProvenanceError("scheduler run row is malformed")
    allowed = {require_canonical_invocation(v) for v in allowed_invocations}
    if not allowed:
        raise ProvenanceError("no allowed scheduler invocation was supplied")
    run_id = row.get("id")
    if not _is_int(run_id) or run_id <= baseline_id:
        raise ProvenanceError("scheduler run is not after the stopped baseline")
    if row.get("trigger_kind") != "scheduler":
        raise ProvenanceError("run was not produced by the scheduler loop")
    invocation = require_canonical_invocation(row.get("scheduler_invocation"))
    if invocation not in allowed:
        raise ProvenanceError("scheduler invocation mismatch")
    status = row.get("status")
    if status not in TERMINAL_STATUSES:
        raise ProvenanceError("scheduler run is not completed with a terminal status")
    started_ns = parse_utc_instant_ns(row.get("started_at"), "started_at")
    if row.get("finished_at") is None:
        raise ProvenanceError("scheduler run is not completed")
    finished_ns = parse_utc_instant_ns(row.get("finished_at"), "finished_at")
    if started_ns < candidate_started_ns or finished_ns < started_ns \
            or finished_ns > checked_ns:
        raise ProvenanceError("scheduler run is outside the candidate window")
    return {"id": run_id, "started_at": row.get("started_at"),
            "finished_at": row.get("finished_at"), "status": status,
            "trigger_kind": "scheduler", "scheduler_invocation": invocation}


def evaluate_scheduler_rows(rows, *, baseline_id, candidate_started_ns,
                            expected_invocation, checked_ns):
    """Return the earliest qualifying scheduler row, or None while waiting.

    Non-scheduler rows (forced/manual/unknown, NULL invocation) are simply
    not witnesses; they neither qualify nor replace a valid scheduler row.
    A row claiming ``trigger_kind='scheduler'`` must carry exactly the
    expected invocation and parseable in-window times: any mismatch is a
    hard failure instead of being silently skipped, because such a row can
    only come from a different (unexpected) activation or a forged DB.
    """
    expected = require_canonical_invocation(expected_invocation)
    selected = None
    for row in rows:
        if not isinstance(row, dict):
            raise ProvenanceError("scheduler run row is malformed")
        if row.get("trigger_kind") != "scheduler":
            continue
        invocation = row.get("scheduler_invocation")
        if (not isinstance(invocation, str)
                or _INVOCATION_RE.fullmatch(invocation) is None
                or invocation == "0" * 32 or invocation != expected):
            raise ProvenanceError("scheduler invocation mismatch")
        started_ns = parse_utc_instant_ns(row.get("started_at"), "started_at")
        finished_raw = row.get("finished_at")
        finished_ns = None
        if finished_raw is not None:
            finished_ns = parse_utc_instant_ns(finished_raw, "finished_at")
        if started_ns < candidate_started_ns or started_ns > checked_ns \
                or (finished_ns is not None
                    and (finished_ns < started_ns or finished_ns > checked_ns)):
            raise ProvenanceError("scheduler run is outside the candidate window")
        if finished_ns is None or row.get("status") not in TERMINAL_STATUSES:
            continue  # Still running (or non-terminal): keep waiting.
        if selected is None:
            selected = validate_run_row(
                row, baseline_id=baseline_id,
                candidate_started_ns=candidate_started_ns, checked_ns=checked_ns,
                allowed_invocations=(expected,))
    return selected


def require_matching_run(actual, expected):
    """Require *actual* to equal the bound *expected* run on every field."""
    if not isinstance(expected, dict):
        raise ProvenanceError("bound scheduler run is malformed")
    for field in RUN_COLUMNS:
        if actual.get(field) != expected.get(field):
            raise ProvenanceError("scheduler run does not match the bound proof")
    return {field: actual.get(field) for field in RUN_COLUMNS}


def validate_activation(value, label, *, expected_exe_sha256, expected_exe_path,
                        expected_data_dir):
    """Validate one recorded first/final activation identity block."""
    if not isinstance(value, dict):
        raise ProvenanceError(f"{label} activation identity is missing")
    invocation = require_canonical_invocation(
        value.get("invocation_id"), f"{label} invocation_id")
    pid = value.get("main_pid")
    if not _is_int(pid) or pid <= 0:
        raise ProvenanceError(f"{label} main_pid must be a positive integer")
    for field in ("n_restarts", "exec_main_start_timestamp_monotonic",
                  "proc_starttime_ticks"):
        if not _is_int(value.get(field)) or value.get(field) < 0:
            raise ProvenanceError(f"{label} {field} must be a nonnegative integer")
    if value.get("exec_main_start_timestamp_monotonic") == 0 \
            or value.get("proc_starttime_ticks") == 0:
        raise ProvenanceError(f"{label} start identity must be nonzero")
    exe_sha = require_sha256(value.get("exe_sha256"), f"{label} exe_sha256")
    if exe_sha != expected_exe_sha256:
        raise ProvenanceError(f"{label} executable digest mismatch")
    if value.get("exe_path") != expected_exe_path:
        raise ProvenanceError(f"{label} executable path mismatch")
    if value.get("data_dir") != expected_data_dir:
        raise ProvenanceError(f"{label} data directory mismatch")
    if not isinstance(value.get("cwd"), str) or not value.get("cwd"):
        raise ProvenanceError(f"{label} cwd must be a nonempty string")
    for field in ("exe_dev", "exe_ino"):
        if not _is_int(value.get(field)) or value.get(field) < 0:
            raise ProvenanceError(f"{label} {field} must be a nonnegative integer")
    checked_raw = value.get("checked_utc")
    parse_utc_instant_ns(checked_raw, f"{label} checked_utc")
    return {"invocation_id": invocation, "main_pid": pid,
            "n_restarts": value["n_restarts"],
            "exec_main_start_timestamp_monotonic":
                value["exec_main_start_timestamp_monotonic"],
            "proc_starttime_ticks": value["proc_starttime_ticks"],
            "exe_path": expected_exe_path, "exe_sha256": exe_sha,
            "exe_dev": value["exe_dev"], "exe_ino": value["exe_ino"],
            "cwd": value["cwd"], "data_dir": expected_data_dir,
            "checked_utc": checked_raw}
