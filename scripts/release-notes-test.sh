#!/usr/bin/env bash
# The cases that matter, run against real git history in a scratch repo: a tag with a previous tag, a tag with
# none, a release that changed nothing in the changelog, and a wrapped entry. A release page that silently loses
# its notes is the fault this guards.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

cd "$tmp"
git init -q .
git config user.email t@example.com
git config user.name t

cat > CHANGELOG.md <<'MD'
# Changelog

## Unreleased

- the first release's only entry.
MD
git add CHANGELOG.md && git commit -qm first && git tag v1.0.0

python3 - <<'PY'
p = "CHANGELOG.md"
s = open(p).read()
s = s.replace("## Unreleased\n\n", """## Unreleased

- a channel delete takes every row that names it.
- a second entry, with a continuation
  that wraps onto another line.

""", 1)
open(p, "w").write(s)
PY
git add CHANGELOG.md && git commit -qm second && git tag v1.1.0

out=$("$here/release-notes.sh" v1.1.0)
case "$out" in
  *"a channel delete takes every row"*) ;;
  *) echo "FAIL: the new entries were not picked up"; echo "$out"; exit 1 ;;
esac
case "$out" in
  *"continuation"*) ;;
  *) echo "FAIL: a wrapped entry was cut"; echo "$out"; exit 1 ;;
esac
case "$out" in
  *"the first release's only entry"*) echo "FAIL: an older release's entry was repeated"; echo "$out"; exit 1 ;;
  *) ;;
esac
case "$out" in
  *"v1.0.0..v1.1.0"*) ;;
  *) echo "FAIL: the source of the entries is not stated"; echo "$out"; exit 1 ;;
esac

# A release that touched nothing in the changelog says so rather than publishing an empty section.
git commit -q --allow-empty -m nothing && git tag v1.1.1
out=$("$here/release-notes.sh" v1.1.1)
[ "$out" = "No changelog entries for this tag." ] || { echo "FAIL: an unchanged release must say so, got: $out"; exit 1; }

# The oldest tag has nothing before it, so it falls back to the Unreleased section.
out=$("$here/release-notes.sh" v1.0.0)
case "$out" in
  *"the first release's only entry"*) ;;
  *) echo "FAIL: the first tag did not fall back to Unreleased"; echo "$out"; exit 1 ;;
esac

echo "release-notes: 4 cases pass"
