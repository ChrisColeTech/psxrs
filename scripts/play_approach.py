"""C2 no-target cycles (lead, 2026-12-04): when lock-on finds no HP bar, move toward the
nearest enemy on the minimap before the next lock-on. The minimap is north-up and the stick
is camera-relative, so the quarter turn between them is learned: a press that leaves the
nearest dot farther turns the mapping by a quarter for the next one. Navigation only: the
press is recorded, never counted as a proved response.
"""
import play_minimap

HOLD = 1.0  # seconds of stick toward the enemy


def stick(dx, dy, turn):
    """The left-stick words for a minimap offset (y down) after `turn` quarter turns."""
    x, y = dx, -dy  # the stick's y is up
    for _ in range(turn % 4):
        x, y = y, -x  # a quarter turn clockwise
    largest = max(abs(x), abs(y)) or 1.0
    return 'L%.2f/%.2f' % (x / largest, y / largest)


class Approach:
    def __init__(self):
        self.turn = 0

    def step(self, controller, combat):
        """One move toward the nearest dot; its outcome (closer or not) for the stats."""
        before = controller.snapshot('approach-before')
        found = combat.dots(before)
        if found is None:
            return dict(moved=False, why='no enemy dots on the minimap')
        names = stick(found[3], found[4], self.turn)
        action = controller.pulse('approach', names, HOLD, before)
        after = controller.snapshot('approach-after')
        start, end = play_minimap.distance(found), play_minimap.distance(combat.dots(after))
        closer = end is not None and end < start
        action.update(after=after['capture'], navigation=True, observed=None,
                      nearest_before=round(start, 1),
                      nearest_after=None if end is None else round(end, 1), closer=closer)
        if not closer:
            self.turn += 1
        return dict(moved=True, closer=closer, turn=self.turn % 4)
