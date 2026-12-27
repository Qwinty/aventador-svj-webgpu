"""Counts pixels that blink: brightness that goes up and back (or down and back) from one picture to the next.

  python tools/jumps.py OLD NEW [NEW2 ...] [--box rear=1310,450,1550,690]...

OLD, NEW: a film, or a folder with the pictures of one (also a capture made with --orbit). All need the same views at the same
time. Without boxes the picture is cut into squares, and the ones that got worse against OLD are listed.

A mean over the whole picture hides a blinking brake caliper (+4 % on 2026-12-24, when one had 1500 blinking pixels), so
tools/pre_gauntlet.py asks this too. Counted is the second difference in time: a steady change, like new paint or light coming up, does
not count, and an edge that moves counts in both films.
"""
import argparse
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

LEVELS = 30  # of 255; what somebody sees blink on a dark part
SQUARE = 120
# A square got worse when it has this many blinking pixels per picture more than before, and this many times as many: an edge
# that moves and is a little brighter than before may give up to 1.8 times as many without blinking.
MORE, TIMES = 25, 2.0


def pictures(source: Path) -> list[Path]:
    """In the order of the film."""
    folder = source / "orbit" if (source / "orbit").is_dir() else source
    return sorted(f for f in folder.iterdir() if f.suffix in (".png", ".jpg"))


def blinking(files: list[Path]) -> np.ndarray:
    """How often each pixel jumped there and back, as a share of the pictures that have two neighbours."""
    if len(files) < 3:
        raise ValueError(f"needs at least 3 pictures, got {len(files)}")
    count, before = None, []
    for f in files:
        before.append(np.asarray(Image.open(f).convert("L"), np.int16))
        if len(before) == 3:
            jumped = np.abs(before[2] - 2 * before[1] + before[0]) > LEVELS
            count = jumped.astype(np.int32) if count is None else count + jumped
            before.pop(0)
    return count / (len(files) - 2)


def squares(blinks: np.ndarray) -> np.ndarray:
    """Blinking pixels per picture in each square."""
    h, w = blinks.shape
    padded = np.pad(blinks, ((0, -h % SQUARE), (0, -w % SQUARE)))
    return padded.reshape(padded.shape[0] // SQUARE, SQUARE, -1, SQUARE).sum(axis=(1, 3))


def worse(base: np.ndarray, cand: np.ndarray) -> list[dict]:
    """Squares that blink more than before, the worst first."""
    a, b = squares(base), squares(cand)
    found = [{"box": [int(x * SQUARE), int(y * SQUARE), int((x + 1) * SQUARE), int((y + 1) * SQUARE)], "base": round(float(a[y, x]), 1), "cand": round(float(b[y, x]), 1)}
             for y, x in np.argwhere((b > a + MORE) & (b > a * TIMES))]
    return sorted(found, key=lambda s: s["base"] - s["cand"])


def read(source: Path) -> np.ndarray:
    if source.is_dir():
        return blinking(pictures(source))
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run(["ffmpeg", "-loglevel", "error", "-i", str(source), f"{folder}/%05d.png"], check=True)
        return blinking(pictures(Path(folder)))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("films", type=Path, nargs="+")
    p.add_argument("--box", action="append", default=[], metavar="NAME=X0,Y0,X1,Y1")
    a = p.parse_args()
    boxes = {name: [int(v) for v in at.split(",")] for name, at in (b.split("=") for b in a.box)}
    base = None
    bad = False
    for film in a.films:
        now = read(film)
        print(f"{film}: {now.sum():.0f} blinking pixels per picture", *(f"{n} {now[y0:y1, x0:x1].sum():.1f}" for n, (x0, y0, x1, y1) in boxes.items()), sep="  ")
        if base is None:
            base = now
            continue
        for s in worse(base, now) if not boxes else []:
            bad = True
            print(f"  worse at {s['box']}: {s['base']} -> {s['cand']}")
    sys.exit(bad)


if __name__ == "__main__":
    main()
