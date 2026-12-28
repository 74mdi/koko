#!/usr/bin/env bash
# What a release must carry, and what it may ship without.
#
# The release job calls this on the files it gathered; it also runs by hand, which is how the check itself gets
# proved:
#   scripts/release-assets.sh dir out                 # a directory of gathered files
#   scripts/release-assets.sh release v4.3.15         # a published release's asset names
#   ... --pending FILE                                # write the "pending" lines for the release notes here
#
# Exit 0: everything a release needs is there. Exit 1: something it cannot ship without is missing, and the
# message names it. Files that may be missing do not fail it; they come back as pending lines instead.
set -euo pipefail

mode=${1:?usage: release-assets.sh dir <path> | release <tag> [--pending FILE]}
target=${2:?usage: release-assets.sh dir <path> | release <tag> [--pending FILE]}
shift 2
pending_file=""
while [ $# -gt 0 ]; do
  case "$1" in
    --pending) pending_file=${2:?--pending needs a file}; shift 2 ;;
    *) echo "release-assets: unknown argument $1" >&2; exit 2 ;;
  esac
done

case "$mode" in
  dir)
    names=$(cd "$target" && ls -1)
    ;;
  release)
    token=${GITHUB_TOKEN:-${GH_TOKEN:-}}
    if [ -z "$token" ]; then echo "release-assets: set GITHUB_TOKEN or GH_TOKEN" >&2; exit 2; fi
    if ! json=$(curl -fsS -H "Authorization: Bearer $token" "https://api.github.com/repos/74mdi/koko/releases/tags/$target"); then
      echo "release-assets: no release named $target" >&2
      exit 1
    fi
    names=$(python3 -c 'import json,sys; [print(a["name"]) for a in json.loads(sys.argv[1])["assets"]]' "$json")
    ;;
  *)
    echo "release-assets: unknown mode $mode" >&2; exit 2 ;;
esac

# A release without these is wrong, not incomplete.
# Two lists, and the difference is what the words mean.
#   required: a release is broken without it. The job refuses and names it.
#   pending:  it may be missing. The notes say so, with no date, and the release still ships.
# The iOS build needs a macOS runner and so does the macOS binary, and that runner is a lottery; an artifact for
# a client that cannot be tested on the owner's phone must not be able to block every release behind the queue.
required=(koko-server-linux-x86_64 koko-client-linux-x86_64 koko-client-windows.exe)
missing=()
for name in "${required[@]}"; do
  grep -qxF "$name" <<<"$names" || missing+=("$name")
done
grep -qE '\.apk$' <<<"$names" || missing+=("an .apk")
if [ ${#missing[@]} -gt 0 ]; then
  echo "release-assets: refusing, a release cannot ship without: ${missing[*]}" >&2
  exit 1
fi

# These may be missing: a runner that never started, or a package that did not build. Say so in the notes.
pending=()
grep -qxF koko-client-macos <<<"$names" || pending+=("- \`koko-client-macos\` is pending: the build did not produce it for this tag. Re-run the build with this tag in \`attach_macos_to\` and it is attached to the release.")
grep -qxF koko-client-windows7.exe <<<"$names" || pending+=("- \`koko-client-windows7.exe\` is pending: the Windows 7 build did not run or did not finish for this tag.")
grep -qxF koko-unsigned.ipa <<<"$names" || pending+=("- \`koko-unsigned.ipa\` is pending: the iOS build did not run or did not finish for this tag. Re-run the build for this tag when a macOS runner is free and it is attached to the release.")
grep -qE '\.(deb|rpm|flatpak|AppImage)$' <<<"$names" || pending+=("- no Linux package (.deb, .rpm, AppImage or Flatpak) was produced for this tag.")

if [ ${#pending[@]} -gt 0 ]; then
  if [ -n "$pending_file" ]; then printf '%s\n' "${pending[@]}" > "$pending_file"; else printf '%s\n' "${pending[@]}"; fi
elif [ -n "$pending_file" ]; then
  : > "$pending_file"
fi
if [ ${#pending[@]} -eq 0 ]; then
  echo "release-assets: every artifact is there for $target"
else
  echo "release-assets: shipping with ${#pending[@]} pending"
fi
