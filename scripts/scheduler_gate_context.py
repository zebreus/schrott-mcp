"""Read-only data diagnostics and scheduler-parent checks for separate gates.

Release acquisition is deliberately fail-closed until the shared release owner
integrates its verified observation API. The old read_rollout_binding output
alone is NOT sufficient. No CLI option supplies an invocation or baseline.

Integration seam: a trusted bootstrap must verify the entrypoint/adapter/shared
code bundle BEFORE execution. _open_verified_observation must then validate the
protected manifest's intended path/digest/attempt, stopped baseline and selected
snapshot row; args.data_dir must match the bound service's configured source.
It must yield the ACTUALLY CONSUMED readonly public/internal observation
connections and exact first/final windows, then validate the final live identity
bracket on exit. No success is printed before that exit. See Observation below
for the consumer-facing fields; these fields are not themselves an acquisition
or authentication protocol.
"""
import json
import re
import sqlite3
from contextlib import ExitStack, closing
from datetime import datetime, timezone
from pathlib import Path


class ContextError(ValueError):
    """Fixed non-secret error; missing evidence is never scheduler green."""


_INSTANT = re.compile(r"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})(?:\.([0-9]{1,9}))?(Z|\+00:00)")
_INVOCATION = re.compile(r"[0-9a-f]{32}")
_EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)
_TERMINAL = ("ok", "partial", "warning")
PROD = Path("/var/lib/schrott-mcp")


def ns(value, label="timestamp"):
    """Exact UTC nanoseconds, not SQLite julianday's rounded milliseconds."""
    match = _INSTANT.fullmatch(value) if isinstance(value, str) else None
    if match is None:
        raise ContextError(f"{label} must be an RFC3339 UTC instant with up to 9 fractional digits")
    try:
        instant = datetime.strptime(match[1], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc)
    except ValueError:
        raise ContextError(f"{label} is not a real UTC instant") from None
    delta = instant - _EPOCH
    return (delta.days * 86400 + delta.seconds) * 1_000_000_000 + int((match[2] or "").ljust(9, "0"))


def within(at, start, end=None):
    try:
        instant = ns(at)
        return ns(start) <= instant and (end is None or instant <= ns(end))
    except ContextError:
        return False


def connect(path):
    db = sqlite3.connect(Path(path).resolve().as_uri() + "?mode=ro", uri=True)
    db.row_factory = sqlite3.Row
    db.execute("PRAGMA query_only=ON")
    return db


def add_arguments(parser):
    parser.add_argument("--since", required=True, help="exact candidate_started_utc in release mode")
    parser.add_argument("--data-dir", type=Path, default=PROD)
    parser.add_argument("--diagnostic-only", action="store_true",
                        help="only check recorded data; no scheduler claim or release OK")


def _items(result):
    return result if isinstance(result, list) else [result]


def diagnose(public, internal, since, slugs, check, **kwargs):
    """Data-only checks on arbitrary connections are never release evidence."""
    ns(since, "--since")
    steps = {}
    for slug in slugs:
        # Never filter out a bad newest step in favour of an older success.
        step = internal.execute(
            "SELECT * FROM ingestion_steps WHERE scraper=? ORDER BY id DESC LIMIT 1",
            (slug,)).fetchone()
        steps[slug] = step if step is not None and within(step["started_at"], since) else None
    result = check(public, internal, since, steps, **kwargs)
    for item in _items(result):
        item.update(mode="diagnostic_only", diagnostic_ok=item["ok"], ok=False,
                    scheduler_verified=False)
    return result, steps


class Observation:
    """Consumer contract only; constructible fields are NOT proof of provenance.

    Shared acquisition must supply snapshot connections in read transactions,
    authenticated since/baseline, and windows of the form:
      {"first": {"invocation_id": ..., "started_utc": ..., "cutoff_utc": ...,
                 "baseline_run_id": ...},
       "final": {"invocation_id": ..., "started_utc": ..., "cutoff_utc": ...,
                 "baseline_run_id": ...}}
    The first baseline is the stopped pre-upgrade baseline; the final baseline
    is at least the maximum run ID in the stopped post-upgrade snapshot.
    Cutoffs must already be tied to the witnessed observation and final live
    bracket; they must never be invented from a caller's wall clock or DB row.
    evidence would identify a validated manifest/attempt and both consumed input
    snapshot hashes/paths. These constructible fields and the consistency checks
    below cannot authenticate an observation; acquisition remains fail-closed.
    """
    def __init__(self, *, public, internal, since, baseline_run_id, windows, evidence):
        self.public = public
        self.internal = internal
        self.since = since
        self.baseline_run_id = baseline_run_id
        self.windows = windows
        self.evidence = evidence


def _open_verified_observation(args):
    # Deliberately no old-API fallback and no caller-provided identity adapter.
    # The shared API is currently being changed independently; guessing its
    # authentication or observation lifecycle would reintroduce false greens.
    raise ContextError("protected rollout binding and verified read-only observation required; "
                       "shared observation API not integrated")


def _parent(internal, step, observation):
    """Pure row qualification. Its inputs require independent authentication."""
    if step is None:
        raise ContextError("no eligible latest post-rollout step")
    columns = {row[1] for row in internal.execute("PRAGMA table_info(ingestion_runs)")}
    if not {"trigger_kind", "scheduler_invocation"} <= columns:
        raise ContextError("scheduler parent provenance schema unavailable")
    parent = internal.execute(
        "SELECT id, started_at, finished_at, status, trigger_kind, scheduler_invocation "
        "FROM ingestion_runs WHERE id=?", (step["run_id"],)).fetchone()
    if parent is None:
        raise ContextError("latest step parent is missing")
    baseline = observation.baseline_run_id
    if (type(baseline) is not int or baseline < 0 or type(parent["id"]) is not int
            or parent["id"] <= baseline or parent["trigger_kind"] != "scheduler"
            or parent["status"] not in _TERMINAL):
        raise ContextError("latest step parent is not an eligible completed scheduler run")
    invocation = parent["scheduler_invocation"]
    if (not isinstance(invocation, str) or _INVOCATION.fullmatch(invocation) is None
            or invocation == "0" * 32):
        raise ContextError("latest step parent invocation is not canonical")
    windows = observation.windows
    if (set(windows) != {"first", "final"}
            or windows["first"]["invocation_id"] == windows["final"]["invocation_id"]):
        raise ContextError("distinct first/final activation windows required")
    for window in windows.values():
        identity = window["invocation_id"]
        if (not isinstance(identity, str) or _INVOCATION.fullmatch(identity) is None
                or identity == "0" * 32 or type(window["baseline_run_id"]) is not int
                or window["baseline_run_id"] < baseline):
            raise ContextError("invalid activation invocation or baseline")
    if windows["first"]["baseline_run_id"] != baseline:
        raise ContextError("first baseline does not match stopped pre-upgrade baseline")
    first_start, first_end, final_start, final_end = (
        ns(windows[activation][field]) for activation, field in
        (("first", "started_utc"), ("first", "cutoff_utc"),
         ("final", "started_utc"), ("final", "cutoff_utc")))
    if not ns(observation.since) == first_start <= first_end < final_start <= final_end:
        raise ContextError("invalid or overlapping activation windows")
    for activation, window in windows.items():
        if invocation == window["invocation_id"]:
            break
    else:
        raise ContextError("latest step parent scheduler invocation mismatch")
    if parent["id"] <= window["baseline_run_id"]:
        raise ContextError("scheduler parent is not after its activation's stopped baseline")
    if activation == "first" and parent["id"] > windows["final"]["baseline_run_id"]:
        raise ContextError("first scheduler parent is after final stopped snapshot baseline")
    if not (ns(window["started_utc"]) <= ns(parent["started_at"])
            <= ns(step["started_at"]) <= ns(step["finished_at"])
            <= ns(parent["finished_at"]) <= ns(window["cutoff_utc"])):
        raise ContextError("latest step or scheduler parent outside its activation window")
    return {"activation": activation, "step_id": step["id"], "run": dict(parent)}


def _check_observation(observation, args, slugs, check, **kwargs):
    """Check consistency only: constructible Observation fields are not authentication."""
    if ns(args.since, "--since") != ns(observation.since, "candidate start"):
        raise ContextError("--since does not match the bound candidate start")
    result, steps = diagnose(observation.public, observation.internal, observation.since,
                             slugs, check, **kwargs)
    for slug, item in zip(slugs, _items(result), strict=True):
        item.update(mode="diagnostic_only", ok=False, scheduler_verified=False,
                    parent_consistency=False)
        item["failures"].append("scheduler provenance unverified: observation is not authenticated")
        try:
            evidence = _parent(observation.internal, steps[slug], observation)
        except ContextError as exc:
            item["failures"].append(f"scheduler parent consistency failed: {exc}")
        else:
            item.update(parent_consistency=True, parent_diagnostic=evidence)
    return result


def _read(stack, path):
    db = stack.enter_context(closing(connect(path)))
    db.execute("BEGIN")  # Keep latest step, actual parent and fetch on one read snapshot.
    return db


def run_cli(args, slugs, check, **kwargs):
    """Run data diagnostics; release acquisition remains fail-closed."""
    try:
        if args.diagnostic_only:
            with ExitStack() as stack:
                internal = _read(stack, args.data_dir / "internal.db")
                public = _read(stack, args.data_dir / "public.db")
                result, _ = diagnose(public, internal, args.since, slugs, check, **kwargs)
        else:
            with _open_verified_observation(args) as observation:
                result = _check_observation(observation, args, slugs, check, **kwargs)
    except ContextError as exc:
        error = str(exc)
    except (OSError, sqlite3.Error, ValueError, RuntimeError, KeyError, TypeError, IndexError) as exc:
        error = f"gate inputs or service identity unavailable ({type(exc).__name__})"
    else:
        print(json.dumps(result, indent=2, ensure_ascii=False))
        key = "diagnostic_ok" if args.diagnostic_only else "ok"
        return 0 if all(item[key] for item in _items(result)) else 1
    failure = {"ok": False, "scheduler_verified": False,
               "mode": "diagnostic_only" if args.diagnostic_only else "release",
               "failures": [f"scheduler provenance unverified: {error}"]}
    result = [dict(failure, slug=slug) for slug in slugs] if len(slugs) > 1 else failure
    print(json.dumps(result, indent=2))
    return 2
