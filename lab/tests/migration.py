"""CLI and native workspace restarts. Optional WebKit GUI check uses loopback."""

import fcntl
import http.server
import json
import os
import plistlib
import socket
import subprocess
import sys
import tempfile
import threading
import unittest
import uuid
from pathlib import Path

ORIGIN = "chrome-extension://opjciplnnhjcihlmfbhacgfiaelhilck/"
LAUNCHER = Path(sys.argv.pop(1)).resolve()
WEBKIT = os.environ.get("COVE_TEST_WEBKIT_042")
HISTORY = b'{"enabled":false,"visits":[]}'


def workspace(profile):
    """Read the first panel update from a newly started native host."""
    with tempfile.TemporaryDirectory(dir="/private/tmp") as directory:
        path = str(Path(directory) / "panel")
        with socket.socket(socket.AF_UNIX) as server:
            server.bind(path)
            server.listen()
            server.settimeout(10)
            env = dict(
                os.environ,
                COVE_WORKSPACE=str(profile),
                COVE_PANEL_SOCKET=path,
                COVE_LAB_ROOT=directory,
            )
            with subprocess.Popen(
                [LAUNCHER, ORIGIN],
                env=env,
                stdin=subprocess.PIPE,
                stdout=subprocess.DEVNULL,
            ) as host:
                try:
                    panel, _ = server.accept()
                    with panel, panel.makefile("rb") as stream:
                        panel.settimeout(10)
                        for _ in range(5):
                            size = int.from_bytes(stream.read(4), sys.byteorder)
                            if not 0 < size <= 1024 * 1024:
                                raise ValueError("Invalid native frame")
                            event = json.loads(stream.read(size))
                            if event["event"] == "update":
                                return event["value"]["s"]
                        raise ValueError("Missing workspace update")
                finally:
                    host.stdin.close()
                    try:
                        if host.wait(timeout=10):
                            raise RuntimeError("Workspace host failed")
                    except subprocess.TimeoutExpired:
                        host.kill()
                        raise


def encode(session):
    return json.dumps(session, separators=(",", ":"), ensure_ascii=False).encode()


class Migration(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.source = self.root / "CoveBrowser2"
        self.source.mkdir(0o700)
        (self.source / "busy").touch()
        session = {
            "profiles": [
                {"id": 0, "name": "Personal", "store": list(uuid.uuid4().bytes)},
                {"id": 2, "name": "Work", "store": list(uuid.uuid4().bytes)},
            ],
            "rules": [
                {
                    "kind": "host",
                    "pattern": "w.test",
                    "source": "",
                    "target": "space",
                    "space": 3,
                    "enabled": True,
                }
            ],
            "little": False,
            "boards": [],
            "boosts": [
                {
                    "host": "w.test",
                    "css": "p {color:red}",
                    "enabled": True,
                    "profile": 2,
                }
            ],
            "version": 1,
            "next": 9,
            "current": 3,
            "spaces": [
                {
                    "profile": 0,
                    "id": 1,
                    "name": "Home",
                    "theme": 0,
                    "folders": [],
                    "active": 5,
                },
                {
                    "profile": 2,
                    "id": 3,
                    "name": "Research",
                    "theme": 4,
                    "folders": [{"id": 4, "name": "海", "folded": True}],
                    "active": 7,
                },
            ],
            "tabs": [],
            "archive": [],
            "hours": 12,
            "engine": "DuckDuckGo",
            "sidebar": True,
            "width": 250,
            "clock24": False,
            "hint": True,
        }
        for num, space, folder, pinned in [
            (5, 0, 0, True),
            (6, 3, 4, True),
            (7, 3, 0, False),
            (8, 1, 0, False),
        ]:
            tab = {
                "id": num,
                "space": space,
                "folder": folder,
                "title": "Page",
                "name": f"Link {num}",
                "url": f"https://w.test/{num}",
                "pin": f"https://w.test/pin/{num}" if pinned else None,
                "touched": 100,
                "zoom": 110,
            }
            session["archive" if num == 8 else "tabs"].append(tab)
        self.original = encode(session)
        self.session = self.source / "session.json"
        self.session.write_bytes(self.original)
        (self.source / "previous.json").write_bytes(b"older")
        (self.source / "history.json").write_bytes(HISTORY)
        self.backup = self.root / "CoveWebKitBackup"
        self.chromium = self.root / "CoveChromiumLab3"
        self.desk = self.chromium / "CoveDesk"
        self.restored = self.root / "Recovered"

    def invoke(self, *args, ok=True):
        result = subprocess.run(
            [LAUNCHER, "--migrate-webkit", *args],
            capture_output=True,
            check=False,
            timeout=10,
            env=dict(os.environ, COVE_LAB_ROOT=str(self.root / "unrelated")),
        )
        self.assertEqual(result.returncode == 0, ok, result.stderr)
        self.assertNotIn(b"w.test", result.stdout + result.stderr)
        self.assertNotIn(b"Research", result.stdout + result.stderr)
        self.assertFalse((self.root / "unrelated").exists())
        return result.stdout

    def unchanged(self):
        self.assertEqual(self.session.read_bytes(), self.original)
        self.assertEqual((self.source / "previous.json").read_bytes(), b"older")
        self.assertEqual((self.source / "history.json").read_bytes(), HISTORY)

    def test_preview_then_migrate_restart_and_restore(self):
        report = json.loads(self.invoke("--dry-run", self.source, self.root))
        self.assertEqual(report["spaces"], 2)
        self.assertEqual(report["folders"], 1)
        self.assertEqual(report["pins"], 2)
        self.assertEqual(report["saved_links"], 3)
        self.assertEqual(report["archived_links"], 1)
        self.assertEqual(report["profiles"], 2)
        self.assertEqual(report["rules_to_disable"], 1)
        self.assertEqual(report["boosts_to_disable"], 1)
        self.assertTrue(report["pause_auto_archive"])
        self.assertEqual(list(self.root.iterdir()), [self.source])
        self.unchanged()
        self.invoke("--apply", self.source, self.root)
        self.assertEqual((self.backup / "session.json").read_bytes(), self.original)
        for path in [self.backup, self.chromium, self.desk]:
            self.assertEqual(path.stat().st_mode & 0o077, 0)
        for path in [self.backup, self.desk]:
            self.assertEqual((path / "session.json").stat().st_mode & 0o077, 0)
            self.assertFalse((path / "history.json").exists())
        expected = json.loads(self.original)
        expected["hours"] = 0
        expected["boosts"][0]["enabled"] = expected["rules"][0]["enabled"] = False
        self.assertEqual(workspace(self.desk), expected)
        self.assertEqual(workspace(self.desk), expected)
        self.invoke("--restore", self.backup, self.source, ok=False)
        self.invoke("--restore", self.backup, self.restored)
        self.invoke("--restore", self.backup, self.restored, ok=False)
        self.assertEqual((self.restored / "session.json").read_bytes(), self.original)
        self.assertEqual(workspace(self.restored), json.loads(self.original))
        self.unchanged()
        self.assertEqual(workspace(self.source), json.loads(self.original))

    @unittest.skipUnless(WEBKIT, "Set COVE_TEST_WEBKIT_042 to a 0.4.2 .app")
    def test_webkit_reopens_both_profiles(self):
        app = Path(WEBKIT).resolve() / "Contents"
        info = plistlib.loads((app / "Info.plist").read_bytes())
        self.assertEqual(info["CFBundleShortVersionString"], "0.4.2")
        loaded = threading.Event()

        class Page(http.server.BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_GET(self):
                self.send_response(200)
                self.send_header("Content-Type", "text/html")
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(b"<title>Page</title>Workspace recovered")
                if self.path == "/7":
                    loaded.set()

        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page) as site:
            threading.Thread(target=site.serve_forever, daemon=True).start()
            self.addCleanup(site.shutdown)
            local = f"http://127.0.0.1:{site.server_port}".encode()
            self.original = self.original.replace(b"https://w.test", local)
            self.session.write_bytes(self.original)
            self.invoke("--apply", self.source, self.root)
            self.invoke("--restore", self.backup, self.restored)
            self.unchanged()
            for profile in [self.restored, self.source]:
                loaded.clear()
                with subprocess.Popen(
                    [app / "MacOS/cove"],
                    env=dict(os.environ, COVE_PROFILE=str(profile)),
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                ) as process:
                    try:
                        self.assertTrue(
                            loaded.wait(12),
                            f"Saved page did not load in {profile.name}",
                        )
                        self.assertIsNone(process.poll())
                        saved = json.loads((profile / "session.json").read_bytes())
                        self.assertEqual(
                            saved["spaces"], json.loads(self.original)["spaces"]
                        )
                    finally:
                        if process.poll() is None:
                            process.terminate()
                        try:
                            process.wait(timeout=10)
                        except subprocess.TimeoutExpired:
                            process.kill()
                            raise

    def test_no_writes_on_lock_conflict_or_existing_destinations(self):
        with (self.source / "busy").open() as busy:
            fcntl.flock(busy, fcntl.LOCK_EX)
            for mode in ["--dry-run", "--apply"]:
                self.invoke(mode, self.source, self.root, ok=False)
        self.assertEqual(list(self.root.iterdir()), [self.source])
        self.invoke("--apply", self.source, self.source, ok=False)
        self.invoke("--apply", self.source, self.root, "extra", ok=False)
        for existing in [self.chromium, self.backup]:
            existing.mkdir(0o700)
            sentinel = existing / "sentinel"
            sentinel.write_text("saved")
            self.invoke("--apply", self.source, self.root, ok=False)
            self.assertEqual(sentinel.read_text(), "saved")
            self.assertEqual(set(self.root.iterdir()), {self.source, existing})
            sentinel.unlink()
            existing.rmdir()
        self.unchanged()

    def test_rejects_links_and_unsafe_or_unreadable_sessions(self):
        alias = self.root / "link"
        alias.symlink_to(self.source)
        self.invoke("--apply", alias, self.root, ok=False)
        alias.unlink()
        self.chromium.symlink_to(self.root / "missing")
        self.invoke("--apply", self.source, self.root, ok=False)
        self.chromium.unlink()
        self.session.rename(alias)
        self.session.symlink_to(alias)
        self.invoke("--apply", self.source, self.root, ok=False)
        self.session.unlink()
        alias.rename(self.session)
        for damaged in [
            b"{}",
            self.original.replace(b'"version":1', b'"version":2'),
            self.original.replace(b'"folder":4', b'"folder":9'),
            self.original.replace(b"https://w.test/7", b"javascript:1"),
            self.original.replace(
                b"https://w.test/7", b"https://w.test/?token=fixture"
            ),
        ]:
            self.session.write_bytes(damaged)
            self.invoke("--apply", self.source, self.root, ok=False)
            self.assertEqual(self.session.read_bytes(), damaged)
        with self.session.open("wb") as f:
            f.truncate(64 * 1024 * 1024 + 1)
        self.invoke("--apply", self.source, self.root, ok=False)
        self.assertEqual(list(self.root.iterdir()), [self.source])

    def test_changed_backup_is_refused_before_restore(self):
        self.invoke("--apply", self.source, self.root)
        file = self.backup / "session.json"
        file.write_bytes(self.original.replace(b"Research", b"Edited"))
        self.invoke("--restore", self.backup, self.restored, ok=False)
        self.assertFalse(self.restored.exists())
        self.unchanged()


if __name__ == "__main__":
    unittest.main()
