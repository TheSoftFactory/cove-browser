"""Validate the Windows diagnostic layout with a small synthetic COFF archive."""

import struct
import unittest

from windows_candidate import group


def archive(*strings):
    obj = bytearray(20 + 40 * len(strings))
    struct.pack_into("<HH", obj, 0, 0x8664, len(strings))
    for index, literal in enumerate(strings):
        offset = 20 + 40 * index
        obj[offset:offset + 8] = b".rdata\0\0"
        struct.pack_into("<II", obj, offset + 16, len(literal), len(obj))
        struct.pack_into("<I", obj, offset + 36, 0x40000040)
        obj.extend(literal)
    return b"!<arch>\n" + b" " * 48 + f"{len(obj):<10}".encode() + b"\x60\n" + obj


class DiagnosticLayout(unittest.TestCase):
    def test_only_read_only_section_names_change(self):
        source = archive(
            b"failed to decode",
            b"internal error: entered unreachable code: invalid state",
            b"other message",
            b"C string code\0",
            b"\x00binary code",
        )
        expected = bytearray(source)
        first = 8 + 60 + 20
        expected[first:first + 8] = b".rdata$D"
        expected[first + 40:first + 48] = b".rdata$E"
        self.assertEqual(group(source), expected)

    def test_non_archive_and_unrelated_constants_are_untouched(self):
        self.assertIsNone(group(b"invalid code"))
        self.assertIsNone(group(archive(b"C string code\0", b"other message")))


if __name__ == "__main__":
    unittest.main()
