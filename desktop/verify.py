"""Authenticate a manual preview download with Python 3 and OpenSSL 3+."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import time

ASSETS = {
    "Cove-Mac-arm64.zip": "chromium-mac-arm64",
    # Earlier launchers used different filenames.
    "Cove-Lab-Linux-x64": "chromium-linux-x64",
    "Cove-Lab-Windows-x64.exe": "chromium-windows-x64",
    "Cove-Linux-x64": "chromium-linux-x64",
    "Cove-Windows-x64.exe": "chromium-windows-x64",
}


def verify(path, version):
    target = ASSETS.get(path.name)
    if not target:
        raise SystemExit("Use the original release filename")
    envelope = path.with_name(f"cove-{target}.json")
    if envelope.stat().st_size > 8192:
        raise SystemExit("Oversized signature file")
    signed = json.loads(envelope.read_bytes())
    payload = bytes.fromhex(signed["payload"])
    signature = bytes.fromhex(signed["signature"])
    platform = "mac" if target == "chromium-mac-arm64" else "desktop"
    public_key = Path(__file__).resolve().parents[1] / platform / "update.pub"
    public = bytes.fromhex(public_key.read_text().strip())
    if len(public) != 32 or len(signature) != 64:
        raise SystemExit("Invalid public key or signature length")
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        # RFC 8410 SubjectPublicKeyInfo prefix for a raw Ed25519 key.
        (folder / "key.der").write_bytes(bytes.fromhex("302a300506032b6570032100") + public)
        (folder / "payload").write_bytes(payload)
        (folder / "signature").write_bytes(signature)
        subprocess.run([
            "openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER",
            "-inkey", "key.der", "-in", "payload", "-sigfile", "signature"
        ], cwd=folder, check=True)
    metadata = json.loads(payload)
    if not -3600 <= time.time() - metadata["issued"] <= 180 * 86400:
        raise SystemExit("Expired release or incorrect clock")
    if not 0 < path.stat().st_size <= 512 * 1024 * 1024:
        raise SystemExit("Unexpected package size")
    digest = hashlib.sha256()
    with path.open("rb") as exe:
        for block in iter(lambda: exe.read(65536), b""):
            digest.update(block)
    if metadata != dict(project="TheSoftFactory/cove-browser", format=1,
                        target=target, version=version, asset=path.name,
                        issued=metadata["issued"], bytes=path.stat().st_size,
                        sha256=digest.hexdigest()):
        raise SystemExit("The signed release does not match this file or version")
    print("Verified", path.name, version, digest.hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("file", type=Path)
    args = parser.parse_args()
    verify(args.file, args.version)
