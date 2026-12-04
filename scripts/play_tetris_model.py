"""A Time Warp board model for sustained placement: where a piece lands, which rows clear, and
how good the result is. Pure functions over board cells (x 0..9 left to right, y 0..19 top to
bottom, as `play_board` reads them); no image or pipe access.
"""
from play_board import HEIGHT, WIDTH, normalized, rotated

# Weights of the widely used four-feature evaluation (aggregate height, complete lines, holes,
# bumpiness); a placement policy, not a game fact.
WEIGHTS = dict(height=-0.510066, lines=0.760666, holes=-0.35663, bumpiness=-0.184483)


def orientations(cells):
    """The piece's distinct orientations, in rotation order from the given one."""
    found, shape = [], normalized(cells)
    for _ in range(4):
        if shape not in found:
            found.append(shape)
        shape = rotated(shape)
    return found


def landing(shape, left, occupied):
    """The cells `shape` (normalized) comes to rest on when dropped straight down with its
    leftmost column at `left`; None when it does not fit at all in the visible board."""
    cells = lambda top: {(left + x, top + y) for x, y in shape}
    if any(not 0 <= x < WIDTH for x, _ in cells(0)):
        return None
    top = -max(y for _, y in shape) - 1
    while all(y < HEIGHT and (x, y) not in occupied for x, y in cells(top + 1)):
        top += 1
    placed = cells(top)
    return placed if all(y >= 0 for _, y in placed) else None


def clear(occupied):
    """The board after full rows clear, and how many cleared."""
    full = sorted(y for y in range(HEIGHT) if all((x, y) in occupied for x in range(WIDTH)))
    if not full:
        return set(occupied), 0
    kept = set()
    for x, y in occupied:
        if y not in full:
            kept.add((x, y + sum(1 for row in full if row > y)))
    return kept, len(full)


def features(occupied):
    tops = [min((y for x, y in occupied if x == column), default=HEIGHT) for column in range(WIDTH)]
    heights = [HEIGHT - top for top in tops]
    holes = sum(1 for x, y in [(x, y) for x in range(WIDTH) for y in range(tops[x], HEIGHT)]
                if (x, y) not in occupied)
    bumpiness = sum(abs(a - b) for a, b in zip(heights, heights[1:]))
    return dict(height=sum(heights), holes=holes, bumpiness=bumpiness, top=max(heights))


def best(piece, occupied):
    """The best placement of the floating `piece` on `occupied`: its target orientation
    (normalized), leftmost column, landed cells, the board after clears and lines cleared."""
    chosen = None
    for shape in orientations(piece):
        width = max(x for x, _ in shape) + 1
        for left in range(WIDTH - width + 1):
            placed = landing(shape, left, occupied)
            if placed is None:
                continue
            after, lines = clear(set(occupied) | placed)
            value = features(after)
            score = (WEIGHTS['height'] * value['height'] + WEIGHTS['lines'] * lines +
                     WEIGHTS['holes'] * value['holes'] +
                     WEIGHTS['bumpiness'] * value['bumpiness'])
            if chosen is None or score > chosen['score']:
                chosen = dict(shape=shape, left=left, placed=placed, after=after, lines=lines,
                              score=score)
    return chosen


def turns(current, target, direction):
    """Rotation presses that take `current` cells to the `target` orientation, when one press
    turns the piece by `rotated` (`direction` 1) or its inverse (-1); None if none does."""
    shape = normalized(current)
    for count in range(4):
        if shape == target:
            return count
        shape = rotated(shape) if direction == 1 else rotated(rotated(rotated(shape)))
    return None


def direction(before, after):
    """Which way one rotation press turned the piece: 1, -1, or None (no visible turn)."""
    a, b = normalized(before), normalized(after)
    if a == b:
        return None
    if b == rotated(a):
        return 1
    return -1 if b == rotated(rotated(rotated(a))) else None
