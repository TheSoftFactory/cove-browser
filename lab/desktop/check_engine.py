"""Compare both desktop pins with the current distributor release metadata."""

import json
from pathlib import Path
import re
from urllib.request import Request, urlopen


def check(block):
    fields = dict(re.findall(r'(\w+): "([^"]+)"', block))
    size = int(re.search(r"bytes: ([0-9_]+)", block)[1])
    repo = "ungoogled-software/" + fields["repository"]
    tag, name = fields["tag"], fields["asset"]
    request = Request(
        f"https://api.github.com/repos/{repo}/releases/latest",
        headers={"User-Agent": "Cove-engine-review"},
    )
    with urlopen(request, timeout=30) as response:
        release = json.loads(response.read(2**20))
    if release["tag_name"] != tag:
        raise SystemExit(f"{repo} changed. Review new browser binaries and rebuild.")
    asset, = [a for a in release["assets"] if a["name"] == name]
    url = f"https://github.com/{repo}/releases/download/{tag}/{name}"
    if (asset["size"] != size or asset["digest"] != "sha256:" + fields["sha256"]
            or asset["browser_download_url"] != url):
        raise SystemExit(f"Unexpected upstream file for {repo}")
    if repo.endswith("portablelinux"):
        setup = Path(__file__).with_name("ubuntu-engine.sh").read_text()
        if f"tag={tag}\n" not in setup or f"sha={fields['sha256']}\n" not in setup:
            raise SystemExit("Ubuntu installer pin mismatch")
    print("Upstream release, length and digest match", name)


if __name__ == "__main__":
    source = Path(__file__).resolve().parents[1] / "src" / "desktop_engine.rs"
    windows, linux = re.findall(r"const ENGINE: Release = Release \{(.*?)\};",
                                source.read_text(), flags=re.S)
    check(windows)
    check(linux)
