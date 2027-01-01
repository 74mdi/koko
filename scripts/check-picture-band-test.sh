#!/usr/bin/env bash
# The band check, exercised against two real frames instead of a simulator run: the frame the check was written for
# (passes) and the same frame with its band cut to 347 px, which is what the old lower-half scan effectively measured
# (fails). Two answers from one instrument, in a second.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
fx="$here/../ios/fixtures/picture-band"
if "$here/check-picture-band.py" "$fx/big-picture-frame.png" > /tmp/band-pass.txt 2>&1; then
  grep -q "picture band 720 px tall (240.0 pt)" /tmp/band-pass.txt || { echo "FAIL: the good frame did not report a 720 px band"; cat /tmp/band-pass.txt; exit 1; }
else
  echo "FAIL: the frame with the 720 px band was rejected"; cat /tmp/band-pass.txt; exit 1
fi
if "$here/check-picture-band.py" "$fx/band-cut-to-347.png" > /tmp/band-fail.txt 2>&1; then
  echo "FAIL: the frame with a 347 px band was accepted - the check cannot tell them apart"; cat /tmp/band-fail.txt; exit 1
fi
grep -q "no run of saturated rows is 720 px tall" /tmp/band-fail.txt || { echo "FAIL: the bad frame was rejected for the wrong reason"; cat /tmp/band-fail.txt; exit 1; }
echo "picture band: 2 cases pass (720 px accepted, 347 px rejected)"

# The desktop frame is 1x, and the picture is 360 px of a 1200 px window: the band is 240 px tall and covers only about
# 30% of the sampled columns. A fixed "more than 60 saturated samples" threshold - which the first version had - called a
# correct desktop frame a frame with no picture in it. These two frames are that shape, made here so the fixture does
# not depend on a runner.
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
python3 - "$tmp" <<'PYMAKE'
import sys
from PIL import Image
d = sys.argv[1]

def band(path, y0, y1):
    im = Image.new("RGB", (1200, 900), (40, 40, 40))
    for y in range(y0, y1):
        for x in range(420, 780):
            im.putpixel((x, y), (200, 30, 160))
    im.save(path)

band(d + "/desk-240.png", 300, 540)
band(d + "/desk-700.png", 200, 900)
PYMAKE
if "$here/check-picture-band.py" "$tmp/desk-240.png" --expect-px 240 --scale 1 > /tmp/band-desk-ok.txt 2>&1; then
  grep -q "picture band 240 px tall (240.0 pt)" /tmp/band-desk-ok.txt || { echo "FAIL: the desktop frame's band was found but not reported as 240 pt"; cat /tmp/band-desk-ok.txt; exit 1; }
  echo "case 3 pass: a 240 px band in a 1200 px window is accepted at 1x"
else
  echo "FAIL: a correct desktop frame was rejected"; cat /tmp/band-desk-ok.txt; exit 1
fi
if "$here/check-picture-band.py" "$tmp/desk-700.png" --expect-px 240 --scale 1 > /tmp/band-desk-bad.txt 2>&1; then
  echo "FAIL: a 700 px band was accepted as the 240 px picture"; cat /tmp/band-desk-bad.txt; exit 1
fi
echo "case 4 pass: a 700 px band is rejected at 1x"
echo "picture band: 4 cases pass (720 px accepted, 347 px rejected, 240 px accepted at 1x, 700 px rejected at 1x)"
