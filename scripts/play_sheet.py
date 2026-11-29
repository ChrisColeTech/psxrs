"""Pure-Python labelled PNG contact sheets, adapted from nxrs."""
import operator
import struct
import zlib
from pathlib import Path

import play_png

BG, FG, BAD = (24, 24, 24), (255, 255, 255), (255, 80, 40)
BAR, FONT_SCALE = 26, 2
FONT = {
    'A': '0e11111f111111', 'B': '1e11111e11111e', 'C': '0e11101010110e',
    'D': '1e11111111111e', 'E': '1f10101e10101f', 'F': '1f10101e101010',
    'G': '0e11101711110f', 'H': '1111111f111111', 'I': '0e04040404040e',
    'J': '0702020202120c', 'K': '11121418141211', 'L': '1010101010101f',
    'M': '111b1515111111', 'N': '11111915131111', 'O': '0e11111111110e',
    'P': '1e11111e101010', 'Q': '0e11111115120d', 'R': '1e11111e141211',
    'S': '0f10100e01011e', 'T': '1f040404040404', 'U': '1111111111110e',
    'V': '11111111110a04', 'W': '1111111515150a', 'X': '11110a040a1111',
    'Y': '1111110a040404', 'Z': '1f01020408101f', '0': '0e11131519110e',
    '1': '040c040404040e', '2': '0e11010204081f', '3': '1f02040201110e',
    '4': '02060a121f0202', '5': '1f101e0101110e', '6': '0608101e11110e',
    '7': '1f010204080808', '8': '0e11110e11110e', '9': '0e11110f01020c',
    '-': '0000001f000000', '_': '0000000000001f', '.': '00000000000c0c',
    '@': '0e11010d15150e', '?': '0e110102040004', ':': '000c0c000c0c00',
    ' ': '00000000000000',
}


def glyph(character):
    rows = FONT.get(character.upper(), FONT['?'])
    return [int(rows[index:index + 2], 16) for index in range(0, 14, 2)]


def text(canvas, width, left, top, value, colour):
    for index, character in enumerate(value):
        for row, bits in enumerate(glyph(character)):
            for column in range(5):
                if bits >> (4 - column) & 1:
                    for offset_y in range(FONT_SCALE):
                        y = top + row * FONT_SCALE + offset_y
                        x = left + (index * 6 + column) * FONT_SCALE
                        offset = (y * width + x) * 3
                        canvas[offset:offset + 3 * FONT_SCALE] = bytes(colour) * FONT_SCALE


def png_rgb(path, rgb, width, height):
    stride = width * 3
    raw = b''.join(b'\0' + bytes(rgb[y * stride:(y + 1) * stride]) for y in range(height))
    chunk = lambda kind, data: (struct.pack('>I', len(data)) + kind + data
                                + struct.pack('>I', zlib.crc32(kind + data)))
    Path(path).write_bytes(b'\x89PNG\r\n\x1a\n'
                           + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0))
                           + chunk(b'IDAT', zlib.compress(raw, 6)) + chunk(b'IEND', b''))


def sheet(output, items, columns, cell_width):
    cell_height = cell_width * 9 // 16
    rows = -(-len(items) // columns)
    width, height = columns * cell_width, rows * (cell_height + BAR)
    canvas = bytearray(bytes(BG) * (width * height))
    for index, (path, label) in enumerate(items):
        left = (index % columns) * cell_width
        top = (index // columns) * (cell_height + BAR)
        text(canvas, width, left + 4, top + 5, label[:cell_width // 12 - 1], FG)
        try:
            image = play_png.decode(path)
        except (OSError, zlib.error, struct.error, IndexError):
            image = None
        if not image:
            text(canvas, width, left + 4, top + BAR + 4, 'unreadable', BAD)
            continue
        source_width, source_height, channels, source = image
        scale = min(cell_width / source_width, cell_height / source_height)
        out_width, out_height = max(1, int(source_width * scale)), max(1, int(source_height * scale))
        x = left + (cell_width - out_width) // 2
        y = top + BAR + (cell_height - out_height) // 2
        pick = operator.itemgetter(*[int(px / scale) * channels + channel
                                    for px in range(out_width) for channel in range(3)])
        for row in range(out_height):
            offset = ((y + row) * width + x) * 3
            canvas[offset:offset + out_width * 3] = bytes(pick(source[min(source_height - 1,
                                                                          int(row / scale))]))
    png_rgb(output, canvas, width, height)
