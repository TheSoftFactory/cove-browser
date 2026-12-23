"""Only reviewed binary payloads may use the Chromium release exception."""
import tempfile
import unittest
import zipfile
from pathlib import Path

import publication


class ReleaseChecks(unittest.TestCase):
    def test_incomplete_or_changed_payload(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "Cove-Lab-Mac-arm64.zip"
            with zipfile.ZipFile(path, "w") as z:
                z.writestr("app", "test")
            with self.assertRaisesRegex(SystemExit, "Incomplete"):
                publication.files(path)
            for name in publication.ENGINE_BYTES:
                with zipfile.ZipFile(path, "w") as z:
                    z.writestr(name, b"wrong")
                with self.assertRaisesRegex(SystemExit, "Unreviewed"):
                    publication.files(path)


if __name__ == "__main__":
    unittest.main()
