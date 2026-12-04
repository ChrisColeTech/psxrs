"""Tetris control through the pipe, verified on the board (`play_board`): bounded probes."""
import play_board


def probes(controller, inconclusive):
    """Three bounded lateral/rotation/landing manipulation cycles; not a survival policy."""
    for _ in range(3):
        for kind in ('lateral', 'rotation', 'landing'):
            before = controller.await_state('play', 15, 'controls-before-' + kind)
            direction = -1
            if kind == 'lateral':
                move = play_board.lateral(before)
                if move is None:
                    raise inconclusive('no verified clear lateral cell')
                names, direction = move
            elif kind == 'rotation':
                piece = set(map(tuple, before['piece']))
                if play_board.normalized(piece) == play_board.rotated(piece):
                    continue  # O rotation has no visible board effect; never claim a pass.
                names = 'Cross'
            else:
                names = 'Up'
            action = controller.pulse(kind, names, 0.15, before)
            after = controller.await_state('play', 10, 'controls-after-' + kind)
            action.update(after=after['capture'],
                          observed=play_board.response(kind, before, after, direction))
            if not action['observed']:
                raise inconclusive('%s input issued, board response not established' % kind)
