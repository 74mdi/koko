#!/usr/bin/env python3
"""Does this simulator frame show the 400x1200 picture drawn at the 240-point cap?

Usage: check-picture-band.py FRAME.png

The picture in the seeded channel is a 400x1200 gradient, so every row of it is saturated (max - min > 30) and the
drawn picture is one run of saturated rows. At the 240-point cap on a 3x device that run is 720 px tall. The check
reads every run in the whole frame, because the first version scanned only the lower half "since the newest message is
the lower one" and on 2027-01-01 the band started above the middle: it reported 347 px of a 720 px picture and failed a
run whose frame was correct.

Two frames in ios/fixtures/picture-band/ exercise this in a second without a simulator - big-picture-frame.png passes
and band-cut-to-347.png fails - and scripts/check-picture-band-test.sh asserts exactly that.
"""
import sys

from PIL import Image


def runs_of_saturated_rows(im):
    w, h = im.size
    px = im.load()

    def sat(p):
        return max(p) - min(p) > 30

    runs, start, prev = [], None, None
    for y in range(h):
        on = sum(1 for x in range(0, w, 8) if sat(px[x, y])) > 60
        if on and start is None:
            start = y
        if not on and start is not None:
            runs.append((start, prev))
            start = None
        if on:
            prev = y
    if start is not None:
        runs.append((start, prev))
    return runs


def main(path):
    im = Image.open(path).convert("RGB")
    w, h = im.size
    runs = runs_of_saturated_rows(im)
    print("saturated runs (y0, y1, height):", [(a, b, b - a + 1) for a, b in runs])
    # Exact, not "about": the wide picture fills the same column and draws about 686 px tall, 34 px from the tall one.
    tall = [(a, b) for a, b in runs if abs((b - a + 1) - 720) <= 2]
    if not tall:
        print("no run of saturated rows is 720 px tall, so this frame does not show the 400x1200 picture drawn at the "
              "240-point cap (720 px at 3x); the runs above are what it does show")
        return 1
    a, b = tall[-1]
    print("picture band %d px tall (%.1f pt) at y %d..%d of a %dx%d frame" % (b - a + 1, (b - a + 1) / 3, a, b, w, h))
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: check-picture-band.py FRAME.png", file=sys.stderr)
        sys.exit(2)
    sys.exit(main(sys.argv[1]))
