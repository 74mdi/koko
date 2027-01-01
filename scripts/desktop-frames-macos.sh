#!/usr/bin/env bash
# The picture rule on the desktop client, on macOS, photographed from the released binary.
#
# The Linux frame has always come from a released binary; this does the same on a Mac. The way in is the client's own
# code: `koko-seed` (a test binary, never shipped) signs in with a persistent data dir, so `koko-cache.db` in that
# directory holds the server, the user and the token, and the GUI client started with the same `KOKO_DATA_DIR` restores
# the session instead of showing a login form. Nothing is typed into a window, and nothing new is compiled into the app
# that ships.
#
# Two legs, and they have to agree: the app prints `picture: id=... drawn_h=... cap=240.0 column=...` under
# KOKO_FRAME_LOG, and scripts/check-picture-band.py measures the pixels in the screenshot.
#
#   scripts/desktop-frames-macos.sh <released-binary> <tag> [expect-px]
set -euo pipefail

CLIENT=${1:?usage: desktop-frames-macos.sh <koko-client-macos> <tag> [expect-px] [scale]}
TAG=${2:?usage: desktop-frames-macos.sh <koko-client-macos> <tag> [expect-px] [scale]}
EXPECT_PX=${3:-240}
SCALE=${4:-1}
D=$(mktemp -d)
SHOT="desktop-picture-$TAG.png"
echo "working in $D; client $CLIENT"

test -x "$CLIENT" || { echo "::error::$CLIENT is not executable"; exit 1; }
PORT=8173
KOKO_FILES=$D/files KOKO_DB=$D/sim.db KOKO_BIND=127.0.0.1:$PORT ./target/release/koko-server > "$D/server.log" 2>&1 &
SRV=$!
trap 'kill $SRV ${APP:-} 2>/dev/null || true' EXIT
for i in $(seq 60); do sleep 0.5; if (exec 3<>/dev/tcp/127.0.0.1/$PORT) 2>/dev/null; then break; fi; done

# The picture, through the server's own HTTP surface and one socket frame, exactly as the Linux harness seeds it.
FIXTURE=${FIXTURE:-scripts/fixtures/picture-400x1200.png} node scripts/picseed.mjs "http://127.0.0.1:$PORT" > "$D/seed.json" 2> "$D/seed.err" || {
  echo "::error::seeding failed"; cat "$D/seed.err"; exit 1; }
echo "seed: $(cat "$D/seed.json")"

# The way in: sign in with the same core the client uses, persisting the token into the data dir the GUI will read.
mkdir -p "$D/app"
KOKO_SEED_DATA_DIR=$D/app ./target/debug/seed "http://127.0.0.1:$PORT" alice password123 general "hello from the mac" > "$D/seed2.log" 2>&1 || {
  echo "::error::the seeding sign-in failed, so the client would show a login form"; cat "$D/seed2.log"; exit 1; }
echo "signed in: $(ls "$D/app" 2>/dev/null | tr '\n' ' ')"
test -f "$D/app/koko-cache.db" || { echo "::error::the seeding sign-in wrote no cache, so the client has no session to restore"; ls -l "$D/app"; exit 1; }

KOKO_DATA_DIR=$D/app KOKO_FRAME_LOG=1 "$CLIENT" > "$D/client.log" 2>&1 &
APP=$!
# The window has to exist before a screenshot means anything: wait for the frame log to say the picture was drawn, not
# for a fixed number of seconds.
drawn=no
for i in $(seq 60); do
  sleep 1
  if grep -q "picture: id=" "$D/client.log" 2>/dev/null; then drawn=yes; break; fi
  if ! kill -0 "$APP" 2>/dev/null; then break; fi
done
echo "--- the app's own arithmetic"
grep -E "picture: id=|draw_image" "$D/client.log" | tail -5 || true
if [ "$drawn" != yes ]; then
  echo "::error::the client never logged a drawn picture, so a frame here would show whatever was on screen"
  tail -40 "$D/client.log"
  exit 1
fi

sleep 4
screencapture -x "$SHOT" || { echo "::error::screencapture failed"; exit 1; }
ls -l "$SHOT"

fail=0
# The app's own numbers first: the cap is 240 points and the column is the width the client drew into.
line=$(grep -o "picture: id=[^ ]* drawn_h=[0-9.]* cap=[0-9.]* column=[0-9.]*" "$D/client.log" | tail -1)
echo "client line: ${line:-<none>}"
case "$line" in
  *"drawn_h=240.0 cap=240.0"*) echo "the client says it drew the picture at the 240 point cap" ;;
  *) echo "::error::the client's own line does not say drawn_h=240.0 cap=240.0 (got: ${line:-none})"; fail=1 ;;
esac

# The runner's python has no Pillow (PEP 668), so the job makes a venv and passes it here rather than this script
# guessing. Without it the frame is measured by nothing and the run says "does not show the picture at the cap" - which
# is what the first macOS run reported about a frame that measured 240 px by hand.
PY=${PYTHON:-python3}
"$PY" scripts/check-picture-band.py "$SHOT" --expect-px "$EXPECT_PX" --scale "$SCALE" || fail=1
[ "$fail" -eq 0 ] || { echo "::error::the macOS frame does not show the picture at the cap"; exit 1; }
echo "desktop frame on macOS: the released binary drew the picture at the cap, and the frame measures it"
