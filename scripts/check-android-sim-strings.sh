#!/usr/bin/env bash
# Does this APK carry the debug way in?
#
# The Android app takes five intent extras that sign it in and open a screen, so the emulator job can photograph a
# state instead of tapping coordinates. That is a capability: anything on a device that can send an intent could point
# the app at a server and a password of its own choosing. The code lives in the `debug` source set, so a release build
# compiles none of it - and this reads the artifact to prove that, rather than trusting the source layout.
#
# Usage: scripts/check-android-sim-strings.sh <apk> present|absent
#   present  the positive control: a debug APK must carry the names, or this instrument cannot see them at all
#   absent   a release APK must carry none of them
set -euo pipefail

apk=${1:?usage: check-android-sim-strings.sh <apk> present|absent}
want=${2:?usage: check-android-sim-strings.sh <apk> present|absent}
test -f "$apk" || { echo "::error::no apk at $apk"; exit 1; }

tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
# The names live in the dex, not in the zip's file names, so the dex has to be extracted and searched as bytes.
unzip -p "$apk" 'classes*.dex' > "$tmp/dex.bin"
echo "dex bytes: $(stat -c %s "$tmp/dex.bin" 2>/dev/null || stat -f %z "$tmp/dex.bin")"

total=0
for name in koko_sim_server koko_sim_user koko_sim_pass koko_sim_open koko_sim_theme; do
  n=$(grep -ac "$name" "$tmp/dex.bin" || true)
  echo "  $name: ${n:-0}"
  total=$((total + ${n:-0}))
done

case "$want" in
  present)
    if [ "$total" -eq 0 ]; then
      echo "::error::this debug apk carries none of the simulator extra names, so the release-side check proves nothing"
      exit 1
    fi
    echo "the debug apk carries the simulator extra names, so the release-side check can see them"
    ;;
  absent)
    if [ "$total" -ne 0 ]; then
      echo "::error::this release apk carries the simulator extra names, so anything on the device that can send an intent can drive the app"
      exit 1
    fi
    echo "no simulator extra name in the release apk"
    ;;
  *) echo "::error::second argument must be present or absent"; exit 2 ;;
esac
