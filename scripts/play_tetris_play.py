"""Sustained, state-aware Tetris play through the pipe (docs/11 C1): each piece is observed on
the board, placed by `play_tetris_model.best`, and its landing verified against the model
(lines cleared included). Game-over ends the sample and fails the sustained gate. Short taps,
each released explicitly; the first drops keep the old 0.15 s hold so G41 (one hard drop,
two landings) is measured against the short hold in the same run.
"""
import time

from play_tetris_model import best, clear, direction, landing, turns
from play_board import normalized

TAP, GAP = 0.05, 0.06
OLD_DROPS, OLD_HOLD = 4, 0.15  # G41 comparison: the probes' drop hold, then TAP
HOLD_BUTTONS = ('L1', 'R1')  # tried in order once; the hold box must fill
ROUNDS = 2  # bounded corrections of rotation/column per piece
FIRST_PIECE = 30.0  # seconds for the countdown to end in a first floating piece
SETTLE_LOOKS = 3  # extra captures after a drop until the settled cells stop changing


def cells(row):
    return {tuple(cell) for cell in row['piece']}


def settled(row):
    return {(x, y) for x, y, _ in row['settled']}


class Player:
    def __init__(self, controller, inconclusive):
        self.c, self.run, self.inconclusive = controller, controller.run, inconclusive
        self.pause = getattr(self.run, 'pause', time.sleep)
        self.turn, self.hold_button = None, None
        # Fewer captures (each stalls a PS5 guest): no look after a shift, one after a rotation;
        # the landing check proves both. Off unless the scenario asks (`lean = true`).
        self.lean = bool(controller.spec.get('lean'))
        self.stats = dict(pieces=0, lines=0, mismatches=0, game_over=False, drops=[],
                          hold=None, reason=None)

    def tap(self, names, hold=TAP):
        reply = self.run.control('press %s~%g' % (names, hold))
        try:
            if not reply or not reply.startswith('pressed '):
                raise self.inconclusive('missing/rejected press response: %r' % reply)
            self.pause(hold + 0.02)
        finally:
            released = self.run.control('release ' + names)
            if not released or not released.startswith('released '):
                self.c.activity.uncertain()
                raise self.inconclusive('missing/rejected release response: %r' % released)
        self.pause(GAP)

    def look(self, name):
        row = self.c.await_state('play', 8, name)
        return row

    def action(self, kind, before, after, observed, **extra):
        self.c.activity.actions.append(dict(kind=kind, before=before['capture'],
                                            after=after['capture'], issued=True,
                                            observed=observed, review_status='automatic',
                                            **extra))

    def rotate(self, row, target):
        for _ in range(1 if self.lean else ROUNDS):
            if self.turn is None and normalized(cells(row)) != target:
                self.tap('Cross')
                after = self.look('sustain-turn')
                self.turn = direction(cells(row), cells(after))
                self.action('rotation', row, after, self.turn is not None)
                row = after
            count = turns(cells(row), target, self.turn or 1)
            if not count:
                return row
            for _ in range(count):
                self.tap('Cross')
            after = self.look('sustain-rotated')
            self.action('rotation', row, after, normalized(cells(after)) == target)
            row = after
        return row

    def shift(self, row, left):
        if self.lean:  # no capture: the landing (its exact cells) proves the column
            moves = left - min(x for x, _ in cells(row))
            for _ in range(abs(moves)):
                self.tap('Right' if moves > 0 else 'Left')
            moved = [[x + moves, y] for x, y in cells(row)]
            return dict(row, piece=sorted(moved), moved=moves)
        for _ in range(ROUNDS):
            moves = left - min(x for x, _ in cells(row))
            if not moves:
                return row
            for _ in range(abs(moves)):
                self.tap('Right' if moves > 0 else 'Left')
            after = self.look('sustain-moved')
            self.action('lateral', row, after,
                        min(x for x, _ in cells(after)) == left and
                        normalized(cells(after)) == normalized(cells(row)))
            row = after
        return row

    def drop(self, row):
        hold = OLD_HOLD if len(self.stats['drops']) < OLD_DROPS else TAP
        piece, board = cells(row), settled(row)
        shape, left = normalized(piece), min(x for x, _ in piece)
        placed = landing(shape, left, board) or piece
        expected, lines = clear(board | placed)
        self.run.check()
        frame = self.run.frames
        self.tap('Up', hold)
        after = self.settled_view()
        got = settled(after)
        record = dict(hold=hold, frame_before=frame, expected_cells=len(expected),
                      observed_cells=len(got), lines=lines, exact=got == expected)
        self.stats['drops'].append(record)
        self.action('landing', row, after, record['exact'], hold=hold)
        if row.get('moved'):  # lean: the shift is proved by this exact landing
            self.action('lateral', row, after, record['exact'], moves=row['moved'])
        if record['exact']:
            self.stats['lines'] += lines
        else:
            self.stats['mismatches'] += 1
        return after

    def settled_view(self):
        """The board after a drop once two captures in a row agree on its settled cells. The
        C1 run showed the cause of G41: the hard drop's fading trail, captured right after the
        drop, reads as settled cells (it did so at 0.15 s and 0.05 s holds alike)."""
        row = self.c.await_state('play', 8, 'sustain-landed')
        for _ in range(SETTLE_LOOKS):
            again = self.c.await_state('play', 8, 'sustain-settled')
            if settled(again) == settled(row):
                return again
            row = again
        return row

    def try_hold(self, row):
        for button in HOLD_BUTTONS:
            self.tap(button)
            after = self.look('sustain-hold')
            if after.get('hold'):
                self.hold_button = button
                self.stats['hold'] = dict(button=button, verified=True)
                self.action('hold', row, after, True, button=button)
                return after
            # Which button holds is being found out: a button that did not is noted, and is
            # not counted as a failed control response.
            self.stats.setdefault('hold_not', []).append(button)
            row = after
        self.stats['hold'] = dict(button=None, verified=False)
        return row

    def play(self, seconds):
        end = self.run.now() + seconds
        try:
            # The first piece follows the countdown and GO! (C1 rerun: 8 s ran out on them).
            row = self.c.await_state('play', FIRST_PIECE, 'sustain-piece')
            while self.run.now() < end:
                if self.stats['pieces'] == 1 and self.stats['hold'] is None:
                    row = self.try_hold(row)
                plan = best(cells(row), settled(row))
                if plan is None:
                    raise self.inconclusive('no placement fits: top-out imminent')
                row = self.shift(self.rotate(row, plan['shape']), plan['left'])
                row = self.drop(row)
                self.stats['pieces'] += 1
            self.stats['reason'] = 'sustained budget completed'
        except self.inconclusive as error:
            game_over = self.c.activity.game_over_at is not None
            complete = str(error).startswith('complete')  # the mode's own end (C4)
            self.stats.update(game_over=game_over, completed=complete, reason=str(error))
            if not (game_over or complete):
                raise
        finally:
            self.c.activity.sustained = self.stats
            self.run.note(sustained=self.stats)
        return self.stats
