"""Link a Windows candidate and check the complete file before packaging.

The PE linker can place a relocation immediately after the last character
of a diagnostic. Include the full Git revision in the launcher's build
label. Vary the label's alignment space if an address creates an accidental
match across the string boundary. Never modify a linked image. The same
publication check still applies to the final file and to every Git object.
"""

import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
EXE = Path("target/release/cove-lab.exe")


def main():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise SystemExit("Missing build revision")
    previous = set()
    for linker in (["-C", "linker=rust-lld"],
                   ["-C", "link-arg=/OPT:NOICF"],
                   ["-C", "linker=rust-lld", "-C", "link-arg=/OPT:NOICF"],
                   []):
        print("Link settings", linker, flush=True)
        for space in range(0, 256, 16):
            label = f"Cove Lab for Windows ({revision})".ljust(64 + space)
            subprocess.run(
                ["cargo", "rustc", "--release", "--locked", "--bin", "cove-lab", "--", *linker],
                env=dict(os.environ, COVE_WINDOWS_BUILD=label),
                check=True,
            )
            image = EXE.read_bytes()
            if label.encode() not in image:
                raise SystemExit("Build label missing")
            digest = hashlib.sha256(image).hexdigest()
            if digest in previous:
                break
            previous.add(digest)
            scan = subprocess.run(
                [sys.executable, "-B", str(ROOT / "tools/publication.py"), "files", str(EXE)],
                stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                env=dict(os.environ, COVE_BINARY_DIAGNOSTICS="1"),
            )
            if scan.returncode == 0:
                print("Verified build label width", len(label), "SHA-256", digest)
                return
            # An unchanged source-level match must still fail every layout.
            contexts = scan.stdout.splitlines()
            if (b"Publication policy violation in file" not in scan.stderr or not contexts
                    or any(not line.startswith(b"Redacted binary context ") for line in contexts)):
                raise SystemExit("Could not inspect the candidate")
            if space in (0, 16):
                print(scan.stdout.decode("ascii"), flush=True)
            print("Relinking after", len(contexts), "binary boundary matches", flush=True)
    raise SystemExit("No eligible build layout")


if __name__ == "__main__":
    main()
