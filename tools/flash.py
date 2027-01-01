#!/usr/bin/env python3
"""Scan a recorded video frame by frame for 1- or 2-frame visual flashes and dropouts.

Detects:
  - Whole-frame A-B-A flashes (1 or 2 consecutive frames differing sharply from both neighbors
    while the neighbors match each other much more closely).
  - Whole-frame blank/dark dropouts (e.g. a single black or collapsed frame).
  - Bottom dialogue-box dropouts (missing plate or text region for 1-2 frames, including
    sentence -> blank -> answers transitions).
  - Localized HUD-bar dropouts (left/right lower corners or top/middle/bottom strips).

Streaming decode uses a tiny ring buffer (6 frames at scaled grayscale resolution), so multi-GB
videos scan with negligible RAM. Uses ffmpeg + numpy + stdlib only.

Usage:
  python tools/flash.py <video.mp4> [--fps-info] [--json out.json] [--strip-dir dir]
                        [--width 160] [--height 120] [--threads 2] [--max-run 2]
                        [--min-diff 10.0] [--ac-ratio 0.55]
"""

from __future__ import annotations

import argparse
import collections
import dataclasses
import json
import subprocess
import sys
from pathlib import Path
from typing import Iterator

import numpy as np


@dataclasses.dataclass(frozen=True)
class FlashEvent:
    frame_idx: int
    second: float
    run_len: int
    kind: str
    diff_ab: float
    diff_bc: float
    diff_ac: float
    region_note: str


@dataclasses.dataclass(frozen=True)
class DetectConfig:
    max_run: int = 2
    min_diff: float = 10.0
    ac_ratio: float = 0.55
    bot_min_diff: float = 8.0
    bot_ac_ratio: float = 0.62
    hud_min_diff: float = 8.5
    hud_ac_ratio: float = 0.50
    blank_abs_max: float = 6.0
    blank_rel_ratio: float = 0.25
    blank_neighbor_min: float = 15.0
    pair_sim_ratio: float = 0.35
    same_eps: float = 0.5
    spike_min_diff: float = 15.0
    spike_min_cos: float = 0.35


def _cos_sim(u: np.ndarray, v: np.ndarray) -> float:
    nu = float(np.linalg.norm(u))
    nv = float(np.linalg.norm(v))
    if nu < 1e-6 or nv < 1e-6:
        return 0.0
    return float(np.dot(u.ravel(), v.ravel()) / (nu * nv))


def probe_fps(path: Path) -> float:
    cmd = [
        "ffprobe",
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=r_frame_rate",
        "-of",
        "csv=p=0",
        str(path),
    ]
    out = subprocess.check_output(cmd, text=True).strip()
    if "/" in out:
        num_s, den_s = out.split("/", 1)
        num, den = float(num_s), float(den_s)
        return num / den if den > 0 else 60.0
    val = float(out) if out else 60.0
    return val if val > 0 else 60.0


def iter_gray_frames(
    path: Path, width: int, height: int, threads: int = 2
) -> Iterator[np.ndarray]:
    cmd = [
        "ffmpeg",
        "-v",
        "error",
        "-threads",
        str(threads),
        "-i",
        str(path),
        "-vf",
        f"scale={width}:{height}",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "gray",
        "-",
    ]
    frame_bytes = width * height
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    assert proc.stdout is not None
    try:
        while True:
            buf = proc.stdout.read(frame_bytes)
            if len(buf) < frame_bytes:
                break
            yield np.frombuffer(buf, dtype=np.uint8).reshape(height, width).astype(np.float32)
    finally:
        proc.stdout.close()
        stderr = proc.stderr.read().decode("utf-8", "replace") if proc.stderr else ""
        if proc.stderr:
            proc.stderr.close()
        rc = proc.wait()
        if rc != 0:
            raise RuntimeError(f"ffmpeg failed ({rc}) on {path}: {stderr.strip()}")


def _mean_abs(a: np.ndarray, b: np.ndarray) -> float:
    return float(np.mean(np.abs(a - b)))


def _describe_regions(a: np.ndarray, b: np.ndarray, c: np.ndarray) -> str:
    h, w = a.shape
    bands = [
        ("top", slice(0, h // 3), slice(0, w)),
        ("mid", slice(h // 3, (2 * h) // 3), slice(0, w)),
        ("bot", slice((2 * h) // 3, h), slice(0, w)),
    ]
    hits: list[str] = []
    for name, ys, xs in bands:
        ab = _mean_abs(a[ys, xs], b[ys, xs])
        bc = _mean_abs(b[ys, xs], c[ys, xs])
        ac = _mean_abs(a[ys, xs], c[ys, xs])
        peak = min(ab, bc)
        if peak >= 6.0 and ac <= 0.65 * peak:
            hits.append(f"{name}:{peak:.1f}")
    if len(hits) == 3:
        return "whole"
    if hits:
        return ",".join(hits)
    # Check lower-left / lower-right HUD corners if bands didn't trigger.
    y0, y1 = int(h * 0.72), int(h * 0.96)
    corners = [
        ("hud_l", slice(y0, y1), slice(0, int(w * 0.42))),
        ("hud_r", slice(y0, y1), slice(int(w * 0.58), w)),
    ]
    for name, ys, xs in corners:
        ab = _mean_abs(a[ys, xs], b[ys, xs])
        bc = _mean_abs(b[ys, xs], c[ys, xs])
        ac = _mean_abs(a[ys, xs], c[ys, xs])
        peak = min(ab, bc)
        if peak >= 6.0 and ac <= 0.65 * peak:
            hits.append(f"{name}:{peak:.1f}")
    return ",".join(hits) if hits else "whole"


def _classify_window(
    a: np.ndarray,
    mid: list[np.ndarray],
    c: np.ndarray,
    cfg: DetectConfig,
) -> tuple[str, float, float, float, str] | None:
    b = mid[0]
    if len(mid) == 2:
        ab_all = _mean_abs(a, b)
        bc_all = _mean_abs(b, c)
        b_sim = _mean_abs(mid[0], mid[1])
        # Reject runs where the two middle frames are unrelated (e.g. fast motion or scene cut).
        if b_sim > max(cfg.same_eps, cfg.pair_sim_ratio * min(ab_all, bc_all)):
            # Still allow if both middle frames are blank.
            both_blank = (
                float(mid[0].mean()) <= cfg.blank_abs_max
                and float(mid[1].mean()) <= cfg.blank_abs_max
            )
            if not both_blank:
                return None

    h, w = a.shape
    diff_ab = _mean_abs(a, b)
    diff_bc = _mean_abs(b, c)
    diff_ac = _mean_abs(a, c)
    peak = min(diff_ab, diff_bc)

    # 1) Whole-frame blank/dark drop.
    ma, mb, mc = float(a.mean()), float(b.mean()), float(c.mean())
    if (mb <= cfg.blank_abs_max and min(ma, mc) >= cfg.blank_neighbor_min) or (
        min(ma, mc) >= cfg.blank_neighbor_min and mb <= cfg.blank_rel_ratio * min(ma, mc)
    ):
        if len(mid) == 1 or float(mid[1].mean()) <= max(cfg.blank_abs_max, cfg.blank_rel_ratio * min(ma, mc)):
            return ("blank_frame", diff_ab, diff_bc, diff_ac, "whole")

    # 2) Whole-frame A-B-A flash.
    if peak >= cfg.min_diff and diff_ac <= cfg.ac_ratio * peak:
        note = _describe_regions(a, b, c)
        return ("aba_flash", diff_ab, diff_bc, diff_ac, note)

    # 2b) Whole-frame transient spike (catches A -> blank-plate -> C where A and C differ,
    # e.g. dialogue sentence -> no-box -> answers with a simultaneous camera jump).
    # Smooth motion has cos(B-A, B-C) ~ -1.0; a spike leaving both A and C has cos > 0.
    if peak >= cfg.spike_min_diff:
        cos_v = _cos_sim(b - a, b - c)
        if cos_v >= cfg.spike_min_cos:
            note = _describe_regions(a, b, c)
            return ("spike_flash", diff_ab, diff_bc, diff_ac, f"{note},cos={cos_v:.2f}")

    # 3) Lower HUD-corner dropout (when middle of bottom strip stays calm, distinguishing a
    # corner HUD bar from a full-width dialogue plate).
    y0, y1 = int(h * 0.72), int(h * 0.96)
    mid_xs = slice(int(w * 0.42), int(w * 0.58))
    mid_quiet = min(_mean_abs(a[y0:y1, mid_xs], b[y0:y1, mid_xs]), _mean_abs(b[y0:y1, mid_xs], c[y0:y1, mid_xs])) < 3.0
    if mid_quiet:
        for tag, xs in [("hud_l", slice(0, int(w * 0.42))), ("hud_r", slice(int(w * 0.58), w))]:
            ab_h = _mean_abs(a[y0:y1, xs], b[y0:y1, xs])
            bc_h = _mean_abs(b[y0:y1, xs], c[y0:y1, xs])
            ac_h = _mean_abs(a[y0:y1, xs], c[y0:y1, xs])
            peak_h = min(ab_h, bc_h)
            if peak_h >= cfg.hud_min_diff and ac_h <= cfg.hud_ac_ratio * peak_h:
                if len(mid) == 1 or _mean_abs(mid[0][y0:y1, xs], mid[1][y0:y1, xs]) <= max(
                    cfg.same_eps, cfg.pair_sim_ratio * peak_h
                ):
                    return ("hud_blink", ab_h, bc_h, ac_h, f"{tag}:{peak_h:.1f}")

    # 4) Bottom dialogue-box dropout (covers dark/bright box toggles & sentence->blank->answers).
    y_bot = int(h * 0.66)
    ab_bot = _mean_abs(a[y_bot:, :], b[y_bot:, :])
    bc_bot = _mean_abs(b[y_bot:, :], c[y_bot:, :])
    ac_bot = _mean_abs(a[y_bot:, :], c[y_bot:, :])
    peak_bot = min(ab_bot, bc_bot)
    # Require top/mid to stay calmer or shift in sync (reject clean full-screen pans).
    if peak_bot >= cfg.bot_min_diff and ac_bot <= cfg.bot_ac_ratio * peak_bot:
        # Also ensure a clear box-plate transition (not just a single moving foot or grass blade).
        if len(mid) == 1 or _mean_abs(mid[0][y_bot:, :], mid[1][y_bot:, :]) <= max(
            cfg.same_eps, cfg.pair_sim_ratio * peak_bot
        ):
            return ("box_blink", ab_bot, bc_bot, ac_bot, f"bot:{peak_bot:.1f}")

    return None


def detect_flashes_from_iter(
    frames: Iterator[np.ndarray],
    fps: float,
    cfg: DetectConfig | None = None,
) -> tuple[list[FlashEvent], int]:
    """Run streaming A-B-A / dropout detection over an iterator of 2D float32 frames."""
    c_cfg = cfg or DetectConfig()
    max_run = max(1, c_cfg.max_run)
    win_len = max_run + 2  # A + max_run B frames + C
    buf: collections.deque[tuple[int, np.ndarray]] = collections.deque()
    events: list[FlashEvent] = []
    total = 0

    def process_head(allow_flush: bool) -> None:
        if len(buf) < 3:
            return
        idx_a, frame_a = buf[0]
        # Prefer the longest matching run starting at idx_a + 1 (so 2-frame holds emit once).
        max_try = min(max_run, len(buf) - 2)
        if not allow_flush and len(buf) < win_len:
            return
        best: FlashEvent | None = None
        for rlen in range(max_try, 0, -1):
            mid = [buf[k][1] for k in range(1, 1 + rlen)]
            frame_c = buf[1 + rlen][1]
            res = _classify_window(frame_a, mid, frame_c, c_cfg)
            if res is not None:
                kind, ab, bc, ac, note = res
                # Skip if a 1-frame window only triggered because frame B2 equals B1 (handled by rlen=2).
                if rlen == 1 and max_try >= 2:
                    next_b = buf[2][1]
                    if _mean_abs(mid[0], next_b) <= c_cfg.same_eps:
                        continue
                idx_b = idx_a + 1
                best = FlashEvent(
                    frame_idx=idx_b,
                    second=round(idx_b / fps, 3),
                    run_len=rlen,
                    kind=kind,
                    diff_ab=round(ab, 2),
                    diff_bc=round(bc, 2),
                    diff_ac=round(ac, 2),
                    region_note=note,
                )
                break
        if best is not None:
            # Deduplicate overlapping windows covering the same flash run.
            if not events or best.frame_idx >= events[-1].frame_idx + events[-1].run_len:
                events.append(best)

    for idx, frame in enumerate(frames):
        total = idx + 1
        buf.append((idx, frame))
        if len(buf) >= win_len:
            process_head(allow_flush=False)
            buf.popleft()

    while len(buf) >= 3:
        process_head(allow_flush=True)
        buf.popleft()

    return events, total


def scan_video(
    path: Path,
    width: int = 160,
    height: int = 120,
    threads: int = 2,
    cfg: DetectConfig | None = None,
) -> tuple[list[FlashEvent], int, float]:
    fps = probe_fps(path)
    events, total = detect_flashes_from_iter(
        iter_gray_frames(path, width, height, threads), fps, cfg
    )
    return events, total, fps


def save_strip(video: Path, event: FlashEvent, out_path: Path, threads: int = 2) -> None:
    """Save a small A | B | C horizontal strip PNG for visual confirmation."""
    from PIL import Image

    idx_a = max(0, event.frame_idx - 1)
    idx_b = event.frame_idx
    idx_c = event.frame_idx + event.run_len
    sel = f"eq(n\\,{idx_a})+eq(n\\,{idx_b})+eq(n\\,{idx_c})"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        "ffmpeg",
        "-y",
        "-v",
        "error",
        "-threads",
        str(threads),
        "-i",
        str(video),
        "-vf",
        f"select='{sel}',scale=320:240,tile=3x1",
        "-fps_mode",
        "passthrough",
        "-frames:v",
        "1",
        str(out_path),
    ]
    subprocess.check_call(cmd)
    # Confirm non-empty PNG.
    with Image.open(out_path) as img:
        img.verify()


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Detect 1-2 frame A-B-A flashes and dropouts in a video.")
    ap.add_argument("video", type=Path, help="Path to MP4/video file")
    ap.add_argument("--width", type=int, default=160)
    ap.add_argument("--height", type=int, default=120)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--max-run", type=int, default=2)
    ap.add_argument("--min-diff", type=float, default=10.0)
    ap.add_argument("--ac-ratio", type=float, default=0.55)
    ap.add_argument("--json", type=Path, default=None, help="Optional JSON output path")
    ap.add_argument("--strip-dir", type=Path, default=None, help="Save A/B/C strips here")
    ap.add_argument("--max-strips", type=int, default=6)
    args = ap.parse_args(argv)

    cfg = DetectConfig(max_run=args.max_run, min_diff=args.min_diff, ac_ratio=args.ac_ratio)
    events, total, fps = scan_video(args.video, args.width, args.height, args.threads, cfg)
    print(f"{args.video.name}: frames={total} fps={fps:.3f} flashes={len(events)}")
    for ev in events:
        print(
            f"  f={ev.frame_idx} t={ev.second:7.3f}s len={ev.run_len} "
            f"kind={ev.kind:11s} ab={ev.diff_ab:5.2f} bc={ev.diff_bc:5.2f} ac={ev.diff_ac:5.2f} "
            f"region={ev.region_note}"
        )

    if args.strip_dir is not None:
        for ev in events[: args.max_strips]:
            out = args.strip_dir / f"{args.video.stem}_f{ev.frame_idx}_{ev.kind}.png"
            save_strip(args.video, ev, out, args.threads)

    if args.json is not None:
        payload = {
            "video": str(args.video),
            "frames": total,
            "fps": fps,
            "events": [dataclasses.asdict(ev) for ev in events],
        }
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(payload, indent=2), encoding="utf-8")

    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
