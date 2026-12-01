"""Whether the login screen shows its time and its form on a screenshot (docs/user-journey.md).

    visible.py <reference.png> <screenshot.png>...   each screenshot against the reference
    visible.py --self-test

The reference is taken after a key, when the greeter's entrance is surely over. A screenshot
taken before any input must show, in each band of the middle of the screen (the date and the
time at the top, Sherlock, the name and the password field below), at least half the bright pixels
of the reference: text and Sherlock are bright, the picture behind them is dark there. A greeter
whose entrance stopped before its elements faded in shows the picture alone, and fails.

Code 0 if every screenshot passes, 1 otherwise, 2 for a file it cannot read. Standard library
only: the build container only has python3. Reads the PNG files of QEMU's screendump: 8 bits per
channel, RGB or RGBA, not interlaced.
"""

import struct
import sys
import tempfile
import zlib
from pathlib import Path

# (top, bottom) of each band, as shares of the height; the bands span the middle 40 % across.
BANDS = {"time": (0.0, 0.3), "form": (0.3, 0.75)}
LEFT, RIGHT = 0.3, 0.7
BRIGHT = 200  # every channel at least this
SHARE = 0.5  # of the reference's bright pixels, per band
MINIMUM = 200  # bright pixels the reference must have in a band to be one


def read_png(path):
    """Width, height and rows of (r, g, b) tuples."""
    data = Path(path).read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: not a PNG file")
    at, chunks, header = 8, [], None
    while at < len(data):
        length, kind = struct.unpack(">I4s", data[at : at + 8])
        body = data[at + 8 : at + 8 + length]
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            chunks.append(body)
        at += 12 + length
    if header is None:
        raise ValueError(f"{path}: no header")
    width, height, depth, color, _, _, interlace = header
    channels = {2: 3, 6: 4}.get(color)
    if depth != 8 or channels is None or interlace:
        raise ValueError(f"{path}: only 8-bit RGB or RGBA, not interlaced")
    raw = zlib.decompress(b"".join(chunks))
    stride = width * channels
    rows, previous = [], bytearray(stride)
    for y in range(height):
        kind = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1 : (y + 1) * (stride + 1)])
        for x in range(stride):
            a = line[x - channels] if x >= channels else 0
            b = previous[x]
            c = previous[x - channels] if x >= channels else 0
            if kind == 1:
                line[x] = (line[x] + a) & 0xFF
            elif kind == 2:
                line[x] = (line[x] + b) & 0xFF
            elif kind == 3:
                line[x] = (line[x] + (a + b) // 2) & 0xFF
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                near = a if pa <= pb and pa <= pc else b if pb <= pc else c
                line[x] = (line[x] + near) & 0xFF
        rows.append([tuple(line[i : i + 3]) for i in range(0, stride, channels)])
        previous = line
    return width, height, rows


def bright(path):
    """Bright pixels in each band."""
    width, height, rows = read_png(path)
    counts = {}
    for name, (top, bottom) in BANDS.items():
        counts[name] = sum(
            1
            for row in rows[int(top * height) : int(bottom * height)]
            for pixel in row[int(LEFT * width) : int(RIGHT * width)]
            if min(pixel) >= BRIGHT
        )
    return counts


def check(reference, screenshots):
    expected = bright(reference)
    print(f"visible: {Path(reference).name} (reference): {expected}")
    passed = True
    for path in screenshots:
        counts = bright(path)
        missing = [
            name
            for name, count in counts.items()
            if expected[name] >= MINIMUM and count < SHARE * expected[name]
        ]
        verdict = f"missing: {', '.join(missing)}" if missing else "shown"
        print(f"visible: {Path(path).name}: {counts}, {verdict}")
        passed = passed and not missing
    if any(count < MINIMUM for count in expected.values()):
        print("visible: the reference itself shows too little")
        passed = False
    return passed


def write_png(path, width, height, pixel):
    """A test picture: pixel(x, y) gives (r, g, b)."""
    raw = b"".join(
        b"\x00" + bytes(c for x in range(width) for c in pixel(x, y)) for y in range(height)
    )

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    Path(path).write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
    )


def self_test():
    dark = (10, 20, 36)
    white = (238, 242, 247)

    def screen(time, form):
        def pixel(x, y):
            if 50 <= x < 110 and 10 <= y < 40 and time:
                return white
            if 60 <= x < 100 and 60 <= y < 100 and form:
                return white
            if x < 30:  # bright, outside the middle: never counted
                return white
            return dark

        return pixel

    with tempfile.TemporaryDirectory() as folder:
        files = {}
        for name, time, form in (("all", 1, 1), ("none", 0, 0), ("time", 1, 0), ("form", 0, 1)):
            files[name] = f"{folder}/{name}.png"
            write_png(files[name], 160, 160, screen(time, form))
        cases = [
            (files["all"], [files["all"]], True),
            (files["all"], [files["none"]], False),
            (files["all"], [files["time"]], False),
            (files["all"], [files["form"]], False),
            (files["none"], [files["all"]], False),
        ]
        for reference, screenshots, expected in cases:
            if check(reference, screenshots) != expected:
                print(f"visible: self-test FAILED for {Path(screenshots[0]).name}")
                return 1
    print("visible: self-test passed")
    return 0


def main(argv):
    if argv[1:] == ["--self-test"]:
        return self_test()
    if len(argv) < 3:
        sys.stderr.write("usage: visible.py <reference.png> <screenshot.png>... | --self-test\n")
        return 2
    try:
        return 0 if check(argv[1], argv[2:]) else 1
    except (OSError, ValueError, zlib.error) as error:
        print(f"visible: {error}")
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
