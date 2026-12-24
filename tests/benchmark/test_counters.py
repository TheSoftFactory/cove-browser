"""Regression checks for the whole-session CPU accumulator."""

import unittest
from unittest.mock import patch

import bench


class TestSessionCPU(unittest.TestCase):
    def test_launch_and_session_are_additive(self):
        launch = bench.SessionCPU((0, {}))
        launch.add(15, "Renderer", 0.5)
        dispatch = (11, {10: ("host", 1.25, 10), 11: ("Renderer", 0.25, 10)})
        pre = launch.finish(dispatch)
        session = bench.SessionCPU(dispatch)
        end = session.finish((126, {10: ("host", 2.0, 10), 11: ("Renderer", 1.5, 10)}))
        self.assertEqual(pre["total"], 2)
        self.assertEqual(pre["roles"]["Renderer"], 0.75)
        self.assertEqual(pre["total"] + end["total"], 4)

    def test_count_short_lived_renderers_and_exclude_existing_cpu(self):
        start = (20, {10: ("host", 4.0, 10), 11: ("Renderer", 1.0, 10)})
        clock = bench.SessionCPU(start)
        clock.add(10, "host", 4.1)
        clock.add(11, "Renderer", 1.5)
        clock.add(12, "Renderer", 0.2)
        clock.add(12, "Renderer", 0.5)
        first = clock.finish((35, {10: ("host", 4.25, 10), 13: ("Renderer", 0.75, 10)}))
        self.assertEqual(first["departed"], 2)
        self.assertEqual(first["roles"], {"host": 0.25, "Renderer": 1.75})
        end = (135, {10: ("host", 4.5, 10), 13: ("Renderer", 1.0, 10)})
        clock.finish(end)
        result = clock.finish(end)
        self.assertEqual(first["total"], 2)
        self.assertEqual(result["total"], 2.5)
        self.assertEqual(result["roles"]["Renderer"], 2)

    def test_process_can_exit_between_enumeration_and_read(self):
        clock = bench.SessionCPU((0, {}))
        with (
            patch.object(bench, "tree", return_value={12: "Renderer"}),
            patch.object(
                bench.psutil, "Process", side_effect=bench.psutil.NoSuchProcess(12)
            ),
        ):
            clock.poll(10)
        result = clock.finish((2, {}))
        self.assertEqual(result["total"], 0)
        self.assertEqual(result["polls"], 1)


if __name__ == "__main__":
    unittest.main()
