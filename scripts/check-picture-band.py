#!/usr/bin/env python3
"""Does this simulator frame show the 400x1200 picture drawn at the 240-point cap?

Usage: check-picture-band.py FRAME.png [--expect-px 720] [--scale 3]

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
    # A row counts as part of the picture when enough of its sampled pixels are saturated. The threshold is a fraction
    # of the samples, not a fixed count: a fixed 60 assumed the picture spans most of a 1206 px phone frame, and on a
    # desktop window the picture is 360 px of a 1200 px window - 45 samples - so a correct desktop frame would have been
    # reported as having no picture at all.
    samples = len(range(0, w, 8))
    # At least 160 px of saturated row, and never more than a tenth of the frame. A fraction of the width alone was
    # wrong in the other direction: on a 1400 px screen with a 360 px column the picture is 26% of the width and was
    # reported as no picture at all.
    need = max(20, samples // 10)
    for y in range(h):
        on = sum(1 for x in range(0, w, 8) if sat(px[x, y])) >= need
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


def main(path, expect_px, scale):
    im = Image.open(path).convert("RGB")
    w, h = im.size
    runs = runs_of_saturated_rows(im)
    print("saturated runs (y0, y1, height):", [(a, b, b - a + 1) for a, b in runs])
    # Exact, not "about": the wide picture fills the same column and draws about 686 px tall, 34 px from the tall one.
    tall = [(a, b) for a, b in runs if abs((b - a + 1) - expect_px) <= 2]
    if not tall:
        print("no run of saturated rows is %d px tall, so this frame does not show the 400x1200 picture drawn at the "
              "240-point cap (%d px at %gx); the runs above are what it does show" % (expect_px, expect_px, scale))
        return 1
    a, b = tall[-1]
    print("picture band %d px tall (%.1f pt) at y %d..%d of a %dx%d frame" % (b - a + 1, (b - a + 1) / scale, a, b, w, h))
    return 0


if __name__ == "__main__":
    args = sys.argv[1:]
    if not args:
        print("usage: check-picture-band.py FRAME.png [--expect-px 720] [--scale 3]", file=sys.stderr)
        sys.exit(2)
    frame = args[0]
    expect_px, scale = 720, 3.0
    rest = args[1:]
    while rest:
        if rest[0] == "--expect-px":
            expect_px = int(rest[1]); rest = rest[2:]
        elif rest[0] == "--scale":
            scale = float(rest[1]); rest = rest[2:]
        else:
            print("unknown argument %r" % rest[0], file=sys.stderr); sys.exit(2)
    sys.exit(main(frame, expect_px, scale))
