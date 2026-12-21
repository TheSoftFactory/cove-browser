"""Start a packaged Cove with ten loopback tabs and verify routing and eager loads."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time

from benchmark import Handler, ThreadingHTTPServer


def wait_for(check):
    limit = time.monotonic() + 20
    while not check():
        if time.monotonic() >= limit:
            raise RuntimeError("Timed out waiting for the batch")
        time.sleep(.05)


def run(exe):
    with tempfile.TemporaryDirectory() as root, ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.ready, server.fps = {}, []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            profile = Path(root).resolve() / "data"
            session = profile / "session.json"
            env = dict(os.environ, COVE_PROFILE=str(profile))
            base = f"http://127.0.0.1:{server.server_port}/"
            args = [base + str(i) for i in range(10)]
            args[5] += "?code=TEST_ONLY_BATCH"

            def launch(urls, check):
                process = subprocess.Popen([exe, *urls], env=env)
                try:
                    def ready():
                        if process.poll() is not None:
                            raise RuntimeError("Cove exited before all tabs loaded")
                        return check()
                    wait_for(ready)
                finally:
                    if process.poll() is None:
                        process.terminate()
                    process.wait(10)

            launch([], session.exists)
            state = json.loads(session.read_text())
            before = len(state["tabs"])
            # The callback must stay in Personal despite the rule. Tab 7
            # switches to Work, and 8 and 9 inherit the new profile.
            state["rules"] = [
                dict(kind="prefix", pattern=base + str(i), source="", target="space", space=2, enabled=True)
                for i in (5, 7)
            ]
            session.write_text(json.dumps(state))

            def complete():
                if set(server.ready) != set(map(str, range(10))):
                    return False
                tabs = json.loads(session.read_text())["tabs"][before:]
                return len(tabs) == 10 and sum(t["title"] == "Local benchmark" for t in tabs) >= 9

            launch(args, complete)
            state = json.loads(session.read_text())
            tabs = state["tabs"][before:]
            assert [t["space"] for t in tabs] == [1] * 7 + [2] * 3
            assert state["current"] == 2
            assert next(s for s in state["spaces"] if s["id"] == 2)["active"] == tabs[-1]["id"]
            assert tabs[-1]["url"] == args[-1]
            assert all("TEST_ONLY_BATCH" not in f.read_text() for f in profile.glob("*.json"))
            print("PASS 10 page callbacks, ordered Space routing, final selection, callback privacy")
        finally:
            server.shutdown()


if __name__ == "__main__":
    run(str(Path(sys.argv[1]).resolve()))
