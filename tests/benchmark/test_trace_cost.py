"""Prevent double-counting nested thread time or exporting trace payloads."""

import json
import unittest

from trace_cost import summarize


class TraceCost(unittest.TestCase):
    def test_thread_intervals_are_exclusive_and_process_scoped(self):
        renderer = {"name": "process_name", "pid": 2, "args": {"name": "Renderer"}}

        def event(name, start, duration, tid=7, pid=2):
            return {
                "name": name,
                "pid": pid,
                "tid": tid,
                "tts": start,
                "tdur": duration,
                "dur": 10000,
                "args": {"url": "https://example.invalid/private"},
            }

        result = summarize(
            [
                renderer,
                event("EvaluateScript", 100, 4000),
                event("V8.CompileCode", 200, 2000),
                event("V8.Maglev.CodeAssembly", 300, 500),
                event("V8.PreParse", 450, 50, tid=8),
                event("V8.GCIncrementalMarking", 4300, 800),
                event("V8.CompileCode", 200, 2000, pid=3),
            ]
        )
        self.assertEqual(
            result["thread_ms"],
            {
                "JS execution scopes": 2.0,
                "JS compile+parse": 1.55,
                "Optimizer": 0.5,
                "GC": 0.8,
            },
        )
        self.assertEqual(result["events"]["V8.CompileCode"], 1)
        self.assertNotIn("private", json.dumps(result))

    def test_skip_wall_time_only(self):
        result = summarize(
            [
                {"name": "process_name", "pid": 2, "args": {"name": "Renderer"}},
                {"name": "Layout", "pid": 2, "tid": 7, "ts": 500, "dur": 2400},
            ]
        )
        self.assertEqual(result["thread_ms"], {})


if __name__ == "__main__":
    unittest.main()
