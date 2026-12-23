#!/usr/bin/env python3
"""Check publication policy without printing matched text or storing it in Git."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import zipfile


# Fingerprints of case-folded terms. Scan inside longer words, addresses and paths.
FINGERPRINTS = {
    5: {"57de4cf40144bdf7d00010f2f5557a7d642c2b9705309bfade167dd313e2ca93"},
    6: {
        "7d3194f79e645c42e4396dda38be04766810ec6a00d00aced3ffc2a0a1f1a9ef",
        "3091ee93bad869ea1112b06398db8901de348cd306c6d9ee8ea59f015ae63986",
    },
    7: {"60965168ce762e949600281ba6d01fee136e5b6e8257b1f216f9025ed324474c"},
}


def check(raw, location):
    data = raw.replace(b"\0", b"").lower()
    violations = 0
    for word in re.finditer(rb"[a-z]{5,}", data):
        for length, hashes in FINGERPRINTS.items():
            for i in range(word.start(), word.end() - length + 1):
                if hashlib.sha256(data[i:i + length]).hexdigest() in hashes:
                    if location == "file" and os.getenv("COVE_BINARY_DIAGNOSTICS"):
                        before, after = data[max(0, i - 48):i], data[i + length:i + length + 48]
                        # Never emit another match from nearby constants.
                        for length_hint in (48, 24, 12, 4):
                            context = before[-length_hint:] + b" [...] " + after[:length_hint]
                            try:
                                check(context, "binary context")
                            except SystemExit:
                                continue
                            print("Redacted binary context", repr(context))
                            break
                        violations += 1
                        if violations < 8:
                            continue
                    raise SystemExit("Publication policy violation in " + location)

    if violations:
        raise SystemExit("Publication policy violation in " + location)


def git(*args):
    return subprocess.check_output(["git", *args])


def objects(ids):
    # Read raw objects, including messages, signatures, filenames in trees and
    # binary files. Keep the matched content out of logs.
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as proc:
        try:
            for oid in dict.fromkeys(ids):
                proc.stdin.write(oid + b"\n")
                proc.stdin.flush()
                item, kind, size = proc.stdout.readline().split()
                content = proc.stdout.read(int(size))
                if proc.stdout.read(1) != b"\n":
                    raise SystemExit("Incomplete Git object")
                check(content, (kind + b" " + item[:12]).decode("ascii"))
        finally:
            proc.stdin.close()
            proc.wait()
    if proc.returncode:
        raise SystemExit("Git object scan failed")


def history():
    check(git("for-each-ref", "--format=%(refname)"), "Git refs")
    ids = git("rev-list", "--objects", "--no-object-names", "--all", "HEAD").splitlines()
    objects(ids)


def staged():
    check(git("branch", "--show-current"), "branch name")
    for identity in ("GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"):
        check(git("var", identity), "commit identity")
    tree = git("write-tree").decode().strip()
    objects(git("rev-list", "--objects", "--no-object-names", tree).splitlines())


def install():
    # Store a reviewed copy locally so checking out a branch cannot replace hooks.
    if subprocess.run(["git", "config", "--get", "core.hooksPath"],
                      stdout=subprocess.DEVNULL).returncode == 0:
        raise SystemExit("A custom hooks directory is configured. Install manually.")
    folder = Path(git("rev-parse", "--git-path", "hooks").decode().strip())
    folder.mkdir(parents=True, exist_ok=True)
    mapping = {"pre-commit": "staged", "commit-msg": "message", "pre-push": "push"}
    marker = "# Cove publication policy\n"
    target = folder / "cove-publication.py"
    for name in mapping:
        path = folder / name
        if path.is_symlink() or (path.exists() and marker not in path.read_text()):
            raise SystemExit("Preserving existing hook " + name)
    if target.is_symlink() or (target.exists() and not target.read_bytes().startswith(
            b'#!/usr/bin/env python3\n"""Check publication policy')):
        raise SystemExit("Existing policy file needs manual review")
    shutil.copyfile(__file__, target)
    for name, operation in mapping.items():
        path = folder / name
        path.write_text("#!/bin/sh\n" + marker +
                        'exec python3 "$(dirname "$0")/cove-publication.py" ' +
                        operation + ' "$@"\n')
        path.chmod(0o755)
    print("Installed local Git checks.")


# Release bundles alone include a vendor domain table and Unicode data.
# Pin the exact shipped engine bytes, including the separately signed host
# copy made by lab/mac/storage.py. Never exempt a filename or directory alone.
ENGINE = "Cove Lab.app/Contents/Helpers/Chromium.app/Contents/Frameworks/"
FRAMEWORK = ENGINE + "Chromium Framework.framework/Versions/159.0.8154.112/"
ENGINE_BYTES = {
    FRAMEWORK + "Chromium Framework":
        "f5b91a5f916b10ac2cb336f53794a776e684519480808d549416712bb5198df9",
    FRAMEWORK + "Resources/icudtl.dat":
        "eccdb4c815b98d90dba72c85f156ca3ced5a2625923655f50d8702217951d15c",
    ENGINE + "CoveEngine.dylib":
        "52f2d3d8be53d59c2f9590d71a168a115072d78516251787ebe54b834f59261c",
}


def files(path):
    check(os.fsencode(path.name), "filename")
    if path.is_symlink():
        raise SystemExit("Review symlinks separately")
    if path.is_dir():
        for child in path.iterdir():
            files(child)
        return
    check(path.read_bytes(), "file")
    if zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as archive:
            chromium = path.name == "Cove-Lab-Mac-arm64.zip"
            verified = set()
            for item in archive.infolist():
                check(item.filename.encode(), "ZIP member name")
                data = archive.read(item)
                if chromium and item.filename in ENGINE_BYTES:
                    if (item.filename in verified or
                            hashlib.sha256(data).hexdigest() != ENGINE_BYTES[item.filename]):
                        raise SystemExit("Unreviewed Chromium payload")
                    verified.add(item.filename)
                else:
                    check(data, "ZIP member")
            if chromium and verified != ENGINE_BYTES.keys():
                raise SystemExit("Incomplete Chromium bundle")


def main():
    operation = sys.argv[1] if len(sys.argv) > 1 else "history"
    if operation == "install":
        return install()
    if operation == "staged":
        staged()
    elif operation == "message":
        check(Path(sys.argv[2]).read_bytes(), "commit message")
    elif operation == "push":
        for line in sys.stdin.buffer:
            source, oid, destination, _ = line.split()
            if oid.strip(b"0"):
                check(source + b"\n" + destination, "pushed ref")
                objects(git("rev-list", "--objects", "--no-object-names",
                            oid.decode()).splitlines())
    elif operation == "history":
        history()
    elif operation == "event":
        payload = json.loads(Path(sys.argv[2]).read_text())
        for key in ("pull_request", "release", "repository"):
            value = payload.get(key) or {}
            for field in ("title", "name", "body", "description", "tag_name"):
                check((value.get(field) or "").encode(), "GitHub metadata")
        check((payload.get("ref") or "").encode(), "event ref")
        check(os.environ.get("GITHUB_HEAD_REF", "").encode(), "source branch")
    elif operation == "files" and len(sys.argv) > 2:
        for arg in sys.argv[2:]:
            files(Path(arg))
    else:
        raise SystemExit("Expected install, staged, message, push, history, event or files")
    print("Publication check passed.")


if __name__ == "__main__":
    main()
