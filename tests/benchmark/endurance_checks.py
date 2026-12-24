"""Offline regression checks for the endurance verdict and distributions."""

import unittest
from types import SimpleNamespace

import endurance


class Verdict(unittest.TestCase):
    def setUp(self):
        self.options = SimpleNamespace(rounds=1, gpu_seconds=10)
        self.samples = [
            {"stage": k, "footprint_mib": 100 + i, "processes": {"Native bridge": 1}}
            for i, k in enumerate(endurance.MEMORY_STAGES)
        ]
        self.media = {
            "adaptive": [{"width": w} for w in (640, 1280, 640, 1280)],
            "duration": 16,
            "hidden": False,
            "segments": [{"tier": i} for i in (0, 1, 1, 0, 0, 1, 1, 1)],
            "seeks": [{"target": t, "displayed": t + 0.03} for t in (2.25, 12.25)],
            "pulses": [
                {"epoch": i, "video_minus_marker_ms": -15}
                for i in [0, 0, 0, 0, 0, 0, 1, 2]
            ],
        }
        self.gpu = {
            "hidden": False,
            "fallback": False,
            "elapsed_ms": 10000,
            "frames": 600,
        }
        self.results = {
            "finish": self.media,
            "gpu_end": self.gpu,
            "pointer": {"status": "unavailable"},
            "picture": {"status": "unavailable"},
            "loaded": {
                "switches": [
                    {"visible_ms": i, "second_frame_ms": i + 10} for i in range(10)
                ]
            },
        }

    def summary(self):
        return endurance.summarize(self.results, self.samples, self.options)

    def test_nominal(self):
        result = self.summary()
        self.assertEqual(result["failures"], [])
        self.assertEqual(result["settled_minus_baseline_mib"], 3)
        self.assertEqual(result["absolute_marker_offset_ms"]["p95"], 15)
        self.assertEqual(result["second_frame_ms"]["median"], 14.5)
        self.assertEqual(endurance.distribution(range(1, 21))["p95"], 19)

    def test_decode_must_follow_download_choices(self):
        self.media["adaptive"].pop()
        self.assertIn("adaptive decoder transitions", self.summary()["failures"])

    def test_bad_audio_or_seek(self):
        self.media["pulses"][0]["video_minus_marker_ms"] = -300
        self.media["seeks"][0]["displayed"] = 11
        failures = self.summary()["failures"]
        self.assertIn("audio marker timing", failures)
        self.assertIn("first frame after seeking", failures)

    def test_missing_samples_and_interrupted_rendering(self):
        self.samples[1]["footprint_mib"] = None
        self.gpu.update(hidden=True, elapsed_ms=9000)
        self.assertEqual(len(self.summary()["failures"]), 3)


if __name__ == "__main__":
    unittest.main()
