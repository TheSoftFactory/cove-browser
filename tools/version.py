"""Print the release version only when Cargo and the bundled extension agree."""

import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def version():
    data = subprocess.check_output([
        "cargo", "metadata", "--format-version", "1", "--no-deps", "--locked",
        "--offline", "--manifest-path", ROOT / "Cargo.toml",
    ])
    packages = {p["name"]: p["version"] for p in json.loads(data)["packages"]}
    app = packages["cove"]
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", app):
        raise SystemExit("Expected a numeric X.Y.Z version in Cargo.toml")
    if packages["cove-appkit"] != app:
        raise SystemExit("The AppKit bridge must use the workspace version")
    if json.loads((ROOT / "sidebar/manifest.json").read_text())["version"] != app:
        raise SystemExit(f"Set sidebar/manifest.json to {app} before building")
    return app


if __name__ == "__main__":
    print(version())
