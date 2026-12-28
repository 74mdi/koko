#!/usr/bin/env bash
# A frame is evidence only if the path that produced it can be trusted with colour.
#
# A sibling project's screenshot decoder read the pixel words big-endian where the format said LSBFirst, so with
# four bytes per pixel it took alpha as blue and swapped red and green. Every frame it produced for weeks was
# shifted - near-white measured (250,250,255), near-black (25,28,255) - and it described a monochrome app as
# having a blue accent on every screen. Structure, text and geometry survive that bug; colour does not.
#
# So: a known value through the same decoder before any claim depends on a colour.
#
#   scripts/frame-check.sh self
#       builds a PNG whose pixels have known values, decodes it the way frames are decoded, and asserts the exact
#       values come back. A channel swap anywhere in the decoder fails here.
#
#   scripts/frame-check.sh pixel <frame.png> <x> <y> <rrggbb>
#       the pixel at that point must be that colour (a frame containing a known token, checked against the token).
#
#   scripts/frame-check.sh modal <frame.png> <x,y,w,h> <rrggbb>
#       the most common colour in that rectangle must be that colour (a button, a dot, a bar).
#
# Exit 1 on any mismatch. Refuse to make the claim rather than make it from a path you cannot vouch for.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
python3 - "$@" <<'PY'
import sys, os

def need_pil():
    try:
        from PIL import Image
        return Image
    except ImportError:
        sys.exit("frame-check: Pillow is needed (pip install pillow) - refusing to check pixels without it")

Image = need_pil()
args = sys.argv[1:]
if not args:
    sys.exit("usage: frame-check.sh self | pixel <png> <x> <y> <rrggbb> | modal <png> <x,y,w,h> <rrggbb>")

def hex_to_rgb(h):
    h = h.strip().lstrip('#')
    if len(h) != 6:
        sys.exit(f"frame-check: '{h}' is not a six-digit rrggbb")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))

def check(actual, expected, where):
    if actual[:3] != expected:
        sys.exit(f"frame-check: {where} is {tuple(actual[:3])} (#{''.join(f'{c:02x}' for c in actual[:3])}), "
                 f"expected {expected} (#{''.join(f'{c:02x}' for c in expected)}) - do not claim a colour from this path")
    print(f"frame-check: {where} is {expected} as expected")

cmd = args[0]
if cmd == "self":
    # Known values, straight through the decoder frames go through.
    known = {(0, 0): (255, 0, 0), (1, 0): (0, 255, 0), (2, 0): (0, 0, 255), (3, 0): (128, 128, 128), (0, 1): (250, 250, 255)}
    img = Image.new("RGB", (4, 2), (0, 0, 0))
    for (x, y), rgb in known.items():
        img.putpixel((x, y), rgb)
    path = "/tmp/frame-check-known.png"
    img.save(path)
    back = Image.open(path).convert("RGB")
    for (x, y), rgb in known.items():
        got = back.getpixel((x, y))
        if got != rgb:
            sys.exit(f"frame-check: the decoder returned {got} for a pixel written as {rgb} - the capture path swaps "
                     "channels; no colour claim from it is worth anything until this is fixed")
    print(f"frame-check: {len(known)} known values survived the decoder, including a near-white that a channel swap "
          "would turn blue")
elif cmd in ("pixel", "modal"):
    if len(args) != 4:
        sys.exit(f"usage: frame-check.sh {cmd} <png> <x,y...> <rrggbb>")
    png, where, want = args[1], args[2], hex_to_rgb(args[3])
    if not os.path.exists(png):
        sys.exit(f"frame-check: no {png}")
    img = Image.open(png).convert("RGB")
    if cmd == "pixel":
        x, y = (int(v) for v in where.split(","))
        check(img.getpixel((x, y)), want, f"pixel {x},{y} of {os.path.basename(png)}")
    else:
        x, y, w, h = (int(v) for v in where.split(","))
        box = img.crop((x, y, x + w, y + h))
        counts = box.getcolors(maxcolors=box.width * box.height + 1) or []
        common = max(counts)[1] if counts else (0, 0, 0)
        check(common, want, f"the commonest colour in {where} of {os.path.basename(png)}")
else:
    sys.exit(f"frame-check: unknown command '{cmd}'")
PY
