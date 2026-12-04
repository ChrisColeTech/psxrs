"""Neptunia's minimap for C2 movement proof: the enemy dots' centroid relative to the player
arrow at the minimap's centre. The minimap is player-centred and north-up, so a move of the
player shifts every dot by the same amount; the camera following the player does not.
docs/09 §7.3 asks for proven displacement, not its direction (lead, C2).
"""
import math

STEP = 2  # sample every other pixel inside the circle
MIN_DOT_PIXELS = 4  # fewer enemy-dot samples than this is "no dots on the minimap"


def enemy(rgb):
    """An enemy dot's orange (C2 captures: about (240, 110, 50))."""
    r, g, b = rgb
    return r > 200 and 60 < g < 170 and b < 100


def centroid(image, centre, radius):
    """The enemy dots' mean offset from the centre, in frame pixels, and how many dot samples
    there were (fewer after an attack: an enemy defeated); None without dots."""
    width, height, channels, rows = image
    cx, cy, radius = int(centre[0]), int(centre[1]), int(radius)
    xs, ys = [], []
    for y in range(max(0, cy - radius), min(height, cy + radius), STEP):
        row = rows[y]
        for x in range(max(0, cx - radius), min(width, cx + radius), STEP):
            at = x * channels
            if (x - cx) ** 2 + (y - cy) ** 2 <= radius ** 2 and \
                    enemy((row[at], row[at + 1], row[at + 2])):
                xs.append(x - cx)
                ys.append(y - cy)
    if len(xs) < MIN_DOT_PIXELS:
        return None
    return sum(xs) / len(xs), sum(ys) / len(ys), len(xs)


def shift(first, second):
    """How far the dots moved relative to the arrow; None when either frame has no dots."""
    if first is None or second is None:
        return None
    return math.hypot(second[0] - first[0], second[1] - first[1])
