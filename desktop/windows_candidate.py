"""Group Rust diagnostics in the Windows link without changing their bytes.

MSVC may put addresses immediately after read-only strings. Their low bytes
can then form unrelated words across the boundary. Put complete diagnostic
constants in a sorted .rdata contribution instead. Only temporary inputs
to the final link are changed. The publication check covers the whole EXE.
"""

import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
# Include diagnostics ending in e.g. "decode" as well as runtime panic text.
SUFFIX = b"code"


def group(raw):
    """Change only the eight-byte section name of an exact COFF constant."""
    if not raw.startswith(b"!<arch>\n") or SUFFIX not in raw.lower():
        return None
    offsets = []
    pos = 8
    while pos + 60 <= len(raw):
        size = int(raw[pos + 48:pos + 58])
        obj = pos + 60
        pos = obj + size + size % 2
        if raw[obj:obj + 2] != b"\x64\x86":
            continue
        count = struct.unpack_from("<H", raw, obj + 2)[0]
        if 20 + count * 40 > size or raw[obj + 16:obj + 18] != b"\0\0":
            continue
        for i in range(obj + 20, obj + 20 + 40 * count, 40):
            if raw[i:i + 8] != b".rdata\0\0":
                continue
            n, offset = struct.unpack_from("<II", raw, i + 16)
            if not 4 <= n <= 65536 or offset + n > size:
                continue
            flags = struct.unpack_from("<I", raw, i + 36)[0]
            if flags & 0xE0000060 != 0x40000040 or raw[i + 32:i + 34] != b"\0\0":
                continue
            # Rust string slices have an exact length. Leave C strings and
            # binary tables in the original library order.
            literal = raw[obj + offset:obj + offset + n]
            if not literal.isascii() or b"\0" in literal:
                continue
            if literal[-4:].lower() == SUFFIX:
                offsets.append((i, b".rdata$D"))
            elif literal.startswith(b"internal error: entered unreachable code: "):
                # Follow the short diagnostics with the longer panic messages.
                # Otherwise the last short one can still abut a pointer table.
                offsets.append((i, b".rdata$E"))
    if not offsets:
        return None
    copy = bytearray(raw)
    for i, section in offsets:
        copy[i:i + 8] = section
    return copy


def link(args):
    temp = Path(os.environ["COVE_LINK_DIR"])
    copies = {}

    def archive(path):
        if not path.lower().endswith(".rlib") or not Path(path).is_file():
            return path
        if path not in copies:
            raw = Path(path).read_bytes()
            data = group(raw)
            if data is None:
                return path
            copy = temp / f"input-{len(copies)}.rlib"
            copy.write_bytes(data)
            copies[path] = str(copy)
        return copies[path]

    def argument(arg):
        if not arg.startswith("@"):
            return archive(arg)
        # Rust uses a UTF-16 command file for long MSVC command lines.
        data = Path(arg[1:]).read_bytes()
        encoding = "utf-16" if data.startswith(b"\xff\xfe") else "utf-8"
        text = re.sub(r'(?im)^"([^"\r\n]+\.rlib)"', lambda m: '"' + archive(m[1]) + '"',
                      data.decode(encoding))
        text = re.sub(r'(?im)^([^"\r\n]+\.rlib)(?=\r?$)', lambda m: archive(m[1]), text)
        result = temp / "link.rsp"
        result.write_bytes(text.encode(encoding))
        return "@" + str(result)

    options = [argument(arg) for arg in args]
    if not copies:
        raise SystemExit("No Rust diagnostics found")
    exe = Path(os.environ["COVE_MSVC_LINK"])
    if not os.environ.get("LIB"):
        vcvars = exe.parents[6] / "Auxiliary/Build/vcvars64.bat"
        setup = subprocess.check_output(f'call "{vcvars}" >nul && set LIB', shell=True)
        for line in setup.decode("mbcs").splitlines():
            if line.upper().startswith("LIB="):
                os.environ["LIB"] = line[4:]
    (temp / "count.txt").write_text(str(len(copies)))
    return subprocess.call([exe, *options])


def main():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise SystemExit("Missing build revision")
    finder = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    paths = subprocess.check_output([
        finder, "-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "-find", r"VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe"
    ], text=True).splitlines()
    with tempfile.TemporaryDirectory() as tmp:
        # Restrict this linker adapter to the final binary. It forwards the
        # original options, library order and status to the system linker.
        shim = Path(tmp) / "group.exe"
        subprocess.run(["rustc", "--edition=2024", ROOT / "windows_link.rs", "-o", shim], check=True)
        env = dict(os.environ, COVE_MSVC_LINK=sorted(paths)[-1], COVE_LINK_DIR=tmp,
                   COVE_WINDOWS_BUILD=f"Cove ({revision})",
                   COVE_BUILD_PYTHON=sys.executable, COVE_BUILD_SCRIPT=str(Path(__file__).resolve()))
        subprocess.run(["cargo", "rustc", "--release", "--locked", "--bin", "cove", "--",
                        "-C", f"linker={shim}", "-C", "linker-flavor=msvc"], env=env, check=True)
        print("Grouped static diagnostics from", (Path(tmp) / "count.txt").read_text(), "archives")
        if revision.encode() not in Path("target/release/cove.exe").read_bytes():
            raise SystemExit("Missing revision in final launcher")


if __name__ == "__main__":
    if sys.argv[1:] and sys.argv[1] == "--link":
        sys.exit(link(sys.argv[2:]))
    main()
