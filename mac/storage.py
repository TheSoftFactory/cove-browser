"""Give the host its own Keychain service. Never edit the upstream framework."""

import hashlib
import os
import sys
from pathlib import Path

DIGEST = "f5b91a5f916b10ac2cb336f53794a776e684519480808d549416712bb5198df9"
OLD = b"\0Chromium Safe Storage\0"
NEW = b"\0Cove Lab Safe Storage\0"


def host_image(original):
    if hashlib.sha256(original).hexdigest() != DIGEST:
        raise ValueError(
            "Unknown engine. Recheck the browser's storage service before upgrading."
        )
    if len(NEW) != len(OLD) or original.count(OLD) != 1 or NEW in original:
        raise ValueError("Unexpected storage service layout")
    return original.replace(OLD, NEW)


if __name__ == "__main__":
    framework = Path(sys.argv[1]) / "Frameworks"
    data = host_image(
        (
            framework
            / "Chromium Framework.framework/Versions/Current/Chromium Framework"
        ).read_bytes()
    )
    # Re-signing an identical image changes its signature bytes. A release
    # may reuse only the reviewed, already signed copy of this exact image.
    if pinned := os.getenv("COVE_PINNED_HOST"):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
        from publication import ENGINE, ENGINE_BYTES

        signed = Path(pinned).read_bytes()
        if hashlib.sha256(signed).hexdigest() != ENGINE_BYTES[ENGINE + "CoveEngine.dylib"]:
            raise SystemExit("Unreviewed signed host")
        data = signed
    with (framework / "CoveEngine.dylib").open("xb") as host:
        host.write(data)
