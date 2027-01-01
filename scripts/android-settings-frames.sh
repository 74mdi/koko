#!/usr/bin/env bash
# The settings footer, photographed on Android.
#
# The change is one sentence on a screen and its whole proof so far was a JVM test. This runs the real server behind
# scripts/sim-proxy.py (which refuses only `PUT /api/appearance`) on the host, and the app reaches it at 10.0.2.2:8081
# from the emulator. The state is asked for through intent extras - sign in, open the settings sheet, choose a theme -
# rather than by tapping coordinates: a flow driven by taps proves where a finger landed, not what the app does.
#
# Three frames: the state before any change (the footer naming the account, because that is what the account holds),
# the state after a refused write (the footer naming the failure), and the relaunch that used to lose it.
set -euo pipefail

root=${1:-.}
cd "$root"
apk=${APK:-android/app/build/outputs/apk/debug/app-debug.apk}
test -f "$apk" || { echo "::error::no debug apk at $apk"; exit 1; }

adb wait-for-device
# A deterministic starting point: the emulator's system theme is what "system" resolves to, and the first frame has to
# be the state before the change. Light is what the runner image comes up with; say so rather than hope.
adb shell cmd uimode night no
for s in window_animation_scale transition_animation_scale animator_duration_scale; do adb shell settings put global "$s" 0; done

adb install -r -t "$apk"
adb shell am force-stop app.koko || true
adb logcat -c

launch() {
  adb shell am start -n app.koko/.MainActivity \
    -e koko_sim_server http://10.0.2.2:8081 \
    -e koko_sim_user alice \
    -e koko_sim_pass password123 \
    -e koko_sim_open settings "$@"
}

adb shell pm list packages | grep -i koko || echo "::warning::the app is not installed"

# A warm-up against the real server, before the proxy is in the way. On a fresh install the launch sync publishes the
# default choice to the account, and if that write is the one refused, the footer names a failure from the very first
# screen and the promise never appears at all - which is what the first run of this script measured: `open failed=true`
# on an install that had never had a change made on it. One healthy launch settles the account, so the first frame is
# the footer naming the account, the second is a refusal of a change somebody made, and the third is that refusal
# surviving a launch.
adb logcat -c
adb shell am start -n app.koko/.MainActivity \
  -e koko_sim_server http://10.0.2.2:8080 \
  -e koko_sim_user alice \
  -e koko_sim_pass password123 >/dev/null
sleep 25
adb logcat -d -s koko-sim:I > android-settings-warmup.log || true
cat android-settings-warmup.log
adb shell am force-stop app.koko || true
sleep 2

launch -e koko_sim_theme dark
sleep 20
adb exec-out screencap -p > android-settings-promise.png
sleep 50
adb exec-out screencap -p > android-settings-refused.png
adb logcat -d -s koko-sim:I > android-settings-first.log || true
cat android-settings-first.log

adb shell am force-stop app.koko || true
adb logcat -c
launch
sleep 25
adb exec-out screencap -p > android-settings-relaunch.png
adb logcat -d -s koko-sim:I > android-settings-relaunch.log || true
cat android-settings-relaunch.log

fail=0
# If the trace is empty, the reason is usually in the log the app itself writes; print it before the assertions so a red
# run names the mechanism instead of only the missing line.
adb logcat -d | grep -iE "koko|AndroidRuntime|FATAL" | tail -40 || true
need() { grep -qF "$1" "$2" || { echo "::error::$2 has no line '$1', so the frame it belongs to proves nothing"; fail=1; }; }
need "settings: open failed=false" android-settings-first.log
need "settings: chose theme=dark" android-settings-first.log
need "settings: footer failed=true" android-settings-first.log
need "settings: open failed=true" android-settings-relaunch.log
if grep -qF "settings: footer failed=false" android-settings-relaunch.log; then
  echo "::error::the relaunch cleared the refusal, so the footer is promising the account again"
  fail=1
fi
python3 scripts/check-settings-frames.py --before android-settings-promise.png --after android-settings-refused.png \
  --relaunch android-settings-relaunch.png --before-is light --after-is dark --relaunch-is dark || fail=1
[ "$fail" -eq 0 ] || { echo "::error::the Android settings frames are not the states they are named for"; exit 1; }
echo "android settings frames: the account's sentence, the refusal, and the refusal still there after a relaunch"
