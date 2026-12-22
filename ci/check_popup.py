"""Fails if the area under the clock, where the calendar popup opens, holds pure black pixels."""

import struct
import sys
import zlib


def rows(path):
    data = open(path, "rb").read()
    width, height, depth, kind = struct.unpack(">IIBB", data[16:26])
    if depth != 8 or kind not in (2, 6):
        sys.exit(f"unsupported PNG: depth {depth}, type {kind}")
    size = 3 if kind == 2 else 4
    idat, pos = b"", 8
    while pos < len(data):
        length = struct.unpack(">I", data[pos : pos + 4])[0]
        if data[pos + 4 : pos + 8] == b"IDAT":
            idat += data[pos + 8 : pos + 8 + length]
        pos += length + 12
    raw, stride, prior = zlib.decompress(idat), width * size, bytes(width * size)
    for y in range(height):
        start = y * (stride + 1)
        filt, line = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride):
            a = line[i - size] if i >= size else 0
            b = prior[i]
            c = prior[i - size] if i >= size else 0
            p = a + b - c
            paeth = min((abs(p - a), 0, a), (abs(p - b), 1, b), (abs(p - c), 2, c))[2]
            line[i] = (line[i] + (0, a, b, (a + b) // 2, paeth)[filt]) & 255
        prior = bytes(line)
        yield width, [tuple(prior[x : x + 3]) for x in range(0, stride, size)]


theme = open("parts/theme/theme.js").read()
colour = theme.split('var background = "#')[1][:6]
BACKGROUND = tuple(bytes.fromhex(colour))
left = right = black = 0
for y, (width, row) in enumerate(rows(sys.argv[1])):
    if y == 45:  # just below the bar: find the popup's edges by its background
        hits = [x for x, pixel in enumerate(row) if pixel == BACKGROUND]
        if not hits:
            sys.exit("no popup found under the clock")
        left, right = hits[0], hits[-1] + 1
    if 45 <= y < 180:
        black += row[left:right].count((0, 0, 0))
if black:
    sys.exit(f"{black} pure black pixels in the popup")
