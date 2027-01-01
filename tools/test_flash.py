#!/usr/bin/env python3
"""Synthetic unit tests for tools/flash.py (no game data)."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import flash  # noqa: E402


def _make_base(h: int = 120, w: int = 160, val: float = 40.0) -> np.ndarray:
    arr = np.full((h, w), val, dtype=np.float32)
    arr[int(h * 0.68) :, :] = 18.0  # dark dialogue plate
    return arr


class FlashTests(unittest.TestCase):
    def test_quiet_smooth_pan_has_zero_hits(self) -> None:
        h, w = 120, 160
        x = np.linspace(0.0, 255.0, w, dtype=np.float32)
        frames = [np.tile(np.roll(x, i * 2), (h, 1)) for i in range(60)]
        events, total = flash.detect_flashes_from_iter(iter(frames), fps=60.0)
        self.assertEqual(total, 60)
        self.assertEqual(events, [])

    def test_single_frame_aba_flash_caught(self) -> None:
        base = _make_base()
        bright = np.full_like(base, 180.0)
        frames = [base.copy() for _ in range(20)]
        frames[10] = bright
        events, _ = flash.detect_flashes_from_iter(iter(frames), fps=30.0)
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0].frame_idx, 10)
        self.assertEqual(events[0].run_len, 1)
        self.assertEqual(events[0].kind, "aba_flash")

    def test_two_frame_box_dropout_with_different_c(self) -> None:
        # Mimics 60 fps sentence -> 2-frame missing plate -> answers.
        sent = _make_base(val=30.0)
        sent[95:105, 20:100] = 200.0
        nobox = np.full_like(sent, 55.0)
        ans = _make_base(val=30.0)
        ans[90:112, 20:140] = 200.0
        frames = [sent.copy() for _ in range(10)] + [nobox.copy(), nobox.copy()] + [ans.copy() for _ in range(10)]
        events, _ = flash.detect_flashes_from_iter(iter(frames), fps=60.0)
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0].frame_idx, 10)
        self.assertEqual(events[0].run_len, 2)
        self.assertIn(events[0].kind, ("aba_flash", "box_blink"))

    def test_single_blank_frame_caught(self) -> None:
        base = _make_base(val=80.0)
        black = np.zeros_like(base)
        frames = [base.copy() for _ in range(15)]
        frames[7] = black
        events, _ = flash.detect_flashes_from_iter(iter(frames), fps=60.0)
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0].frame_idx, 7)
        self.assertEqual(events[0].kind, "blank_frame")

    def test_permanent_scene_cut_is_not_flash(self) -> None:
        a = _make_base(val=25.0)
        b = _make_base(val=160.0)
        frames = [a.copy() for _ in range(15)] + [b.copy() for _ in range(15)]
        events, _ = flash.detect_flashes_from_iter(iter(frames), fps=60.0)
        self.assertEqual(events, [])

    def test_hud_corner_dropout_caught(self) -> None:
        base = _make_base(val=50.0)
        base[98:110, 8:50] = 200.0  # HUD-sized lower-left bar (small whole-frame mean delta)
        drop = _make_base(val=50.0)
        frames = [base.copy() for _ in range(15)]
        frames[6] = drop
        events, _ = flash.detect_flashes_from_iter(iter(frames), fps=60.0)
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0].frame_idx, 6)
        self.assertEqual(events[0].kind, "hud_blink")

    def test_two_frame_spike_with_camera_shift_caught(self) -> None:
        # Mimics sentence -> missing box (brighter) -> shifted answers (different from A, high ac).
        sent = _make_base(val=30.0)
        sent[20:60, 40:100] = 90.0
        nobox = np.full_like(sent, 55.0)
        nobox[25:65, 55:115] = 110.0
        ans = _make_base(val=30.0)
        ans[40:80, 70:130] = 95.0
        ans[82:118, 10:150] = 15.0
        frames = [sent.copy() for _ in range(8)] + [nobox.copy(), nobox.copy()] + [ans.copy() for _ in range(8)]
        events, _ = flash.detect_flashes_from_iter(iter(frames), fps=60.0)
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0].frame_idx, 8)
        self.assertEqual(events[0].run_len, 2)
        self.assertIn(events[0].kind, ("aba_flash", "spike_flash"))


if __name__ == "__main__":
    unittest.main()
