"""A fresh disposable browser only. Never use this test configuration for real data."""

import json
import re
import shutil
from pathlib import Path

# Count calls in a disposable copy of the workspace worker. The production
# worker receives no extra timers, measurement code or network permissions.
COUNT_REFRESHES = """
const originalRefresh = refresh;
let scans = 0;
refresh = async () => {
    scans++;
    await originalRefresh();
};
"""


def fixture(
    contents,
    home,
    sidebar=None,
    control=False,
    previous=False,
    lab033=False,
    lab034=False,
    lab035=False,
    lab036=False,
):
    # Test exactly the embedded engine. No reads of a personal keychain.
    if (home / "Local State").exists():
        raise ValueError("This test requires an empty temporary directory")
    source = (Path(__file__).resolve().parents[2] / "src/flags.rs").read_text()
    flags = re.findall(
        r'"(--[^"]+)"', source.split("const BROWSER_FLAGS:")[1].split("];")[0]
    )
    if lab036 or lab035 or lab034 or lab033 or previous or control:
        flags = [
            ",".join(
                entry
                for entry in flag.split(",")
                if not entry.startswith("JointMediaOptimizer:")
            )
            for flag in flags
        ]
    if lab035 or lab034 or lab033 or previous or control:
        flags = [
            "--js-flags=--optimize-for-size --memory-reducer-gc-count=1 --gc-memory-reducer-start-delay-ms=15000"
            if f.startswith("--js-flags=")
            else ",".join(
                item
                for item in f.split(",")
                if not item.startswith(
                    (
                        "PartitionAllocAdjustSizeWhenInForeground:",
                        "PartitionAllocLargeEmptySlotSpanRing:",
                    )
                )
            )
            for f in flags
            if not f.startswith("--blink-settings=")
        ]
    if lab034:
        flags = [
            "--js-flags=--optimize-for-size --memory-reducer-gc-count=1 --single-threaded-gc-in-background"
            if f.startswith("--js-flags=")
            else f
            for f in flags
        ]
    if lab033 or previous or control:
        flags = [
            "--js-flags=--optimize-for-size --memory-reducer-gc-count=1"
            if f.startswith("--js-flags=")
            else f
            for f in flags
            if not f.startswith("--enable-features=")
        ]
    if previous or control:
        flags = [
            f.replace(",WebUIOmniboxPopup", "").replace(
                " --memory-reducer-gc-count=1", ""
            )
            for f in flags
        ]
    if control:
        flags = [
            f.replace(",SpareRendererForSitePerProcess,Prerender2", "")
            for f in flags
            if not f.startswith("--js-flags=")
        ]
    hosts = home / "NativeMessagingHosts"
    hosts.mkdir(parents=True, mode=0o700)
    launcher = "cove" if (contents / "MacOS/cove").is_file() else "cove-lab"
    for name, exe in [("org.cove.panel", launcher)]:
        host = {
            "name": name,
            "description": "Cove test",
            "type": "stdio",
            "path": str(contents / "MacOS" / exe),
            "allowed_origins": ["chrome-extension://opjciplnnhjcihlmfbhacgfiaelhilck/"],
        }
        (hosts / (name + ".json")).write_text(json.dumps(host))
    if sidebar is None:
        sidebar = home / "CoveWorkspace"
        shutil.copytree(contents / "Resources/sidebar", sidebar)
    return [
        str(contents / "Helpers/Chromium.app/Contents/MacOS/Chromium"),
        "--user-data-dir=" + str(home),
        "--load-extension=" + str(sidebar),
        "--use-mock-keychain",
        *flags,
    ]
