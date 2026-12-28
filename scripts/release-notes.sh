#!/usr/bin/env bash
# The notes on a release page come from the changelog, never from a second copy written by hand.
#
# A release body used to carry only the artifact status line and a compare link, so the page a person actually
# looks at said what the build was and not what changed - and the compare link assumes the reader wants to read a
# diff. The entries for a release are the lines added to CHANGELOG.md since the previous tag, which is the only
# definition that stays true however the changelog is organised: this file has never carried per-version headings,
# so "the Unreleased section" would have published the whole history again on every release.
#
# Usage: scripts/release-notes.sh [version] [changelog]
#   version    the tag, e.g. v4.3.22; defaults to $GITHUB_REF_NAME
#   changelog  path to CHANGELOG.md; defaults to ./CHANGELOG.md
#
# Needs the repository's history: check out with full depth, or the previous tag is not there to compare against.
set -eu

version="${1:-${GITHUB_REF_NAME:-}}"
changelog="${2:-CHANGELOG.md}"

if [ ! -f "$changelog" ]; then
  echo "release-notes: no $changelog" >&2
  exit 1
fi

prev=""
if [ -n "$version" ] && git rev-parse -q --verify "refs/tags/$version" >/dev/null 2>&1; then
  # The newest tag that is an ancestor of this one and is not this one.
  prev="$(git describe --tags --abbrev=0 --match 'v*' "$version^" 2>/dev/null || true)"
fi

if [ -n "$prev" ]; then
  entries="$(git diff "$prev..$version" -- "$changelog" | python3 -c '
import sys
out, keep = [], False
for line in sys.stdin:
    if line.startswith("+++") or line.startswith("---"):
        continue
    if line.startswith("+"):
        text = line[1:].rstrip("\n")
        if text.startswith("- "):
            out.append(text)
            keep = True
        elif keep and text.startswith("  "):
            out[-1] = out[-1] + "\n" + text
        else:
            keep = False
print("\n".join(out))
')"
  source="$prev..$version"
else
  # No earlier tag: fall back to the Unreleased section, which is everything the file has at this point.
  entries="$(VERSION="$version" python3 - "$changelog" <<'PY'
import os, re, sys
lines = open(sys.argv[1], encoding="utf-8").read().split("\n")
body, on = [], False
for line in lines:
    if re.match(r"^##\s+", line):
        on = line.strip().lower() == "## unreleased"
        continue
    if on:
        body.append(line)
out, keep = [], False
for text in body:
    if text.startswith("- "):
        out.append(text.rstrip())
        keep = True
    elif keep and text.startswith("  "):
        out[-1] = out[-1] + "\n" + text.rstrip()
    else:
        keep = False
print("\n".join(out))
PY
)"
  source="the Unreleased section"
fi

if [ -z "${entries//[$'\n']/}" ]; then
  echo "No changelog entries for this tag."
  exit 0
fi

if [ -n "$version" ]; then
  echo "## What changed in $version"
else
  echo "## What changed"
fi
echo
printf '%s\n' "$entries"
echo
echo "_Entries taken from CHANGELOG.md, $source._"
