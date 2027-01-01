#!/usr/bin/env python3
"""The three settings frames have to show what the app's trace says they show.

The footer's sentence is asserted from the app's own trace, not read off the pixels - nothing here can read text. What
the pixels can settle is the other half: the theme actually changed on screen when the save was refused, and the
relaunch came back on that theme rather than on the old one. That is the part of the defect a test cannot show, because
a test asserts a value and a frame shows a screen.

Usage: scripts/check-settings-frames.py --before ios-settings-promise.png --after ios-settings-refused.png \
                                        --relaunch ios-settings-relaunch.png
"""
import argparse
import sys

from PIL import Image


def median_luma(path):
    im = Image.open(path).convert("RGB")
    px = list(im.getdata())
    lum = sorted((0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0 for r, g, b in px)
    return lum[len(lum) // 2], im.size


DARK = 0.30   # the dark themes sit near 0.07, the light ones near 0.95: the gap is wide on purpose
LIGHT = 0.60


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--before", required=True)
    ap.add_argument("--after", required=True)
    ap.add_argument("--relaunch", required=True)
    a = ap.parse_args()

    fails = 0
    m_before, size = median_luma(a.before)
    print(f"before the refusal: median luma {m_before:.3f} in {size[0]}x{size[1]}")
    if m_before >= DARK:
        print(f"::error::the frame before the refusal is not a dark screen ({m_before:.3f} >= {DARK}), so it is not the theme this flow chose")
        fails += 1

    m_after, size = median_luma(a.after)
    print(f"after the refusal: median luma {m_after:.3f} in {size[0]}x{size[1]}")
    if m_after <= LIGHT:
        print(f"::error::the frame after the refusal is not a light screen ({m_after:.3f} <= {LIGHT}), so the theme did not change on screen")
        fails += 1

    m_re, size = median_luma(a.relaunch)
    print(f"after the relaunch: median luma {m_re:.3f} in {size[0]}x{size[1]}")
    if m_re <= LIGHT:
        print(f"::error::the relaunch frame is not a light screen ({m_re:.3f} <= {LIGHT}), so the choice did not survive the launch")
        fails += 1

    print(f"settings frames: {fails} failed")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
