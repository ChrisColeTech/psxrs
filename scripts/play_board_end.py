"""End-of-mode summaries in Tetris Time Warp (C4): after a timed or line-limited mode ends the
board is replaced by centred light text lines on a dark background, a title then LINES,
SCORE, LEVEL (and TIME). A short title ("GAME OVER", ~180 px) is a failure; a long one
("TIME ATTACK COMPLETE", ~366 px; a Marathon's completion screen is expected to be long too)
is the mode completing. Measured on C4's 3-Min. Time Attack and S1's GAME OVER screens at
1/3 scale upscaled; to be rechecked on full-size captures of each.
"""
TOP, BOTTOM, STEP = 250, 900, 3
LEFT, RIGHT = 600, 1320
MAX_LINE, MIN_GAP = 33, 20  # a text line's height and the dark gap between lines, in pixels
SHORT_TITLE = 260  # widest "GAME OVER"-like title, in pixels


def bands(pixel):
    """The light text lines between TOP and BOTTOM: (top, bottom, left, right) each."""
    found, current = [], None
    for y in range(TOP, BOTTOM, STEP):
        xs = [x for x in range(LEFT, RIGHT, STEP) if min(pixel(x, y)) > 150]
        if len(xs) >= 2:
            if current and y - current[1] <= 2 * STEP:
                current = (current[0], y, min(current[2], xs[0]), max(current[3], xs[-1]))
            else:
                if current:
                    found.append(current)
                current = (y, y, xs[0], xs[-1])
    if current:
        found.append(current)
    return found


def summary(pixel):
    """('game-over' | 'complete', why) for a summary screen, else None."""
    lines = bands(pixel)
    if not 4 <= len(lines) <= 6:
        return None
    if any(bottom - top > MAX_LINE for top, bottom, _, _ in lines):
        return None
    if any(after[0] - before[1] < MIN_GAP for before, after in zip(lines, lines[1:])):
        return None
    width = lines[0][3] - lines[0][2]
    if width <= SHORT_TITLE:
        return 'game-over', 'summary with a short title (GAME OVER), %d lines' % len(lines)
    return 'complete', 'summary with a long title (mode complete), %d lines' % len(lines)
