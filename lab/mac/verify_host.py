"""Verify the signed host image against the pinned upstream engine."""

import struct
import subprocess
import sys
from pathlib import Path

from storage import host_image


def signed_code(image):
    # The signing tool updates the signature size and the containing segment.
    # Require all bytes before the signature to match except those size fields.
    data = bytearray(image)
    if data[:4] != b"\xcf\xfa\xed\xfe":
        raise ValueError("Expected a little-endian 64-bit Mach-O")
    offset = 32
    end = None
    link = None
    count, size = struct.unpack_from("<II", data, 16)
    for _ in range(count):
        kind, length = struct.unpack_from("<II", data, offset)
        if length < 8 or offset + length > 32 + size:
            raise ValueError("Invalid load command")
        if kind == 0x19 and data[offset + 8 : offset + 24].rstrip(b"\0") == b"__LINKEDIT":
            if link is not None or length < 72:
                raise ValueError("Invalid link edit segment")
            virtual, link, length_on_disk = struct.unpack_from("<QQQ", data, offset + 32)
            if link + length_on_disk != len(data):
                raise ValueError("Unexpected link edit extent")
            # Apple silicon maps the signed segment in whole 16 KiB pages.
            # Ad hoc signing can shrink the signature across a page boundary.
            if virtual != (length_on_disk + 16383) & ~16383:
                raise ValueError("Unexpected link edit mapping")
            struct.pack_into("<Q", data, offset + 32, 0)
            struct.pack_into("<Q", data, offset + 48, 0)
        if kind == 0x1D:
            if end is not None or length != 16:
                raise ValueError("Unexpected signature command")
            end, sig_size = struct.unpack_from("<II", data, offset + 8)
            if not sig_size or end + sig_size != len(data):
                raise ValueError("Unexpected signature extent")
            struct.pack_into("<I", data, offset + 12, 0)
        offset += length
    if offset != 32 + size or end is None or link is None or not offset < link < end:
        raise ValueError("Incomplete signed image")
    del data[end:]
    return data


def main(app):
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    base = app / "Contents/Helpers/Chromium.app/Contents/Frameworks"
    framework = base / "Chromium Framework.framework/Versions/Current/Chromium Framework"
    host = base / "CoveEngine.dylib"
    subprocess.run(["codesign", "--verify", "--strict", host], check=True)
    expected = signed_code(host_image(framework.read_bytes()))
    if signed_code(host.read_bytes()) != expected:
        raise ValueError("Host contains changes beyond the storage label and signing")
    print("Verified signed host against pinned upstream framework and storage label")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
