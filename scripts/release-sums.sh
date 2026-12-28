#!/usr/bin/env bash
# The checksum file of a published release: show it, or put a known-good copy back.
#
# Written because restoring SHA256SUMS by hand, twice in one afternoon, is a sequence of commands someone has to
# remember exactly. This is that sequence, in one place:
#   scripts/release-sums.sh show v4.3.15                     # print the published file
#   scripts/release-sums.sh replace v4.3.15 snapshot.txt     # make the published file exactly snapshot.txt
#
# replace deletes the asset and uploads the new one, because the API's asset update does not take a body; there
# is a moment with no SHA256SUMS on the release, so it checks the upload landed and prints the result.
set -euo pipefail

repo=74mdi/koko
token=${GITHUB_TOKEN:-${GH_TOKEN:-}}
if [ -z "$token" ]; then echo "release-sums: set GITHUB_TOKEN or GH_TOKEN" >&2; exit 2; fi

mode=${1:?usage: release-sums.sh show <tag> | replace <tag> <file>}
tag=${2:?usage: release-sums.sh show <tag> | replace <tag> <file>}
file=${3:-}

api="https://api.github.com/repos/$repo"
auth=(-H "Authorization: Bearer $token")

release_id() {
  curl -fsS "${auth[@]}" "$api/releases/tags/$tag" | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])'
}

asset_id() {
  local rid=$1
  curl -fsS "${auth[@]}" "$api/releases/$rid/assets" |
    python3 -c 'import json,sys
for a in json.load(sys.stdin):
    if a["name"] == "SHA256SUMS": print(a["id"]); break'
}

case "$mode" in
  show)
    rid=$(release_id)
    id=$(asset_id "$rid")
    if [ -z "$id" ]; then echo "release-sums: $tag has no SHA256SUMS" >&2; exit 1; fi
    curl -fsSL "${auth[@]}" -H "Accept: application/octet-stream" "$api/releases/assets/$id"
    ;;
  replace)
    [ -n "$file" ] || { echo "release-sums: replace needs a file" >&2; exit 2; }
    test -f "$file" || { echo "release-sums: no such file $file" >&2; exit 2; }
    rid=$(release_id)
    id=$(asset_id "$rid")
    if [ -n "$id" ]; then
      curl -fsS -X DELETE "${auth[@]}" "$api/releases/assets/$id" > /dev/null
    fi
    curl -fsS -X POST "${auth[@]}" -H "Content-Type: text/plain" \
      --data-binary @"$file" "https://uploads.github.com/repos/$repo/releases/$rid/assets?name=SHA256SUMS" > /dev/null
    # Read it back rather than trusting the upload.
    new_id=$(asset_id "$rid")
    curl -fsSL "${auth[@]}" -H "Accept: application/octet-stream" "$api/releases/assets/$new_id" > "${file}.readback"
    if cmp -s "$file" "${file}.readback"; then
      echo "release-sums: $tag SHA256SUMS now matches $file byte for byte"
    else
      echo "release-sums: $tag SHA256SUMS does NOT match $file after upload" >&2
      rm -f "${file}.readback"
      exit 1
    fi
    rm -f "${file}.readback"
    ;;
  *)
    echo "release-sums: unknown mode $mode" >&2; exit 2 ;;
esac
