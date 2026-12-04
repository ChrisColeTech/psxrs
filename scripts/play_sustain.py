"""Bounded sustained Neptunia acquisition after the observation probes: alternating movement,
camera and attack pulses with one capture a cycle, guarded like the probes. Observation only:
effects and activity stay pending/manual-review and never promote a verdict or an FPS row.
"""

# One cycle: about 5 s of acknowledged pulses (each also waits for its release and 0.5 s).
CYCLE = (('move_left', 'LLeft', 0.8), ('camera', 'RRight', 0.4), ('attack', 'Square', 0.3),
         ('move_right', 'LRight', 0.8), ('attack', 'Square', 0.3), ('camera', 'RLeft', 0.4))
CYCLE_SECONDS = sum(hold + 0.6 for _, _, hold in CYCLE)
# The combat observer's kind for each cycle action (move_left/right share `move`).
PROBE = dict(move_left='move_left', move_right='move_right', camera='camera', attack='attack')


def guarded(row):
    return row.get('overlay_gone') is True and row.get('world_candidate') is True


def strict(controller, seconds):
    """C2: the same cycle with every action proved by the combat observer (HUD state before,
    localized response after). Combat ending (results, loading, overlay) ends the sample; a
    missing response is a mismatch and fails the sustained gate. The game-over flag stays
    false: Neptunia's sample ends with its encounter, not a game-over."""
    run = controller.run
    end = run.now() + seconds
    stats = dict(actions=0, cycles=0, mismatches=0, game_over=False, reason=None,
                 failed=[])
    try:
        while run.now() + CYCLE_SECONDS <= end:
            for kind, names, hold in CYCLE:
                before = controller.snapshot('combat-before-' + kind)
                if not controller.observer.ready(PROBE[kind], before):
                    stats['reason'] = 'combat state ended before %s' % kind
                    return stats
                action = controller.pulse('sustain-' + kind, names, hold, before)
                after = controller.snapshot('combat-after-' + kind)
                observed = controller.observer.response(PROBE[kind], before, after)
                action.update(after=after['capture'], observed=bool(observed))
                stats['actions'] += 1
                if not observed:
                    stats['mismatches'] += 1
                    stats['failed'].append(dict(kind=kind, before=before['capture']))
            stats['cycles'] += 1
        stats['reason'] = 'sustained budget completed'
        return stats
    finally:
        controller.activity.sustained = stats
        run.note(sustained=stats)


def neptunia(controller, seconds):
    """Cycles until `seconds` would be passed or the guard fails; notes and returns why it
    stopped. A failed guard ends sustaining without input; it is not an error."""
    run = controller.run
    end, cycles = run.now() + seconds, 0
    why = 'sustain completed'
    while run.now() + CYCLE_SECONDS <= end:
        row = controller.snapshot('sustain')
        if not guarded(row):
            why = 'sustain stopped: overlay, blank/loading-only or unavailable scene'
            break
        for kind, names, hold in CYCLE:
            controller.pulse('sustain-' + kind, names, hold, row)
        cycles += 1
    result = dict(cycles=cycles, seconds=seconds, reason=why,
                  review_status='pending/manual-review')
    run.note(sustain=result)
    return result
