"""Reduce a local Chromium JSON trace to aggregate renderer thread times."""

import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path

COUNTS = (
    "V8.Maglev.CodeAssembly",
    "V8.CompileCode",
    "V8.CompileIgnition",
    "V8.PreParse",
    "V8.ParseFunction",
    "V8.BytecodeBudgetInterrupt",
    "EvaluateScript",
)


def group(name):
    if any(word in name for word in ("Maglev", "TurboFan", "Turbofan", "Optimize")):
        return "Optimizer"
    if name.startswith(
        ("V8.GC", "V8.Tear", "BlinkGC", "CppGC", "MinorGC", "MajorGC", "V8.Collect")
    ):
        return "GC"
    if (
        "Compile" in name
        or ("Parse" in name and name != "ParseHTML")
        or name.startswith(
            (
                "v8.parse",
                "V8.PreParse",
                "V8.Deserialize",
                "V8.BytecodeBudget",
                "V8.Baseline",
                "v8.compile",
                "BackgroundJSStream",
            )
        )
    ):
        return "JS compile+parse"
    if name in (
        "Layout",
        "UpdateLayoutTree",
        "RecalculateStyles",
        "ParseHTML",
        "PrePaint",
        "Paint",
        "UpdateLayer",
        "ParseAuthorStyleSheet",
        "HitTest",
        "Layerize",
        "LayoutTreeUpdate",
        "EventDispatch",
    ):
        return "DOM"
    if name in (
        "EvaluateScript",
        "FunctionCall",
        "RunMicrotasks",
        "TimerFire",
        "v8.callFunction",
        "v8.run",
        "v8.evaluateModule",
        "v8.runMicrotasks",
        "V8.Execute",
    ):
        return "JS execution scopes"
    return "Other"


def summarize(events):
    renderers = {
        e["pid"]
        for e in events
        if e["name"] == "process_name" and "Renderer" in e["args"]["name"]
    }
    counts = Counter()
    threads = defaultdict(list)
    for e in events:
        if e.get("pid") not in renderers or e.get("dur", 0) <= 0:
            continue
        name = e["name"]
        if name in COUNTS:
            counts[name] += 1
        if "tts" in e and e.get("tdur", 0) > 0:
            start = e["tts"]
            threads[e["pid"], e["tid"]].append((start, start + e["tdur"], name))
    # Thread timestamps exclude time off CPU. Charge each interval only to the
    # innermost timed event. Parent and child durations must never be added.
    total = Counter()
    for entries in threads.values():
        stack = []
        last = 0
        for start, end, name in sorted(entries, key=lambda x: (x[0], -x[1])):
            while stack and stack[-1][0] <= start:
                stop, child = stack.pop()
                if stop > last:
                    total[group(child)] += stop - last
                    last = stop
            if stack and start > last:
                total[group(stack[-1][1])] += start - last
            last = max(last, start)
            stack.append((end, name))
        while stack:
            stop, child = stack.pop()
            if stop > last:
                total[group(child)] += stop - last
                last = stop
    return {
        "thread_ms": {k: round(v / 1000, 2) for k, v in total.items()},
        "events": {name: counts[name] for name in COUNTS},
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    args = parser.parse_args()
    result = summarize(json.loads(args.trace.read_bytes())["traceEvents"])
    if not result["thread_ms"]:
        parser.error("No renderer thread durations found")
    print(json.dumps(result, indent=2))
