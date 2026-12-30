"""Fifty 320x240 PNGs for the files frame and RSS harness. Pure standard library, so it runs anywhere."""
import zlib, struct, os

def png(w, h, seed):
    raw = bytearray()
    for y in range(h):
        raw.append(0)
        for x in range(w):
            v = (x * 3 + y * 5 + seed * 37) % 256
            raw += bytes((v, (v * 7 + seed) % 256, 255 - v))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")

os.makedirs("/tmp/img", exist_ok=True)
for i in range(50):
    open(f"/tmp/img/shot{i:02d}.png", "wb").write(png(320, 240, i + 1))
print("wrote 50 images to /tmp/img")
