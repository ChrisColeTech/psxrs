"""Small Time Warp board observer/model. No guest memory and no sustained-placement bot."""
import play_board_end
import play_png
import struct
import zlib

WIDTH, HEIGHT = 10, 20
LEFT, TOP, CELL = 760, 156, 40  # Presented 1920x1080 frame, not a window/screen coordinate.


def normalized(cells):
    x, y = min(p[0] for p in cells), min(p[1] for p in cells)
    return frozenset((a-x, b-y) for a, b in cells)


def rotated(cells):
    return normalized({(-y, x) for x, y in cells})


SHAPES = set()
for shape in ({(0, 0), (1, 0), (2, 0), (3, 0)}, {(0, 0), (1, 0), (0, 1), (1, 1)},
              {(0, 0), (1, 0), (2, 0), (1, 1)}, {(0, 0), (0, 1), (1, 1), (2, 1)},
              {(2, 0), (0, 1), (1, 1), (2, 1)}, {(1, 0), (2, 0), (0, 1), (1, 1)},
              {(0, 0), (1, 0), (1, 1), (2, 1)}):
    for _ in range(4):
        shape = rotated(shape)
        SHAPES.add(shape)


def classify(grid, queue_present=True, border=True, ended=None):
    unknown = dict(state='unknown', reason='board/piece not established')
    if ended and not border:
        return dict(state=ended[0], reason=ended[1])
    if not border or len(grid) != HEIGHT or any(len(row) != WIDTH for row in grid):
        return unknown
    occupied = {(x, y): colour for y, row in enumerate(grid)
                for x, colour in enumerate(row) if colour}
    if sum(value == 'gray' for value in occupied.values()) >= 10:
        return dict(state='game-over', reason='gray board fill/end transition')
    if not queue_present:
        return dict(state='countdown', reason='board present, next queue absent') if not any(
            y >= 16 for x, y in occupied) else unknown
    remaining, floating = set(occupied), []
    while remaining:
        seed = remaining.pop()
        component, todo = {seed}, [seed]
        while todo:
            x, y = todo.pop()
            for point in ((x-1, y), (x+1, y), (x, y-1), (x, y+1)):
                if point in remaining and occupied[point] == occupied[seed]:
                    remaining.remove(point); component.add(point); todo.append(point)
        supported = any(y == HEIGHT-1 or ((x, y+1) in occupied and (x, y+1) not in component)
                        for x, y in component)
        if len(component) == 4 and not supported and normalized(component) in SHAPES:
            floating.append(component)
    if len(floating) != 1:
        return unknown
    piece = floating[0]
    return dict(state='play', reason='board, next queue and unique floating tetromino',
                piece=sorted(piece), colour=occupied[next(iter(piece))],
                settled=sorted((x, y, c) for (x, y), c in occupied.items() if (x, y) not in piece))


def response(kind, before, after, direction=-1):
    if before.get('state') != 'play' or after.get('state') != 'play':
        return False
    a, b = set(map(tuple, before['piece'])), set(map(tuple, after['piece']))
    old = {(x, y): c for x, y, c in before['settled']}
    new = {(x, y): c for x, y, c in after['settled']}
    if kind == 'landing':
        landed = a
        while all(y+1 < HEIGHT and (x, y+1) not in old for x, y in landed):
            landed = {(x, y+1) for x, y in landed}
        return all(new.get(p) == before['colour'] for p in landed) and all(
            new.get(p) == c for p, c in old.items()) and len(new) == len(old)+4
    if old != new or before['colour'] != after['colour']:
        return False
    if kind == 'lateral':
        dx = min(x for x, y in b)-min(x for x, y in a)
        return normalized(a) == normalized(b) and dx * direction > 0
    return kind == 'rotation' and normalized(a) != normalized(b) and normalized(b) in {
        rotated(a), rotated(rotated(a)), rotated(rotated(rotated(a)))}


def lateral(observation):
    piece = set(map(tuple, observation['piece']))
    settled = {(x, y) for x, y, _ in observation['settled']}
    for delta, button in ((-1, 'Left'), (1, 'Right')):
        if all(0 <= x+delta < WIDTH and (x+delta, y) not in settled for x, y in piece):
            return button, delta
    return None


def colour(rgb):
    r, g, b = rgb
    # Time Warp's dark patterned tile (C1 run: (48, 98, 48)); empty cells stay under ~55.
    if 80 <= max(rgb) < 110 and g > r * 1.6 and g > b * 1.6:
        return 'tile'
    if max(rgb) < 110:
        return None
    if max(rgb)-min(rgb) < 35:
        return 'gray' if min(rgb) > 125 else None
    if r > 100 and b > 100 and g < min(r, b)*0.7: return 'purple'
    if g > 100 and b > 100 and r < min(g, b)*0.7: return 'cyan'
    if r > 130 and g > 70 and b < 80: return 'yellow' if g > r*0.72 else 'orange'
    if g > r*1.3 and g > b*1.3: return 'green'
    if b > r*1.3 and b > g*1.3: return 'blue'
    if r > g*1.4 and r > b*1.4: return 'red'
    # Brightened cells (C1 run: (227, 209, 145)): occupied, colour unknown.
    return 'pale' if min(rgb) > 120 else None


# The GAME OVER summary (GAME OVER, LINES, SCORE, LEVEL, TIME): five centred light text lines
# with dark gaps between them; while it rises, the grayed board sinks below the board's place.
# Rows measured on S1's T1/T2 end screens (HARNESS-LANE.md, C3), x 780..1140 every 3 px.
SUMMARY_LINES = (348, 474, 558, 642, 726)  # top row of each text line; each is ~18 px tall
SUMMARY_GAPS = (396, 420, 516, 600, 684)
SINKING_ROWS = (996, 1014, 1032, 1050)


def bright(pixel, y):
    return sum(min(pixel(x, y)) > 150 for x in range(780, 1140, 3))


def end_screen(pixel):
    """(state, why) for the game-over summary, its sinking gray board, or a mode-complete
    summary (`play_board_end`); None otherwise."""
    lines = sum(any(bright(pixel, y + d) >= 2 for d in range(0, 20, 3)) for y in SUMMARY_LINES)
    if lines == len(SUMMARY_LINES) and not any(bright(pixel, y) for y in SUMMARY_GAPS):
        return 'game-over', 'GAME OVER summary: five centred text lines'
    if all(bright(pixel, y) >= 30 for y in SINKING_ROWS):
        return 'game-over', 'GAME OVER transition: gray board below its playing place'
    return play_board_end.summary(pixel)


def observe(path):
    try:
        image = play_png.decode(path)
        if not image or image[:2] != (1920, 1080):
            raise ValueError('requires presented 1920x1080 frame')
        _, _, channels, rows = image
        def pixel(x, y):
            return rows[y][x*channels:x*channels+3]
        def cell(x, y):
            samples = [pixel(x+dx, y+dy) for dx in (-2, 0, 2) for dy in (-2, 0, 2)]
            return colour(tuple(sorted(p[c] for p in samples)[4] for c in range(3)))
        grid = [[cell(LEFT+x*CELL+20, TOP+y*CELL+20) for x in range(WIDTH)]
                for y in range(HEIGHT)]
        border = all(colour(pixel(x, y)) == 'cyan' for x, y in
                     ((754, 300), (754, 600), (1166, 300), (1166, 600)))
        queue = sum(cell(x, y) not in (None, 'gray') for x in (1230, 1270, 1310)
                    for y in (200, 240, 320, 360, 440, 480)) >= 4
        found = classify(grid, queue, border, end_screen(pixel))
        # The HOLD box left of the board: provisional sample points, to recheck on the first
        # full-size C1 captures (S1's frames had it empty).
        found['hold'] = sum(cell(x, y) not in (None, 'gray') for x in (560, 600, 640, 680)
                            for y in (170, 200, 230, 260)) >= 4
        return found
    except (OSError, ValueError, IndexError, TypeError, struct.error, zlib.error):
        return dict(state='unknown', reason='unreadable/unrecognized board')
