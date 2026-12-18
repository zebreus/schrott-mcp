"""Synthetic file acquisition through the public single-attempt interface."""

import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

# The image fixture imports the local scripts.release package under python -I.
from test_vhm_private_images import images, inputs, pins
from scripts.release import vhm_private_capture as capture


class CaptureTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="vhm-capture-test-", dir="/tmp/opencode")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        root_patch = patch.object(capture, "_ROOT", str(self.root))
        root_patch.start()
        self.addCleanup(root_patch.stop)

    def run_pair(self, change=None):
        b, a, e = inputs()
        streams_seen = []

        def write_pair(before, after):
            streams_seen.extend((before, after))
            before.write(b)
            after.write(a)
            if change:
                change()

        try:
            return capture.verify_synthetic_attempt(write_pair, expected=e, **pins(b, a, e))
        finally:
            self.assertTrue(all(stream.closed for stream in streams_seen))

    def test_collision_is_not_reused_and_failed_capture_closes_all_descriptors(self):
        b, a, e = inputs()
        name = "vhm-synthetic-" + "ab" * 16
        scope = self.root / name
        scope.mkdir(mode=0o700)
        (scope / "keep").write_bytes(b"not this attempt")
        called = []
        count = len(os.listdir("/proc/self/fd"))
        with patch.object(capture.secrets, "token_hex", return_value="ab" * 16):
            with self.assertRaisesRegex(capture.CaptureError, "^capture_io_failed$"):
                capture.verify_synthetic_attempt(lambda *streams: called.append(streams),
                                                 expected=e, **pins(b, a, e))
        self.assertEqual(called, [])
        self.assertEqual((scope / "keep").read_bytes(), b"not this attempt")
        self.assertEqual(len(os.listdir("/proc/self/fd")), count)

    def test_failed_stream_setup_closes_duplicates_at_both_positions(self):
        b, a, e = inputs()
        original = os.fdopen
        for position in (1, 2):
            with self.subTest(position=position):
                opened = []
                called = []

                def open_stream(fd, *args, **kwargs):
                    opened.append(fd)
                    if len(opened) == position:
                        raise OSError("stream setup failed")
                    return original(fd, *args, **kwargs)

                count = len(os.listdir("/proc/self/fd"))
                with patch.object(capture.os, "fdopen", open_stream):
                    with self.assertRaisesRegex(capture.CaptureError, "^fixture_writer_failed$"):
                        capture.verify_synthetic_attempt(lambda *streams: called.append(streams),
                                                         expected=e, **pins(b, a, e))
                self.assertEqual(len(opened), position)
                self.assertEqual(called, [])
                self.assertEqual(len(os.listdir("/proc/self/fd")), count)

    def assert_mutation_refused(self, change):
        with tempfile.TemporaryDirectory(dir=self.root) as tmp, patch.object(capture, "_ROOT", tmp):
            applied = []

            def mutate():
                scope, = Path(tmp).iterdir()
                change(scope)
                applied.append(True)

            # Either the directory stamp or the more specific checks can fire.
            # Never mistake a failure to set up the fixture for a refusal.
            with self.assertRaises(capture.CaptureError) as error:
                self.run_pair(mutate)
            self.assertEqual(applied, [True])
            self.assertIn(str(error.exception), ("attempt_changed", "unexpected_attempt_entry",
                                                 "unsupported_fixture_file", "fixture_identity_changed"))

    def test_persistent_sidecars_or_extra_entries_are_refused(self):
        for suffix in ("-wal", "-shm", "-journal", "-unknown"):
            for role in ("before.db", "after.db"):
                with self.subTest(role=role, suffix=suffix):
                    self.assert_mutation_refused(lambda scope: (scope / (role + suffix)).touch())

    def test_replacements_links_swapped_roles_and_same_bytes_new_inode_are_refused(self):
        def replace_same_bytes(scope):
            path = scope / "before.db"
            content = path.read_bytes()
            path.unlink()
            path.write_bytes(content)

        def symlink(scope):
            (scope / "before.db").unlink()
            (scope / "before.db").symlink_to("after.db")

        def dangling_sidecar(scope):
            (scope / "after.db-wal").symlink_to("missing")

        def hardlink(scope):
            os.link(scope / "before.db", scope.parent / "extra-link")

        def fifo(scope):
            (scope / "before.db").unlink()
            os.mkfifo(scope / "before.db")

        def swapped(scope):
            (scope / "before.db").rename(scope / "swap")
            (scope / "after.db").rename(scope / "before.db")
            (scope / "swap").rename(scope / "after.db")

        def moved_attempt(scope):
            scope.rename(scope.parent / "moved")
            scope.mkdir(mode=0o700)

        for change in (replace_same_bytes, symlink, dangling_sidecar, hardlink, fifo, swapped, moved_attempt):
            with self.subTest(change=change.__name__):
                self.assert_mutation_refused(change)

    def test_pin_mismatch_writer_error_empty_and_oversized_images_are_refused(self):
        b, a, e = inputs()

        def failed_writer(before, after):
            raise RuntimeError("private fixture error must not escape")

        for code, writer in (
                ("input_digest_mismatch", lambda before, after: (before.write(a), after.write(b))),
                ("image_size_limit", lambda before, after: None),
                ("image_size_limit", lambda before, after: (before.truncate(8 * 1024**2 + 1), after.write(a))),
                ("fixture_writer_failed", failed_writer),
        ):
            with self.subTest(writer=writer), self.assertRaisesRegex(capture.CaptureError, f"^{code}$"):
                capture.verify_synthetic_attempt(writer, expected=e, **pins(b, a, e))

    def test_short_reads_use_original_role_descriptors_without_reopening(self):
        original_open, original_read = os.open, os.pread
        opened, read = [], []

        def track_open(path, flags, *args, **kwargs):
            fd = original_open(path, flags, *args, **kwargs)
            if not flags & os.O_DIRECTORY:
                opened.append((path, fd, flags))
            return fd

        def short_read(fd, n, offset):
            if not read or read[-1] != fd:
                read.append(fd)
            return original_read(fd, min(n, 31), offset)

        with patch.object(capture.os, "open", track_open), patch.object(capture.os, "pread", short_read):
            self.assertTrue(self.run_pair()["diagnostic_ok"])
        self.assertEqual([path for path, _, _ in opened], ["before.db", "after.db"])
        self.assertEqual(read, [fd for _, fd, _ in opened])
        self.assertNotEqual(read[0], read[1])
        required = os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW
        for _, _, flags in opened:
            self.assertEqual(flags & required, required)

    def test_premature_eof_or_extra_byte_is_refused_before_image_checks(self):
        original = os.pread

        def extra_byte(fd, n, offset):
            return original(fd, n, offset) or b"x"

        for reader in (lambda fd, n, offset: b"", extra_byte):
            with self.subTest(reader=reader), patch.object(capture.os, "pread", reader):
                with self.assertRaisesRegex(capture.CaptureError, "^image_read_changed$"):
                    self.run_pair()

    def test_late_file_change_is_refused(self):
        original = os.pread
        seen = []

        def mutate_after_read(fd, n, offset):
            part = original(fd, n, offset)
            if not seen and offset:
                path = next(p for p in self.root.iterdir() if p.is_dir()) / "before.db"
                # Preserve the read payload but change the captured file after
                # its first chunk was consumed. The original FD is kept open.
                path.chmod(0o600)
                with path.open("r+b") as stream:
                    stream.seek(100)
                    stream.write(b"changed")
                path.chmod(0o400)
                os.utime(path, ns=(1, 1))  # Distinct even on coarse timestamp clocks.
                seen.append(True)
            return part

        with patch.object(capture.os, "pread", mutate_after_read):
            with self.assertRaisesRegex(capture.CaptureError, "^fixture_changed$"):
                self.run_pair()
        self.assertEqual(seen, [True])

    def test_sidecar_at_end_discards_successful_diagnostic(self):
        verify = images.verify_legacy_images
        completed = []

        def add_journal(*args, **kwargs):
            result = verify(*args, **kwargs)
            scope, = self.root.iterdir()
            (scope / "after.db-journal").touch()
            completed.append(result["diagnostic_ok"])
            return result

        with patch.object(images, "verify_legacy_images", add_journal):
            with self.assertRaisesRegex(capture.CaptureError, "^(attempt_changed|unexpected_attempt_entry)$"):
                self.run_pair()
        self.assertEqual(completed, [True])

    def test_missing_writer_invalid_expected_or_pin_is_refused_without_io(self):
        b, a, e = inputs()
        for writer, expected, hashes in (
                (None, e, pins(b, a, e)),
                (lambda *streams: None, bytearray(e), pins(b, a, e)),
                (lambda *streams: None, b"", pins(b, a, e)),
                (lambda *streams: None, e, {**pins(b, a, e), "after_sha256": "x"}),
        ):
            with self.assertRaises(capture.CaptureError):
                capture.verify_synthetic_attempt(writer, expected=expected, **hashes)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_parent_symlink_missing_or_writable_parent_does_not_create_attempt(self):
        b, a, e = inputs()
        for name in (self.root / "missing", self.root / "link", self.root / "writable"):
            if name.name == "link":
                name.symlink_to(self.root, target_is_directory=True)
            if name.name == "writable":
                name.mkdir()
                name.chmod(0o777)
            code = "unsupported_parent" if name.name == "writable" else "capture_io_failed"
            with patch.object(capture, "_ROOT", str(name)), self.assertRaisesRegex(
                    capture.CaptureError, f"^{code}$"):
                capture.verify_synthetic_attempt(lambda *streams: None, expected=e, **pins(b, a, e))
        self.assertEqual({p.name for p in self.root.iterdir()}, {"link", "writable"})
        self.assertEqual(list((self.root / "writable").iterdir()), [])

    def test_wrong_attempt_mode_is_refused_before_file_creation(self):
        chmod = os.fchmod
        with patch.object(capture.os, "fchmod", lambda fd, mode: chmod(fd, 0o750)):
            with self.assertRaisesRegex(capture.CaptureError, "^unsupported_attempt$"):
                self.run_pair()
        scope, = self.root.iterdir()
        self.assertEqual(list(scope.iterdir()), [])

    def test_wrong_expected_digest_is_refused_before_any_writer_or_attempt(self):
        b, a, e = inputs()
        called = []
        with self.assertRaisesRegex(capture.CaptureError, "^input_digest_mismatch$"):
            capture.verify_synthetic_attempt(lambda *streams: called.append(streams),
                                             expected=e, **{**pins(b, a, e), "expected_sha256": "0" * 64})
        self.assertEqual(called, [])
        self.assertEqual(list(self.root.iterdir()), [])

    def test_both_synthetic_states_match_the_byte_only_diagnostic(self):
        for request in (True, False):
            with self.subTest(request=request):
                b, a, e = inputs(request)

                def write_pair(before, after):
                    self.assertEqual(before.write(b), len(b))
                    self.assertEqual(after.write(a), len(a))

                expected = images.verify_legacy_images(b, a, e, **pins(b, a, e))
                result = capture.verify_synthetic_attempt(write_pair, expected=e, **pins(b, a, e))
                self.assertEqual(result, expected)
                self.assertIs(result["authenticated_capture"], False)
                self.assertIs(result["release_approved"], False)
        self.assertEqual(len(list(self.root.iterdir())), 2)
        for attempt in self.root.iterdir():
            self.assertEqual(attempt.stat().st_mode & 0o777, 0o700)
            self.assertEqual({p.name for p in attempt.iterdir()}, {"before.db", "after.db"})
            for path in attempt.iterdir():
                self.assertEqual(path.stat().st_mode & 0o777, 0o400)
