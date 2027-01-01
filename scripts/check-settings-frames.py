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
    # Which screen each frame is supposed to be. The iOS flow starts on the dark theme and changes to light; the
    # Android one starts on the system theme (light on the emulator) and changes to dark. The expectations are
    # arguments so the same checker reads both, and so a run cannot pass by matching the wrong pair.
    ap.add_argument("--before-is", choices=("dark", "light"), default="dark")
    ap.add_argument("--after-is", choices=("dark", "light"), default="light")
    ap.add_argument("--relaunch-is", choices=("dark", "light"), default="light")
    a = ap.parse_args()

    fails = 0

    def check(path, want, what):
        nonlocal fails
        m, size = median_luma(path)
        print(f"{what}: median luma {m:.3f} in {size[0]}x{size[1]}, expected {want}")
        if want == "dark" and m >= DARK:
            print(f"::error::{what}: not a dark screen ({m:.3f} >= {DARK})")
            fails += 1
        if want == "light" and m <= LIGHT:
            print(f"::error::{what}: not a light screen ({m:.3f} <= {LIGHT})")
            fails += 1

    check(a.before, a.before_is, "before the refusal")
    check(a.after, a.after_is, "after the refusal")
    check(a.relaunch, a.relaunch_is, "after the relaunch")

    print(f"settings frames: {fails} failed")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
