#!/usr/bin/env bash
# The release notes say which artifacts are missing. When one of them arrives later, they must stop saying it.
#
# The release job writes a "Not every artifact built for this tag:" section with one bullet per missing file.
# The macOS sweep then attaches koko-client-macos to a release that shipped without it - and until this script
# existed, the notes went on saying the file was pending while the file sat next to them. A page that says a
# thing is missing when it is not is the same fault as a dot that claims a presence nobody has.
#
#   scripts/release-pending.sh show v4.3.16 koko-client-macos   # print the notes as they would read
#   scripts/release-pending.sh clear v4.3.16 koko-client-macos  # write them back
#
# Only the bullets that name the given files are removed, and the section header goes with the last one. Every
# other byte of the notes stays where it is: the changelog line, the compare link, the wording of anything still
# pending.
set -euo pipefail

repo=74mdi/koko
token=${GITHUB_TOKEN:-${GH_TOKEN:-}}
if [ -z "$token" ]; then echo "release-pending: set GITHUB_TOKEN or GH_TOKEN" >&2; exit 2; fi

mode=${1:?usage: release-pending.sh show <tag> <file>... | clear <tag> <file>...}
tag=${2:?usage: release-pending.sh show <tag> <file>... | clear <tag> <file>...}
shift 2
[ $# -gt 0 ] || { echo "release-pending: name at least one file" >&2; exit 2; }

api="https://api.github.com/repos/$repo"
auth=(-H "Authorization: Bearer $token")

release_json=$(curl -fsS "${auth[@]}" "$api/releases/tags/$tag")
body=$(printf '%s' "$release_json" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("body") or "", end="")')
rid=$(printf '%s' "$release_json" | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')

# A heredoc inside $( ) is a bash 3.2 parse error, and the macOS runners are bash 3.2: the macOS sweep died here
# with "unexpected EOF while looking for matching" after it had already attached the binary and the sums.
pyfile=$(mktemp)
trap 'rm -f "$pyfile"' EXIT
cat > "$pyfile" <<'PY'
import os, re
body = os.environ["BODY"]
names = os.environ["FILES"].split()
lines = body.split("\n")
kept = []
for line in lines:
    # A pending bullet names its file inside backticks at the start of the line.
    m = re.match(r"^- `([^`]+)` is pending", line)
    if m and m.group(1) in names:
        continue
    kept.append(line)
# With no bullets left the header is a promise about nothing: drop it and the blank line under it.
if "Not every artifact built for this tag:" in kept:
    at = kept.index("Not every artifact built for this tag:")
    rest = [l for l in kept[at + 1:] if l.strip() != ""]
    still_bullets = [l for l in rest if l.startswith("- ")]
    if not still_bullets:
        del kept[at]
        while at < len(kept) and kept[at].strip() == "":
            del kept[at]
print("\n".join(kept).rstrip("\n"), end="\n")
PY
new=$(BODY="$body" FILES="$*" python3 "$pyfile")

if [ "$new" = "$body" ]; then
  echo "release-pending: $tag does not name any of: $* - nothing to do"
  exit 0
fi

echo "--- notes for $tag as they are now"
printf '%s\n' "$body"
echo "--- notes as they would read"
printf '%s\n' "$new"

if [ "$mode" = show ]; then
  exit 0
fi
[ "$mode" = clear ] || { echo "release-pending: mode must be show or clear" >&2; exit 2; }

BODY="$new" python3 -c 'import json,os,sys; json.dump({"body": os.environ["BODY"]}, open(sys.argv[1], "w"))' /tmp/release-pending.json
curl -fsS -X PATCH "${auth[@]}" -H 'Accept: application/vnd.github+json' \
  "$api/releases/$rid" --data @/tmp/release-pending.json >/dev/null
rm -f /tmp/release-pending.json
echo "release-pending: wrote the notes back for $tag"
