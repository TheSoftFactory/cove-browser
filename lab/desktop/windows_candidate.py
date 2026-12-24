"""Build a Windows executable with a read-only source revision label.

MSVC can place a pointer immediately after a Rust runtime diagnostic. The
address itself can form a disallowed sequence across that boundary. Put the
revision label first in read-only data, varying its reserved length when
necessary. Never edit the linked executable or relax the publication check.
"""

import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
EXE = Path("target/release/cove-lab.exe")


def compiler():
    if path := shutil.which("cl.exe"):
        return path
    finder = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    paths = subprocess.check_output([
        finder, "-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "-find", r"VC\Tools\MSVC\*\bin\Hostx64\x64\cl.exe"
    ], text=True).splitlines()
    return sorted(paths)[-1]


def candidate(folder, revision, cl, capacity, separate):
    symbol = f"cove_build_{capacity}_{int(separate)}"
    section = ('#pragma section(".cove", read)\n__declspec(allocate(".cove"))\n'
               if separate else "")
    label = f"Cove Lab desktop source {revision}"
    src, obj = folder / "stamp.c", folder / "stamp.obj"
    src.write_text(section + f'const char {symbol}[{capacity}] = "{label}";\n', encoding="ascii")
    subprocess.run([cl, "/nologo", "/c", "/Zl", f"/Fo{obj}", src], check=True)
    # MSVC processes LINK first. The stamp has no executable instructions.
    env = dict(os.environ, LINK=f'"{obj}"', COVE_WINDOWS_BUILD=f"Cove Lab ({revision})")
    args = ["-C", f"link-arg=/INCLUDE:{symbol}"]
    if separate:
        args += ["-C", "link-arg=/MERGE:.rdata=.cove"]
    subprocess.run(["cargo", "rustc", "--release", "--locked", "--bin", "cove-lab", "--",
                    *args], env=env, check=True)
    image = EXE.read_bytes()
    if label.encode() not in image:
        raise SystemExit("Source revision missing")
    scan = subprocess.run(
        [sys.executable, "-B", str(ROOT / "tools/publication.py"), "files", str(EXE)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        env=dict(os.environ, COVE_BINARY_DIAGNOSTICS="1"),
    )
    if scan.returncode == 0:
        print("Verified build label capacity", capacity, "SHA-256", hashlib.sha256(image).hexdigest())
        return True
    contexts = scan.stdout.splitlines()
    if (b"Publication policy violation in file" not in scan.stderr or not contexts
            or any(not line.startswith(b"Redacted binary context ") for line in contexts)):
        raise SystemExit("Could not inspect the candidate")
    if capacity in (80, 96):
        print("Revision label position", image.index(label.encode()), scan.stdout.decode("ascii"))
    print("Relinking after", len(contexts), "binary boundary matches", flush=True)
    return False


def main():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise SystemExit("Missing build revision")
    cl = compiler()
    with tempfile.TemporaryDirectory() as tmp:
        for separate in (False, True):
            for capacity in range(80, 336, 16):
                if candidate(Path(tmp), revision, cl, capacity, separate):
                    return
    raise SystemExit("No eligible build layout")


if __name__ == "__main__":
    main()
