"""PNG decoding and signatures used by route checks and contact sheets."""
import struct
import zlib
from pathlib import Path

THUMB_W, THUMB_H = 24, 14
HIST_BINS = 4
SAMPLE = 96


def decode(path):
    data = Path(path).read_bytes()
    if data[:8] != b'\x89PNG\r\n\x1a\n':
        return None
    position, compressed, width = 8, [], None
    while position + 8 <= len(data):
        size, kind = struct.unpack('>I4s', data[position:position + 8])
        body = data[position + 8:position + 8 + size]
        if kind == b'IHDR':
            width, height, depth, colour, _, _, interlace = struct.unpack('>IIBBBBB', body)
            if depth != 8 or colour not in (2, 6) or interlace:
                return None
            channels = 4 if colour == 6 else 3
        elif kind == b'IDAT':
            compressed.append(body)
        elif kind == b'IEND':
            break
        position += 12 + size
    if width is None:
        return None
    raw = zlib.decompress(b''.join(compressed))
    stride = width * channels
    rows, previous = [], bytes(stride)
    for y in range(height):
        start = y * (stride + 1)
        kind = raw[start]
        row = raw[start + 1:start + stride + 1]
        if kind:
            row = unfilter(kind, bytearray(row), previous, channels)
        rows.append(row)
        previous = row
    return width, height, channels, rows


def unfilter(kind, current, previous, pixel_bytes):
    for index in range(len(current)):
        left = current[index - pixel_bytes] if index >= pixel_bytes else 0
        above = previous[index]
        if kind == 1:
            current[index] = (current[index] + left) & 255
        elif kind == 2:
            current[index] = (current[index] + above) & 255
        elif kind == 3:
            current[index] = (current[index] + ((left + above) >> 1)) & 255
        elif kind == 4:
            corner = previous[index - pixel_bytes] if index >= pixel_bytes else 0
            estimate = left + above - corner
            distances = (abs(estimate - left), abs(estimate - above), abs(estimate - corner))
            chosen = left if distances[0] <= distances[1] and distances[0] <= distances[2] \
                else above if distances[1] <= distances[2] else corner
            current[index] = (current[index] + chosen) & 255
    return bytes(current)


def signature(path):
    try:
        image = decode(path)
    except (OSError, zlib.error, struct.error, IndexError):
        return None
    if not image:
        return None
    width, height, channels, rows = image
    sample_h = max(1, SAMPLE * 9 // 16)
    histogram = [0] * HIST_BINS ** 3
    quantum = 256 // HIST_BINS
    for y in range(sample_h):
        row = rows[(2 * y + 1) * height // (2 * sample_h)]
        for x in range(SAMPLE):
            offset = ((2 * x + 1) * width // (2 * SAMPLE)) * channels
            bucket = (row[offset] // quantum * HIST_BINS + row[offset + 1] // quantum) * HIST_BINS
            histogram[bucket + row[offset + 2] // quantum] += 1
    total = SAMPLE * sample_h
    thumbnail = []
    for y in range(THUMB_H):
        for x in range(THUMB_W):
            value = 0
            for dy in (1, 3):
                row = rows[(4 * y + dy) * height // (4 * THUMB_H)]
                for dx in (1, 3):
                    offset = ((4 * x + dx) * width // (4 * THUMB_W)) * channels
                    value += row[offset] * 3 + row[offset + 1] * 6 + row[offset + 2]
            thumbnail.append(round(value / 40))
    return dict(hist=[round(count / total, 4) for count in histogram], thumb=thumbnail)


def distance(first, second):
    histogram = sum(abs(a - b) for a, b in zip(first['hist'], second['hist'])) / 2
    thumbnail = sum(abs(a - b) for a, b in zip(first['thumb'], second['thumb'])) / len(first['thumb'])
    return round(histogram, 3), round(thumbnail, 1)
