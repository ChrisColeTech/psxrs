"""The locked-on enemy's HP bar in Neptunia (C2 attack proof). Lock-on (L2) shows a fixed-size
red bar under the target's name with a cream chevron under the bar's centre; the bar empties
from the right. Found by its chevron: a red run whose left end plus half the bar width sits
over chevron pixels. The red length over the full width is the target's HP fraction.
Calibrated on the kept C2 hits captures (HARNESS-LANE.md); all limits are in `spec`.
"""
STEP = 2


def red(rgb):
    r, g, b = rgb
    return r > 170 and g < 90 and b < 90


def cream(rgb):
    r, g, b = rgb
    return r > 220 and g > 200 and 100 < b < 215


def pixel(rows, channels, x, y):
    at = x * channels
    row = rows[y]
    return row[at], row[at + 1], row[at + 2]


def runs(image, top, bottom, shortest):
    """Red runs of at least `shortest` pixels: (left, length, y)."""
    width, height, channels, rows = image
    found = []
    for y in range(max(0, top), min(height, bottom), STEP):
        x = 0
        while x < width:
            if red(pixel(rows, channels, x, y)):
                start = x
                while x < width and red(pixel(rows, channels, x, y)):
                    x += 1
                if x - start >= shortest:
                    found.append((start, x - start, y))
            x += 1
    return found


def chevron(image, cx, y, spec):
    """Cream pixels in the box where the chevron sits under a bar centred at `cx`."""
    width, height, channels, rows = image
    near, far, half = spec['chevron_below']
    count = 0
    for yy in range(y + near, min(height, y + far), STEP):
        for xx in range(max(0, cx - half), min(width, cx + half), STEP):
            count += cream(pixel(rows, channels, xx, yy))
    return count


def fraction(image, spec):
    """The locked target's HP as a fraction of the full bar, or None when no bar is found."""
    full = float(spec['full_width'])
    best = None
    for left, length, y in runs(image, *spec['rows'], int(spec['shortest'])):
        if length > full * 1.1:
            continue  # longer than a bar: scenery
        found = chevron(image, int(left + full / 2), y, spec)
        if found >= int(spec['chevron_pixels']) and (best is None or found > best[0]):
            best = (found, min(1.0, length / full))
    return None if best is None else round(best[1], 3)
