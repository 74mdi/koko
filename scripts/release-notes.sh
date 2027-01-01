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

# The `- ` lines a range added to the changelog, with a wrapped entry kept as one entry.
entries_between() {
  git diff "$1..$2" -- "$changelog" | python3 -c '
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
'
}

# 0: this tag's release carries at least one asset. 1: it carries none. 2: cannot tell, because there is no gh here.
release_has_assets() {
  command -v gh >/dev/null 2>&1 || return 2
  n="$(gh release view "$1" --json assets --jq '.assets|length' 2>/dev/null)" || return 2
  [ "${n:-0}" -gt 0 ] && return 0
  return 1
}

if [ -n "$prev" ]; then
  entries="$(entries_between "$prev" "$version")"
  # A tag that published no build has no page anyone reads, so the entries its commit consumed are still owed to the
  # next release. v4.3.65 published the picture batch and its page said "No changelog entries for this tag", because
  # those five entries had gone in with v4.3.64, whose release carries no assets at all. Walk back over tags that
  # published nothing and stop at the first one that did - or at the first one whose release cannot be read, in which
  # case saying nothing is better than guessing.
  walked=0
  while [ -z "${entries//[$'\n']/}" ] && [ "$walked" -lt 10 ]; do
    status=0
    release_has_assets "$prev" || status=$?
    case $status in
      0) break ;;
      2) break ;;
    esac
    older="$(git describe --tags --abbrev=0 --match 'v*' "$prev^" 2>/dev/null || true)"
    [ -n "$older" ] || break
    prev="$older"
    entries="$(entries_between "$prev" "$version")"
    walked=$((walked + 1))
  done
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
