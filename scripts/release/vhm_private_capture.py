"""Linux-only file acquisition experiment for trusted synthetic VHM fixtures.

One fresh owned 0700 directory under /tmp/opencode per call; never resume or
clean up attempts. A trusted synchronous fixture writer receives two binary
streams, in before/after order. It must finish all writes before returning,
retain no descriptors or background writers, and neither rename files nor
create sidecars. It is arbitrary trusted Python, NOT a sandbox or Rust runner.

Expected bytes and role pins come from the caller before writing. Matching
pins prove only that those bytes were consumed. No file-source, production,
transaction, attempt/manifest authentication, writer-exclusivity, bundle or
release proof. No SQLite file opener, CLI, environment or rollout integration.
Name/stat brackets are point checks, not continuous monitoring; they cannot
prove that no transient sidecar or outside writer ever existed. Assumes the
trusted OS, interpreter and fixed parent directory are not being subverted.
"""

from contextlib import ExitStack
import hashlib
import os
import re
import secrets
import stat

from . import vhm_private_images as images


class CaptureError(ValueError):
    """Fixed refusal; failed attempts are retained without a partial result."""


_ROOT = "/tmp/opencode"
_NAMES = ("before.db", "after.db")
_MAX_IMAGE = 8 * 1024 * 1024


def _require(condition, code):
    if not condition:
        raise CaptureError(code) from None


def _stamp(info):
    # Reads may update atime; they must not alter any of these fields.
    return (info.st_dev, info.st_ino, info.st_mode, info.st_uid, info.st_gid,
            info.st_nlink, info.st_size, info.st_mtime_ns, info.st_ctime_ns)


def _parent_identity(info):
    _require(stat.S_ISDIR(info.st_mode) and info.st_uid == os.geteuid()
             and not info.st_mode & 0o022, "unsupported_parent")
    return info.st_dev, info.st_ino, info.st_mode, info.st_uid, info.st_gid


def _scope(parent, parent_id, name, directory, directory_stamp):
    _require(_parent_identity(os.fstat(parent)) == parent_id
             and _parent_identity(os.stat(_ROOT, follow_symlinks=False)) == parent_id,
             "parent_changed")
    _require(_stamp(os.fstat(directory)) == directory_stamp
             and _stamp(os.stat(name, dir_fd=parent, follow_symlinks=False)) == directory_stamp,
             "attempt_changed")
    _require(set(os.listdir(directory)) == set(_NAMES), "unexpected_attempt_entry")


def _file(directory, name, fd, mode):
    info = os.fstat(fd)
    _require(stat.S_ISREG(info.st_mode) and info.st_uid == os.geteuid()
             and stat.S_IMODE(info.st_mode) == mode and info.st_nlink == 1,
             "unsupported_fixture_file")
    _require(_stamp(os.stat(name, dir_fd=directory, follow_symlinks=False)) == _stamp(info),
             "fixture_identity_changed")
    return _stamp(info)


def _read(fd):
    size = os.fstat(fd).st_size
    _require(0 < size <= _MAX_IMAGE, "image_size_limit")
    data = bytearray()
    while len(data) <= size:
        part = os.pread(fd, min(65536, size + 1 - len(data)), len(data))
        if not part:
            break
        data.extend(part)
    _require(len(data) == size, "image_read_changed")
    return bytes(data)


def verify_synthetic_attempt(write_pair, *, expected, before_sha256, after_sha256, expected_sha256):
    """Acquire one bounded pair from original FDs and return only its diagnostic.

    The writer receives unbuffered before/after streams owned by this call, not
    paths or original read descriptors. Fixed filenames and modes are enforced.
    All handles close on success/failure; artifacts remain for owner inspection.
    No result is returned until the final name, stat and directory checks pass.
    """
    _require(callable(write_pair), "fixture_writer_required")
    _require(type(expected) is bytes and 0 < len(expected) <= 4096, "unsupported_expected")
    _require(all(type(pin) is str and re.fullmatch("[0-9a-f]{64}", pin)
                 for pin in (before_sha256, after_sha256, expected_sha256)), "invalid_digest")
    _require(hashlib.sha256(expected).hexdigest() == expected_sha256, "input_digest_mismatch")
    try:
        with ExitStack() as stack:
            parent = os.open(_ROOT, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
            stack.callback(os.close, parent)
            parent_id = _parent_identity(os.fstat(parent))
            name = "vhm-synthetic-" + secrets.token_hex(16)
            os.mkdir(name, 0o700, dir_fd=parent)  # Exclusive; collisions are refusals, not reuse.
            directory = os.open(name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC,
                                dir_fd=parent)
            stack.callback(os.close, directory)
            os.fchmod(directory, 0o700)
            info = os.fstat(directory)
            _require(info.st_uid == os.geteuid() and stat.S_IMODE(info.st_mode) == 0o700,
                     "unsupported_attempt")
            descriptors = []
            for role in _NAMES:
                fd = os.open(role, os.O_RDWR | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC,
                             0o600, dir_fd=directory)
                stack.callback(os.close, fd)
                os.fchmod(fd, 0o600)
                _file(directory, role, fd, 0o600)
                descriptors.append(fd)
            directory_stamp = _stamp(os.fstat(directory))
            _scope(parent, parent_id, name, directory, directory_stamp)
            try:
                with ExitStack() as writers:
                    streams = []
                    for fd in descriptors:
                        duplicate = os.dup(fd)
                        # Own the duplicate even if constructing the stream fails.
                        writers.callback(os.close, duplicate)
                        stream = os.fdopen(duplicate, "wb", buffering=0, closefd=False)
                        streams.append(writers.enter_context(stream))
                    write_pair(*streams)
            except Exception:
                raise CaptureError("fixture_writer_failed") from None
            _scope(parent, parent_id, name, directory, directory_stamp)
            frozen = []
            for role, fd in zip(_NAMES, descriptors, strict=True):
                _file(directory, role, fd, 0o600)
                os.fchmod(fd, 0o400)
                frozen.append(_file(directory, role, fd, 0o400))
            raw = [_read(fd) for fd in descriptors]
            result = images.verify_legacy_images(
                *raw, expected, before_sha256=before_sha256, after_sha256=after_sha256,
                expected_sha256=expected_sha256)
            for role, fd, stamp in zip(_NAMES, descriptors, frozen, strict=True):
                _require(_file(directory, role, fd, 0o400) == stamp, "fixture_changed")
            _scope(parent, parent_id, name, directory, directory_stamp)
        return result
    except images.ImageError as error:
        raise CaptureError(str(error)) from None
    except OSError:
        raise CaptureError("capture_io_failed") from None
