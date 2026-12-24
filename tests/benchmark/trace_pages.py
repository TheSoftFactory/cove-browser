"""Run the ten public sites in a fresh Lab profile and keep only aggregate data."""

import argparse
import json
import os
import secrets
import shutil
import subprocess
import tempfile
import threading
import time
from pathlib import Path

import bench
from fixture import fixture
from trace_cost import summarize


def record(contents, root, web, reference, default_tiers):
    browser = root / "Browser"
    sidebar = root / "sidebar"
    shutil.copytree(contents / "Resources/sidebar", sidebar)
    command = fixture(contents, browser, sidebar, lab036=reference)
    if default_tiers:
        command = [
            arg.split(" --invocation-count-", 1)[0]
            if arg.startswith("--js-flags=")
            else arg
            for arg in command
        ]
    trace = root / "renderer.json"
    trace_flags = [
        (
            "--trace-startup=devtools.timeline,v8,v8.execute,disabled-by-default-v8.gc,"
            "disabled-by-default-v8.compile,blink_gc,blink.user_timing"
        ),
        "--trace-startup-duration=31",
        "--trace-startup-format=json",
        "--trace-startup-record-mode=record-continuously",
        "--trace-startup-file=" + str(trace),
    ]
    web.hits = {}
    web.authority = "127.0.0.1:" + str(web.server_port)
    web.routes = {"/" + secrets.token_hex(12): i for i in range(10)}
    urls = ["http://" + web.authority + path for path in web.routes]
    env = dict(os.environ, COVE_WORKSPACE=str(browser / "CoveDesk"))
    threading.Thread(target=web.serve_forever, daemon=True).start()
    try:
        start = time.monotonic()
        process = subprocess.Popen(
            command + trace_flags,
            env=env,
            stderr=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
        )
        try:
            for second, batch in [(11, urls[:-1]), (13, urls[-1:])]:
                time.sleep(max(0, start + second - time.monotonic()))
                if process.poll() is not None:
                    raise RuntimeError("Lab exited before navigation")
                subprocess.run(
                    command[:4] + batch,
                    env=env,
                    stderr=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                    check=True,
                    timeout=10,
                )
            time.sleep(max(0, start + 43 - time.monotonic()))
            if len(web.hits) != 10 or process.poll() is not None:
                raise RuntimeError("Incomplete diagnostic run")
        finally:
            process.terminate()
            process.wait(15)
    finally:
        web.shutdown()
    result = summarize(json.loads(trace.read_bytes())["traceEvents"])
    if not result["thread_ms"] or not result["events"]["EvaluateScript"]:
        raise RuntimeError("No script timing data")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--lab-036", action="store_true")
    parser.add_argument("--default-tiers", action="store_true")
    args = parser.parse_args()
    with (
        tempfile.TemporaryDirectory() as directory,
        bench.TestServer(("127.0.0.1", 0), bench.Redirect) as server,
    ):
        costs = record(
            args.bundle.resolve() / "Contents",
            Path(directory).resolve(),
            server,
            args.lab_036,
            args.default_tiers,
        )
    print(json.dumps(costs, indent=2))
