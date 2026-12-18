"""Synthetic legacy image -> SQLite adapter -> transition oracle, offline."""

import hashlib
import json
from pathlib import Path
import sqlite3
import sys
import unittest
from unittest.mock import patch

from test_vhm_private_sqlite import LEGACY_BEFORE, LEGACY_INITIALIZED, make_fixture, sample

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
try:
    from scripts.release import vhm_private_images as images
finally:
    sys.path.pop(0)


def encoded(doc):
    return json.dumps(doc, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def image(doc, mode):
    with sample(doc, mode) as db:
        return db.serialize()


def inputs(request=True):
    before, after, expected = make_fixture(request)
    return image(before, LEGACY_BEFORE), image(after, LEGACY_INITIALIZED), encoded(expected)


def pins(b, a, e):
    return {role + "_sha256": hashlib.sha256(raw).hexdigest()
            for role, raw in zip(("before", "after", "expected"), (b, a, e), strict=True)}


class ImageTests(unittest.TestCase):
    def test_both_transitions_from_serialized_inputs_preserve_evidence_limits(self):
        for request in (True, False):
            with self.subTest(request=request):
                b, a, e = make_fixture(request)
                # Preserve a history value which SQL JSON number rendering can round away.
                for doc in (b, a):
                    next(p for p in doc["prices"] if p["id"] == 900007)["price"] = 62.00000000000001
                args = image(b, LEGACY_BEFORE), image(a, LEGACY_INITIALIZED), encoded(e)
                expected_pins = pins(*args)
                result = images.verify_legacy_images(*args, **expected_pins)
                self.assertEqual(pins(*args), expected_pins)
                self.assertEqual(result['before_projection_sha256'], hashlib.sha256(encoded(b)).hexdigest())
                self.assertEqual(result['after_projection_sha256'], hashlib.sha256(encoded(a)).hexdigest())
                self.assertEqual(result['preserved_old_prices'], 8)
                self.assertEqual(result['after_currents'], 4 if request else 5)
                self.assertIs(result['sludge_request'], request)
                self.assertIs(result['diagnostic_ok'], True)
                for flag in ('authenticated_capture', 'fingerprint_byte_parity_proved', 'handler_proved',
                             'scheduler_proved', 'binary_proved', 'rollout_proved', 'release_approved'):
                    self.assertIs(result[flag], False)

    def test_pin_type_size_and_header_checks_precede_connect(self):
        b, a, e = inputs()
        original = pins(b, a, e)
        with patch.object(images.sqlite3, 'connect', side_effect=AssertionError('unexpected open')):
            for key in original:
                with self.subTest(pin=key), self.assertRaisesRegex(images.ImageError, '^input_digest_mismatch$'):
                    images.verify_legacy_images(b, a, e, **{**original, key: '0' * 64})
            for args in ((a, b, e), (b, a, e + b' ')):
                with self.assertRaisesRegex(images.ImageError, '^input_digest_mismatch$'):
                    images.verify_legacy_images(*args, **original)
            for bad in (Path('unused'), bytearray(b), memoryview(b), b'', bytes(8 * 1024**2 + 1)):
                with self.assertRaisesRegex(images.ImageError, '^unsupported_input$'):
                    images.verify_legacy_images(bad, a, e, **original)
            with self.assertRaisesRegex(images.ImageError, '^unsupported_input$'):
                images.verify_legacy_images(b, a, bytes(4097), **original)
            for bad in (b'bad', a[:18] + b'\x02\x02' + a[20:], a[:16] + b'\x10\x02' + a[18:],
                        a[:-1], a + bytes(4096)):
                with self.assertRaisesRegex(images.ImageError, '^unsupported_image_(header|size)$'):
                    images.verify_legacy_images(b, bad, e, **pins(b, bad, e))
            for bad in (e + b'\n', b'{"a":1,"a":2}'):
                with self.assertRaises(images.ImageError):
                    images.verify_legacy_images(b, a, bad, **pins(b, a, bad))

    def test_repinning_does_not_override_schema_roles_or_transition(self):
        b, a, e = inputs()
        for args in ((a, b, e), (b, b, e), (b, a, inputs(False)[2])):
            with self.assertRaises(images.ImageError):
                images.verify_legacy_images(*args, **pins(*args))
        old, new, expected = make_fixture()
        new['prices'][0]['notes'] = 'changed historical observation'
        args = image(old, LEGACY_BEFORE), image(new, LEGACY_INITIALIZED), encoded(expected)
        with self.assertRaises(images.ImageError):
            images.verify_legacy_images(*args, **pins(*args))

    def test_owned_connections_are_distinct_and_closed_on_success_and_failure(self):
        b, a, e = inputs()
        connect = sqlite3.connect
        for after in (a, b):
            opened = []

            def capture(target, **options):
                self.assertEqual(target, ':memory:')
                db = connect(target, **options)
                opened.append(db)
                return db

            with patch.object(images.sqlite3, 'connect', side_effect=capture):
                if after is a:
                    images.verify_legacy_images(b, after, e, **pins(b, after, e))
                else:
                    with self.assertRaisesRegex(images.ImageError, '^unsupported_schema$'):
                        images.verify_legacy_images(b, after, e, **pins(b, after, e))
            self.assertEqual(len(opened), 2)
            self.assertIsNot(opened[0], opened[1])
            for db in opened:
                with self.assertRaises(sqlite3.ProgrammingError):
                    db.execute('SELECT 1')
