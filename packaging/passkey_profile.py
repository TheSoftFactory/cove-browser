"""Select a minimal entitlement set from a decoded Developer ID profile."""
from datetime import datetime, timezone
import plistlib
import re
import sys
from pathlib import Path

BROWSER = "com.apple.developer.web-browser.public-key-credential"
APP = "com.apple.application-identifier"
TEAM = "com.apple.developer.team-identifier"


def select(profile, identity):
    match = re.fullmatch(r"Developer ID Application: .+ \(([A-Z0-9]{10})\)", identity)
    if not match:
        raise ValueError("Use a Developer ID Application identity including the team ID")
    team = match[1]
    if profile.get("TeamIdentifier") != [team] or profile.get("ProvisionsAllDevices") is not True:
        raise ValueError("Expected a distribution profile for the signing team")
    expiry = profile.get("ExpirationDate")
    if not isinstance(expiry, datetime) or expiry.replace(tzinfo=timezone.utc) <= datetime.now(timezone.utc):
        raise ValueError("Missing or expired distribution profile")
    enabled = profile["Entitlements"]
    app = f"{team}.org.covebrowser.desktop"
    if enabled.get(APP) != app or enabled.get(TEAM) != team or enabled.get(BROWSER) is not True:
        raise ValueError("This profile does not authorize Cove browser credentials")
    if enabled.get("com.apple.security.get-task-allow") or enabled.get("get-task-allow"):
        raise ValueError("Debug profiles are not accepted")
    return {APP: app, TEAM: team, BROWSER: True}


if __name__ == "__main__":
    profile_path, identity, output, *check = sys.argv[1:]
    selected = select(plistlib.loads(Path(profile_path).read_bytes()), identity)
    if check:
        if plistlib.loads(Path(check[0]).read_bytes()) != selected:
            raise SystemExit("The signed app has unexpected entitlements")
    else:
        Path(output).write_bytes(plistlib.dumps(selected))
