"""Exercise the distribution checks without any signing credentials."""
from datetime import datetime, timedelta, timezone
import unittest
from passkey_profile import APP, TEAM, BROWSER, select

IDENTITY = "Developer ID Application: Test (1234567890)"
TEAM_ID = "1234567890"


def fixture():
    return {
        "TeamIdentifier": [TEAM_ID],
        "ExpirationDate": datetime.now(timezone.utc) + timedelta(days=1),
        "ProvisionsAllDevices": True,
        "Entitlements": {
            TEAM: TEAM_ID,
            APP: TEAM_ID + ".org.covebrowser.desktop",
            BROWSER: True,
            "unrelated": True,
        },
    }


class ProfileTests(unittest.TestCase):
    def test_minimal(self):
        self.assertEqual(set(select(fixture(), IDENTITY)), {TEAM, APP, BROWSER})

    def test_wrong_profile(self):
        for change in ({"TeamIdentifier": []}, {"ProvisionsAllDevices": False},
                       {"ExpirationDate": datetime(2001, 1, 1)}):
            with self.assertRaises(ValueError):
                select({**fixture(), **change}, IDENTITY)
        with self.assertRaises(ValueError):
            select(fixture(), "-")

    def test_wrong_entitlements(self):
        for change in ({TEAM: "other"}, {APP: TEAM_ID + ".*"}, {BROWSER: False},
                       {BROWSER: "true"}, {"com.apple.security.get-task-allow": True}):
            profile = fixture()
            profile["Entitlements"].update(change)
            with self.assertRaises(ValueError):
                select(profile, IDENTITY)


if __name__ == "__main__":
    unittest.main()
