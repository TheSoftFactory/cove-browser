"""Check the pinned Apple silicon engine against upstream release metadata."""

import json
import re
import sys
from pathlib import Path
from urllib.request import Request, urlopen

TAG = "159.0.8154.112-1.1"
DIGEST = "fa9340288e7609d1d345ac5a35482aef088353e3fd5845c9fc708f92ffda7ee8"
REPO = "ungoogled-software/ungoogled-chromium-macos"
ASSET = f"ungoogled-chromium_{TAG}_arm64-macos.dmg"
URL = f"https://github.com/{REPO}/releases/download/{TAG}/{ASSET}"
ROOT = Path(__file__).resolve().parents[1]


def get(url):
    with urlopen(
        Request(url, headers={"User-Agent": "Cove-engine-review"}), timeout=30
    ) as r:
        return json.loads(r.read(1024 * 1024))


def check(release):
    if release.get("tag_name") != TAG:
        raise SystemExit("Engine release changed. Review the upstream tag and rebuild.")
    matches = [a for a in release["assets"] if a["name"] == ASSET]
    if len(matches) != 1 or matches[0].get("digest") != "sha256:" + DIGEST:
        raise SystemExit("Recheck the pinned Apple silicon disk image")
    if matches[0]["browser_download_url"] != URL:
        raise SystemExit("Unexpected release asset location")


def check_sources():
    version = TAG.split("-")[0]
    for path in ["package.sh", "mac/link.sh", "sidebar/worker.js", "docs/mac.md"]:
        if version not in (ROOT / path).read_text():
            raise SystemExit(f"Engine reference mismatch in {path}")
    if DIGEST not in (ROOT / "docs/mac.md").read_text():
        raise SystemExit("Engine checksum mismatch in README")


def monitor():
    check_sources()
    check(get(f"https://api.github.com/repos/{REPO}/releases/latest"))
    print(f"Upstream Mac package and checksum match {TAG}")
    base = "https://versionhistory.googleapis.com/v1/chrome/platforms/mac_arm64/channels/stable"
    live = get(base + "/versions/all/releases?pageSize=30")["releases"]
    versions = {
        r["version"]
        for r in live
        if not r["serving"].get("endTime")
        and r["fraction"] > 0
        and re.fullmatch(r"\d+\.\d+\.\d+\.\d+", r["version"])
    }
    if not versions:
        raise SystemExit("No serving Chrome releases found")
    print("Serving Chrome versions on Apple silicon", sorted(versions))
    if TAG.split("-")[0] not in versions:
        print(
            "::warning::Compare Chrome security notes with the current engine package. Build numbers can differ by distributor."
        )


if __name__ == "__main__":
    if sys.argv[1:] == ["url"]:
        print(URL)
    elif sys.argv[1:] == ["digest"]:
        print(DIGEST)
    elif sys.argv[1:] == ["check"]:
        check_sources()
    elif sys.argv[1:]:
        raise SystemExit("Use engine.py [url|digest|check]")
    else:
        monitor()
