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
