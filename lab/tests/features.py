"""Run browser feature checks against a disposable copy of the Lab workspace extension."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from benchmark.fixture import fixture


def run(contents):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        sidebar = root / "sidebar"
        action = root / "action"
        action.mkdir()
        extra = root / "extra"
        extra.mkdir()
        shutil.copytree(contents / "Resources/sidebar", sidebar)
        # Only the disposable fixture can manage the other local test extension.
        manifest = sidebar / "manifest.json"
        data = json.loads(manifest.read_text())
        assert not data.get("host_permissions")
        assert "management" not in data["permissions"]
        data["permissions"].append("management")
        manifest.write_text(json.dumps(data))
        # Exercise a real third-party script load without contacting a tracker.
        tracking = sidebar / "tracking.json"
        rules = json.loads(tracking.read_text())
        rule = next(r for r in rules if r["id"] == 1)
        assert rule["action"]["type"] == "block"
        rule["condition"]["requestDomains"].append("localhost")
        tracking.write_text(json.dumps(rules))
        assert "," not in str(root)
        command = fixture(contents, root / "data", f"{sidebar},{action},{extra}")
        subprocess.run(
            ["node", Path(__file__).with_suffix(".mjs"), *command],
            cwd=root,
            env=dict(os.environ, COVE_WORKSPACE=str(root / "desk")),
            check=True,
        )


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve() / "Contents")
