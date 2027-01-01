#!/usr/bin/env bash
# Selftest for scripts/check-settings-frames.py. The checker has to accept the answer the flow is supposed to produce
# and reject the ones it must not: a relaunch that came back on the old theme, and a pair of frames where nothing
# changed at all. Synthetic frames, so this runs anywhere Pillow does.
set -u
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
fails=0

python3 - "$tmp" <<'PY'
import sys
from PIL import Image
d = sys.argv[1]
Image.new("RGB", (300, 600), (17, 17, 16)).save(f"{d}/dark.png")
Image.new("RGB", (300, 600), (245, 245, 244)).save(f"{d}/light.png")
PY

run() { python3 scripts/check-settings-frames.py --before "$1" --after "$2" --relaunch "$3" >"$tmp/out" 2>&1; echo $?; }

code=$(run "$tmp/dark.png" "$tmp/light.png" "$tmp/light.png")
if [ "$code" = 0 ]; then echo "case 1 pass: dark -> light -> light accepted"
else echo "case 1 FAIL: expected acceptance, got exit $code"; sed -n '1,5p' "$tmp/out"; fails=$((fails+1)); fi

code=$(run "$tmp/dark.png" "$tmp/light.png" "$tmp/dark.png")
if [ "$code" != 0 ]; then echo "case 2 pass: a relaunch that came back dark is rejected ($(grep -c '::error::' "$tmp/out") error line)"
else echo "case 2 FAIL: a relaunch on the old theme was accepted"; fails=$((fails+1)); fi

code=$(run "$tmp/dark.png" "$tmp/dark.png" "$tmp/dark.png")
if [ "$code" != 0 ]; then echo "case 3 pass: frames where nothing changed are rejected"
else echo "case 3 FAIL: an unchanged run was accepted"; fails=$((fails+1)); fi

# Case 4: the expectations are arguments, so the Android flow (system light -> dark) is read by the same checker and
# a run that produced the iOS pair would be rejected for it.
code=$(python3 scripts/check-settings-frames.py --before "$tmp/light.png" --after "$tmp/dark.png" --relaunch "$tmp/dark.png" \
         --before-is light --after-is dark --relaunch-is dark >"$tmp/out" 2>&1; echo $?)
if [ "$code" = 0 ]; then echo "case 4 pass: light -> dark -> dark accepted when that is what was asked for"
else echo "case 4 FAIL: the Android ordering was rejected"; sed -n '1,5p' "$tmp/out"; fails=$((fails+1)); fi

code=$(python3 scripts/check-settings-frames.py --before "$tmp/dark.png" --after "$tmp/light.png" --relaunch "$tmp/light.png" \
         --before-is light --after-is dark --relaunch-is dark >"$tmp/out" 2>&1; echo $?)
if [ "$code" != 0 ]; then echo "case 5 pass: the iOS pair is rejected when the Android ordering was asked for"
else echo "case 5 FAIL: the wrong pair was accepted"; fails=$((fails+1)); fi

echo "settings frames: 5 cases, $fails failed"
[ "$fails" -eq 0 ]
