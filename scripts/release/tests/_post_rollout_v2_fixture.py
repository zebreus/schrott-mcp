"""Historical v2 assertions for synthetic post-check fixtures only.

These checks describe archived data, not authority to release. This module has
no entry point, process environment inputs, gate commands, or production paths.
"""

import hashlib
import hmac
import json
import os
import re
import sqlite3
import stat
import types
from contextlib import contextmanager
from pathlib import Path


FIXTURE_EXE = "/synthetic/bin/server"
FIXTURE_DATA_DIR = "/synthetic/data"
HELPER_NAME = "scheduler_provenance.py"


class FixtureError(ValueError):
    """An archived expectation was not met by a synthetic artifact."""


def _require(condition, message):
    if not condition:
        raise FixtureError(message)


def _unique_object(pairs):
    obj = dict(pairs)
    _require(len(obj) == len(pairs), "duplicate JSON member")
    return obj


@contextmanager
def _regular_file(path, label, *, protected=False):
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except OSError:
        raise FixtureError(f"{label} is missing or unreadable") from None
    with os.fdopen(fd, "rb") as handle:
        info = os.fstat(handle.fileno())
        _require(stat.S_ISREG(info.st_mode), f"{label} must be a regular file")
        if protected:
            _require(info.st_uid == os.geteuid() and stat.S_IMODE(info.st_mode) == 0o600,
                     f"{label} must be owner-protected mode 0600")
        yield handle


def load_pinned_fixture_helper(path, expected_sha256):
    """Exercise the archived exact-bytes rule with an independent test pin."""
    _require(isinstance(expected_sha256, str) and re.fullmatch(r"[0-9a-f]{64}", expected_sha256),
             "independent scheduler fixture helper digest is required")
    with _regular_file(path, "scheduler fixture helper") as handle:
        source = handle.read()
    _require(hmac.compare_digest(hashlib.sha256(source).hexdigest(), expected_sha256),
             "scheduler fixture helper digest mismatch")
    module = types.ModuleType("pinned_scheduler_fixture")
    module.__file__ = str(path)
    exec(compile(source, str(path), "exec", dont_inherit=True), module.__dict__)
    return module


def _protected_dir(path, label):
    try:
        info = path.lstat()
    except OSError:
        raise FixtureError(f"{label} is missing") from None
    _require(stat.S_ISDIR(info.st_mode), f"{label} must be a regular directory")
    _require(info.st_uid == os.geteuid() and stat.S_IMODE(info.st_mode) == 0o700,
             f"{label} must be owner-protected mode 0700")


def _protected_bytes(path, label):
    with _regular_file(path, label, protected=True) as handle:
        return handle.read()


def _protected_digest(path, label):
    digest = hashlib.sha256()
    size = 0
    with _regular_file(path, label, protected=True) as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
            size += len(chunk)
    return digest.hexdigest(), size


def _decode_json(data, label):
    try:
        return json.loads(data.decode("utf-8"), object_pairs_hook=_unique_object)
    except ValueError:
        raise FixtureError(f"{label} must contain valid unique-key JSON") from None


def _fixture_relative_path(fixture_dir, value, label):
    relative = Path(value)
    _require(value and not relative.is_absolute() and ".." not in relative.parts,
             f"{label} must name a readable JSON file within the fixture directory")
    return fixture_dir / relative


def read_slug_fixture(name, *, settings, fixture_dir):
    path = _fixture_relative_path(fixture_dir, settings.get(name, ""), name)
    try:
        resolved = path.resolve(strict=True)
        _require(resolved.is_relative_to(fixture_dir.resolve()) and resolved.is_file(),
                 f"{name} must name a readable JSON file within the fixture directory")
        slugs = _decode_json(resolved.read_bytes(), name)
    except (OSError, RuntimeError):
        raise FixtureError(f"{name} must name a readable JSON file") from None
    _require(isinstance(slugs, list) and all(
        isinstance(slug, str) and re.fullmatch(r"[a-z0-9-]+", slug) for slug in slugs),
        f"{name} must contain a JSON array of slugs")
    return slugs


def _sha256_setting(settings, name):
    value = settings.get(name, "")
    _require(re.fullmatch(r"[0-9a-f]{64}", value), f"{name} must be a lowercase SHA-256 pin")
    return value


def _sibling_digest(script_dir, name, label):
    with _regular_file(script_dir / name, label) as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def inspect_manifest_fixture(*, settings, fixture_dir, script_dir, checked_ns, trusted_provenance):
    """Record fields from a synthetic v2 manifest and its bound synthetic row."""
    commit = settings.get("RELEASE_COMMIT", "")
    tree = settings.get("RELEASE_TREE", "")
    short = settings.get("RELEASE_SHORT", "")
    for name, value in (("RELEASE_COMMIT", commit), ("RELEASE_TREE", tree)):
        _require(re.fullmatch(r"[0-9a-f]{40}", value), f"{name} must be a full lowercase Git SHA-1")
    _require(re.fullmatch(r"[0-9a-f]{7,40}", short) and commit.startswith(short),
             "RELEASE_SHORT must be a candidate commit prefix of at least 7 hex digits")
    server_sha = _sha256_setting(settings, "RELEASE_SERVER_SHA256")
    worker_sha = _sha256_setting(settings, "RELEASE_QUERY_WORKER_SHA256")

    label = "RELEASE_ROLLOUT_MANIFEST"
    candidate = _fixture_relative_path(fixture_dir, settings.get(label, ""), label)
    try:
        _require(not candidate.is_symlink(), f"{label} must not be a symlink")
        path = candidate.resolve(strict=True)
    except (OSError, RuntimeError):
        raise FixtureError(f"{label} must name a readable JSON file") from None
    _require(path.is_relative_to(fixture_dir.resolve()) and path.name == "manifest.json",
             f"{label} must be the manifest.json in the fixture directory")
    _protected_dir(path.parent, "rollout manifest directory")
    raw = _protected_bytes(path, "rollout manifest")
    manifest = _decode_json(raw, label)
    _require(isinstance(manifest, dict), f"{label} must contain a JSON object")
    _require(manifest.get("release_source_commit") == commit,
             "release_source_commit does not match RELEASE_COMMIT")
    _require(manifest.get("release_source_tree") == tree,
             "release_source_tree does not match RELEASE_TREE")
    status = manifest.get("status")
    _require(status == "verified_maintenance_retained",
             "rollout manifest status must be verified_maintenance_retained")

    approval = manifest.get("approval_binding")  # Name of a field in the archived schema.
    _require(isinstance(approval, dict), "approval_binding is required in the rollout manifest")
    _require(approval.get("candidate_commit") == commit,
             "approval_binding candidate_commit does not match RELEASE_COMMIT")
    _require(approval.get("candidate_tree") == tree,
             "approval_binding candidate_tree does not match RELEASE_TREE")
    binaries = approval.get("binary_sha256")
    _require(isinstance(binaries, dict) and binaries.get("server") == server_sha
             and binaries.get("query_worker") == worker_sha,
             "binary_sha256 does not match the RELEASE_SERVER_SHA256 / RELEASE_QUERY_WORKER_SHA256 pins")
    for field, name, script_label in (
        ("rollout_script_sha256", "rollout.py", "rollout script"),
        ("scheduler_provenance_sha256", HELPER_NAME, "scheduler helper"),
    ):
        _require(approval.get(field) == _sibling_digest(script_dir, name, script_label),
                 f"{field} does not match the pinned {script_label}")

    since = manifest.get("candidate_started_utc")
    try:
        started_ns = trusted_provenance.parse_utc_instant_ns(since, "candidate_started_utc")
        _require(started_ns <= checked_ns, "candidate_started_utc must not be in the future")
        proof = _inspect_scheduler_fixture(
            manifest, path.parent, started_ns, checked_ns, server_sha, trusted_provenance)
    except trusted_provenance.ProvenanceError as error:
        raise FixtureError(str(error)) from None
    first, final = proof["first_activation"]["invocation_id"], proof["final_activation"]["invocation_id"]
    snapshot = proof["post_upgrade_snapshot"]
    return {
        "manifest_path": str(path),
        "manifest_sha256": hashlib.sha256(raw).hexdigest(),
        "status": status,
        "release_source_commit": commit,
        "release_source_tree": tree,
        "release_short": short,
        "candidate_started_utc": since,
        "baseline_run_id": proof["baseline_run_id"],
        "scheduler_checked_utc": proof["checked_utc"],
        "scheduler_run": proof["selected_run"],
        "first_invocation_id": first,
        "final_invocation_id": final,
        "allowed_scheduler_invocations": [first, final],
        "post_upgrade_snapshot_sha256": snapshot["internal_db_sha256"],
        "post_upgrade_snapshot_captured_utc": snapshot["captured_utc"],
        "server_binary_sha256": server_sha,
        "query_worker_binary_sha256": worker_sha,
    }, proof


def _inspect_scheduler_fixture(manifest, manifest_dir, started_ns, checked_ns, server_sha, helper):
    proof = manifest.get("scheduler_provenance")
    _require(manifest.get("manifest_schema_version") == 2 and isinstance(proof, dict)
             and proof.get("schema_version") == 2,
             "scheduler_provenance schema_version 2 is required (missing or old proof)")
    _require(proof.get("candidate_started_utc") == manifest.get("candidate_started_utc"),
             "candidate_started_utc in scheduler_provenance does not match the manifest")
    baseline = proof.get("baseline_run_id")
    _require(type(baseline) is int and baseline >= 0, "baseline_run_id must be a nonnegative integer")
    proof_checked_ns = helper.parse_utc_instant_ns(proof.get("checked_utc"), "checked_utc")
    _require(proof_checked_ns <= checked_ns, "scheduler checked_utc must not be in the future")
    first, final = (helper.validate_activation(
        proof.get(f"{label}_activation"), label, expected_exe_sha256=server_sha,
        expected_exe_path=FIXTURE_EXE, expected_data_dir=FIXTURE_DATA_DIR)
        for label in ("first", "final"))
    _require(first["invocation_id"] != final["invocation_id"],
             "final activation invocation must differ from the first activation")
    first_checked_ns = helper.parse_utc_instant_ns(first["checked_utc"], "first checked_utc")
    _require(started_ns <= first_checked_ns <= proof_checked_ns,
             "first activation checked_utc is outside the candidate window")
    for label, activation in (("first", first), ("final", final)):
        field = f"{label}_start_n_restarts_before"
        before = proof.get(field)
        _require(type(before) is int and before == activation["n_restarts"],
                 f"{field} does not match the captured activation restart counter")
    selected = proof.get("selected_run")
    _require(manifest.get("scheduler_run") == selected,
             "scheduler_run does not match scheduler_provenance.selected_run")
    window = {"baseline_id": baseline, "candidate_started_ns": started_ns,
              "allowed_invocations": (first["invocation_id"],)}
    try:
        selected = helper.validate_run_row(selected, checked_ns=proof_checked_ns, **window)
    except helper.ProvenanceError as error:
        raise FixtureError(f"scheduler_provenance selected_run: {error}") from None

    snapshot = proof.get("post_upgrade_snapshot")
    captured_ns = _check_snapshot_fixture(manifest.get("post_upgrade"), snapshot, helper,
                                          proof_checked_ns, checked_ns)
    final_checked_ns = helper.parse_utc_instant_ns(final["checked_utc"], "final checked_utc")
    _require(captured_ns <= final_checked_ns <= checked_ns,
             "final activation checked_utc is outside the post-snapshot window")
    snapshot_dir = manifest_dir / "post-upgrade"
    _protected_dir(snapshot_dir, "post-upgrade snapshot directory")
    internal = snapshot_dir / "internal.db"
    digest, size = _protected_digest(internal, "post-upgrade internal DB")
    _require(digest == snapshot.get("internal_db_sha256") and size == snapshot.get("internal_db_size_bytes"),
             "post-upgrade internal DB hash does not match the bound snapshot")
    _check_snapshot_document(snapshot_dir / "snapshot.json", snapshot, manifest["post_upgrade"])
    try:
        with open_readonly_fixture_db(internal) as conn:
            actual = helper.fetch_run_by_id(conn, selected["id"])
            helper.require_matching_run(actual, selected)
            helper.validate_run_row(actual, checked_ns=captured_ns, **window)
    except sqlite3.Error:
        raise FixtureError("bound post-upgrade snapshot could not be read") from None
    return {"baseline_run_id": baseline, "checked_utc": proof["checked_utc"],
            "selected_run": selected, "first_activation": first, "final_activation": final,
            "post_upgrade_snapshot": snapshot, "snapshot_path": str(internal),
            "started_ns": started_ns, "captured_ns": captured_ns}


def _check_snapshot_fixture(post, snapshot, helper, proof_checked_ns, checked_ns):
    _require(isinstance(post, dict) and isinstance(post.get("database_backups"), dict),
             "post_upgrade snapshot binding is missing from the rollout manifest")
    internal_meta = post["database_backups"].get("internal.db")
    _require(isinstance(internal_meta, dict), "post_upgrade internal.db binding is missing")
    _require(isinstance(snapshot, dict), "post_upgrade_snapshot binding is missing from scheduler_provenance")
    _require(snapshot.get("internal_db_path") == "post-upgrade/internal.db"
             and snapshot.get("snapshot_json_path") == "post-upgrade/snapshot.json"
             and snapshot.get("selected_run_verified_from_snapshot") is True,
             "post_upgrade_snapshot paths/verification do not match the bound snapshot")
    _require(snapshot.get("internal_db_sha256") == internal_meta.get("sha256")
             and snapshot.get("internal_db_size_bytes") == internal_meta.get("size_bytes")
             and snapshot.get("captured_utc") == post.get("captured_utc"),
             "post_upgrade_snapshot does not match the manifest snapshot binding")
    captured_ns = helper.parse_utc_instant_ns(snapshot.get("captured_utc"), "snapshot captured_utc")
    _require(captured_ns >= proof_checked_ns, "post-upgrade snapshot predates the scheduler observation")
    _require(captured_ns <= checked_ns, "post-upgrade snapshot captured_utc must not be in the future")
    return captured_ns


def _check_snapshot_document(path, snapshot, post):
    label = "post-upgrade snapshot.json"
    raw = _protected_bytes(path, label)
    _require(hashlib.sha256(raw).hexdigest() == snapshot.get("snapshot_json_sha256"),
             f"{label} hash does not match the bound snapshot")
    doc = _decode_json(raw, label)
    _require(isinstance(doc, dict) and doc.get("captured_utc") == post.get("captured_utc")
             and isinstance(doc.get("database_backups"), dict)
             and doc["database_backups"].get("internal.db") == post["database_backups"]["internal.db"]
             and doc.get("pairing") == post.get("pairing"),
             f"{label} does not match the manifest snapshot binding")


@contextmanager
def open_readonly_fixture_db(path):
    conn = sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        conn.row_factory = sqlite3.Row
        conn.execute("PRAGMA query_only=ON")
        yield conn
    finally:
        conn.close()


def read_public_fixture(path, target_slugs, geo_slugs):
    """Sample only the archived public-table observations used by the tests."""
    slugs = target_slugs + geo_slugs
    placeholders = ",".join("?" for _ in slugs)
    with open_readonly_fixture_db(path) as conn:
        rows = {row["slug"]: dict(row) for row in conn.execute(
            "SELECT slug, name, street, postcode, phone, website, website_status, status, "
            f"lat, lon, dropoff_json, updated_at FROM traders WHERE slug IN ({placeholders})", slugs)}
        counts = {table: conn.execute(f"SELECT COUNT(*) FROM {table}").fetchone()[0]
                  for table in ("traders", "materials", "current_prices", "prices")}
    return {"counts": counts,
            "target_rows": {slug: rows.get(slug) for slug in target_slugs},
            "essen_rows": {slug: rows.get(slug) for slug in geo_slugs},
            "geo_cleared_ok": all(slug in rows and rows[slug]["lat"] is None
                                  and rows[slug]["lon"] is None for slug in slugs)}


def require_candidate_file_fixtures(script_dir, short):
    """Check only inert filename fixtures; there is no executable or argv."""
    _require(re.fullmatch(r"[0-9a-f]{7,40}", short), "invalid synthetic candidate suffix")
    for stem in ("verify-pending-corrections", "verify-wave-e-postrollout"):
        path = script_dir / f"{stem}-{short}.py"
        _require(not path.is_symlink() and path.is_file(),
                 f"missing regular candidate verifier: {path.name}")


def parse_archived_gate_diagnostic(*, exit_code, stdout, stderr):
    """Describe a fabricated gate response without returning a release verdict."""
    try:
        payload = json.loads(stdout, object_pairs_hook=_unique_object)
    except ValueError:
        payload = None
    if not isinstance(payload, dict):
        return {"exit_code": exit_code, "diagnostic_ok": False,
                "stdout": stdout[-500:], "stderr": stderr[-500:]}
    failures = payload.get("failures", [])
    valid_failures = isinstance(failures, list)
    return {"exit_code": exit_code,
            "diagnostic_ok": (exit_code == 0 and payload.get("ok") is True
                              and valid_failures and not failures),
            "failures": failures[:10] if valid_failures else [],
            "checked_count": payload.get("checked_count"),
            "scalar_checks": payload.get("scalar_checks")}
