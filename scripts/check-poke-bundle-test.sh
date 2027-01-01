#!/usr/bin/env bash
# Selftest for the two bundle scans in ios.yml (the shipped bundle must carry no simulator poke path; the Debug
# bundle must carry it). It builds two throwaway bundles and runs the same pipeline the workflow runs, so the
# scan is shown to find the literal when it is there and to miss it when it is not - a scan that only ever says
# "none" would pass the shipped-side check while proving nothing.
#
# Case 1 (must find): the literal lives in koko.debug.dylib, not in koko - the shape run 53114861400 was blind to.
# Case 2 (must not find): a bundle with the same file layout and no literal.
set -u
lit='sim-poke-please-print-the-view-line'
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
fails=0

# Same two commands the workflow runs: -l for which files carry the literal, -o|wc -l for how many times.
scan()   { grep -ral "$lit" "$1" || true; }
count()  { grep -rao "$lit" "$1" | wc -l | tr -d ' '; }

# case 1
mkdir -p "$tmp/one/koko.app"
head -c 4096 /dev/urandom > "$tmp/one/koko.app/koko"
{ head -c 4096 /dev/urandom; printf '%s' "$lit"; head -c 4096 /dev/urandom; } > "$tmp/one/koko.app/koko.debug.dylib"
got=$(scan "$tmp/one/koko.app")
if [ -n "$got" ] && printf '%s' "$got" | grep -q 'koko.debug.dylib$'; then
  echo "case 1 pass: found in koko.debug.dylib -> $got"
else
  echo "case 1 FAIL: expected the literal in koko.debug.dylib, got '${got:-nothing}'"; fails=$((fails+1))
fi

# case 2
mkdir -p "$tmp/two/koko.app"
head -c 4096 /dev/urandom > "$tmp/two/koko.app/koko"
head -c 4096 /dev/urandom > "$tmp/two/koko.app/koko.debug.dylib"
got=$(scan "$tmp/two/koko.app")
if [ -z "$got" ]; then
  echo "case 2 pass: nothing found in a bundle without the literal"
else
  echo "case 2 FAIL: expected nothing, got '$got'"; fails=$((fails+1))
fi

# case 3: the count the workflow prints has to come out right, not just the file list
mkdir -p "$tmp/three/koko.app"
{ head -c 2048 /dev/urandom; printf '%s' "$lit"; head -c 64 /dev/urandom; printf '%s' "$lit"; } > "$tmp/three/koko.app/koko"
n=$(count "$tmp/three/koko.app")
if [ "$n" -eq 2 ]; then echo "case 3 pass: counted 2 occurrences in one file"
else echo "case 3 FAIL: expected 2 occurrences, got $n"; fails=$((fails+1)); fi

echo "poke bundle scan: 3 cases, $fails failed"
[ "$fails" -eq 0 ]
