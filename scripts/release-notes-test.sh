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

# A tag whose previous tag published nothing: the entries that tag consumed are still owed to this one. This is the
# v4.3.64/v4.3.65 shape - five entries went in with a tag whose release carried no assets, so the next tag's page
# said "No changelog entries for this tag" while the batch it shipped was described one commit earlier.
mkdir -p "$tmp/bin"
cat > "$tmp/bin/gh" <<'SH'
#!/bin/sh
# Answers the one thing release-notes.sh asks a release: how many assets it carries.
tag="$3"
if [ "$tag" = "${STUB_EMPTY_TAG:-}" ]; then echo 0; else echo 3; fi
SH
chmod +x "$tmp/bin/gh"
python3 - <<'PY'
p = "CHANGELOG.md"
s = open(p).read()
s = s.replace("## Unreleased\n\n", """## Unreleased

- the batch that a tag consumed without publishing it.

""", 1)
open(p, "w").write(s)
PY
git add CHANGELOG.md && git commit -qm third && git tag v1.2.0
git commit -q --allow-empty -m "a fix tagged straight after" && git tag v1.2.1

out=$(PATH="$tmp/bin:$PATH" STUB_EMPTY_TAG=v1.2.0 "$here/release-notes.sh" v1.2.1)
case "$out" in
  *"the batch that a tag consumed without publishing it"*) ;;
  *) echo "FAIL: the entries a tag published without are not carried forward"; echo "$out"; exit 1 ;;
esac
case "$out" in
  *"v1.1.1..v1.2.1"*) ;;
  *) echo "FAIL: the walked-back range is not stated"; echo "$out"; exit 1 ;;
esac
case "$out" in
  *"a channel delete takes every row"*) echo "FAIL: the walk went past the tag that did publish"; echo "$out"; exit 1 ;;
  *) ;;
esac

# The same tag, when its previous tag did publish: nothing to say, and it must say exactly that rather than repeat
# an older release's notes. One stub, two answers, two behaviours - the walk is what is under test.
out=$(PATH="$tmp/bin:$PATH" STUB_EMPTY_TAG= "$here/release-notes.sh" v1.2.1)
[ "$out" = "No changelog entries for this tag." ] || { echo "FAIL: a tag after a published release must say so, got: $out"; exit 1; }

# The oldest tag has nothing before it, so it falls back to the Unreleased section.
out=$("$here/release-notes.sh" v1.0.0)
case "$out" in
  *"the first release's only entry"*) ;;
  *) echo "FAIL: the first tag did not fall back to Unreleased"; echo "$out"; exit 1 ;;
esac

echo "release-notes: 6 cases pass"
