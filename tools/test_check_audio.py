"""The limiter check accepts rare deep falls and still refuses a bad limiter: python -m unittest tools/test_check_audio.py"""

import unittest

import numpy as np

from check_audio import RATE, limiter

STEP = 0.0107


def hold(cuts, dip_db=12.0):
    """Revs and sound of a held limiter; `cuts` are (seconds of the whole cycle, fall in rpm)."""
    t = np.arange(1.8, 5.0, STEP)
    rpm, level = np.full(len(t), 8700.0), np.zeros(int(5.2 * RATE))
    at, k = 1.85, 0
    while at < 5.0:
        length, fall = cuts[k % len(cuts)]
        part = (t - at) / length
        inside = (part >= 0) & (part < 1)
        rpm[inside] = 8700 - fall * np.interp(part[inside], [0, 0.75, 1], [0, 1, 0])
        level[int((at + 0.02) * RATE) : int((at + 0.75 * length) * RATE)] = -dip_db
        at, k = at + length, k + 1
    rpm[np.searchsorted(t, 1.85 + np.cumsum([cuts[i % len(cuts)][0] for i in range(40)])).clip(0, len(t) - 1)] = 8720
    return t, rpm, 0.1 * np.random.default_rng(1).standard_normal(len(level)) * 10 ** (level / 20)


def failures(cuts, **kw):
    return [c["check"] for c in limiter(*hold(cuts, **kw)) if not c["ok"]]


EVEN = [(0.13, 520), (0.15, 560), (0.14, 540)]


class Limiter(unittest.TestCase):
    def test_even_cuts_pass_with_and_without_a_rare_deep_fall(self):
        self.assertEqual(failures(EVEN * 5), [])
        self.assertEqual(failures(EVEN * 4 + [(0.55, 2200)]), [])

    def test_frequent_deep_falls_fail(self):
        self.assertIn("limiter: deep falls in 3.2 s", failures(EVEN + [(0.55, 2200)]))

    def test_a_deep_fall_far_down_fails(self):
        self.assertIn("limiter: revs at the bottom of a deep fall", failures(EVEN * 4 + [(0.7, 3600)]))

    def test_bad_ordinary_cuts_fail_beside_a_deep_fall(self):
        deep = [(0.55, 2200)]
        self.assertIn("limiter: ordinary cuts per second", failures([(0.08, 500), (0.09, 520)] * 6 + deep))
        self.assertIn("limiter: fall of the revs in them, mean", failures([(0.13, 250), (0.15, 270)] * 6 + deep))
        self.assertIn("limiter: dip of the level in them", failures(EVEN * 4 + deep, dip_db=5.0))
        self.assertIn("limiter: their unevenness", failures([(0.05, 400), (0.05, 400), (0.05, 400), (0.36, 700)]))


if __name__ == "__main__":
    unittest.main()
