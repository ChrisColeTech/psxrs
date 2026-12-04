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


def cycle(spec):
    """The scenario's own observation cycle (`cycle = [[kind, buttons, hold], ...]`), else the
    default. Calibration runs use it to gather more pairs of one action (C2)."""
    given = spec.get('cycle')
    if not given:
        return CYCLE
    found = tuple((str(kind), str(names), float(hold)) for kind, names, hold in given)
    if any(not 0 < hold <= 2 for _, _, hold in found):
        raise ValueError('cycle holds must be more than 0 and at most 2 s')
    return found


def guarded(row):
    return row.get('overlay_gone') is True and row.get('world_candidate') is True


def combat_of(controller):
    """The strict combat checker (`play_combat.Combat`) behind the controller's observer."""
    return getattr(controller.observer, 'combat', None)


def proved(controller, kind, names, hold, label):
    """One action proved against a matched no-input interval just before it (lead, C2): a
    capture, the same time without input, the before capture, the pulse, the after capture.
    The action records the change, the baseline, the minimum and the margin; None (no input
    sent) when combat is not established at either earlier capture."""
    combat = combat_of(controller)
    base = controller.snapshot('combat-base-' + label)
    if not combat.ready(kind, base):
        return None
    controller.run.wait(hold + 0.55)  # pulse(): hold + 0.05, release, then 0.5
    before = controller.snapshot('combat-before-' + label)
    if not combat.ready(kind, before):
        return None
    action = controller.pulse(label, names, hold, before)
    after = controller.snapshot('combat-after-' + label)
    measured = combat.measure(kind, base, before, after)
    action.update(after=after['capture'], measured=measured,
                  observed=bool(measured and measured['passed']))
    return action


def strict(controller, seconds):
    """C2: strict proved combat cycles (`play_combat_cycle`). Combat ending (results,
    loading, overlay) ends the sample; a failed press or attack cycle is a mismatch and fails
    the sustained gate. Neptunia's sample ends with its encounter, never a game-over."""
    import play_combat_cycle  # lock-on + 3 attacks + moves + camera, per-cycle attack gate
    return play_combat_cycle.run(controller, seconds)


def triple(controller, kind, names, hold):
    """C2 calibration material, observation only: a no-input interval (base, before) and the
    action (before, after) of the same length, each frame guarded. The pair of captures is what
    a reviewer chooses regions, minimums and margins from; nothing is judged here."""
    base = controller.snapshot('calib-base-' + kind)
    if not guarded(base):
        return None
    controller.run.wait(hold + 0.55)
    before = controller.snapshot('calib-before-' + kind)
    if not guarded(before):
        return None
    action = controller.pulse('sustain-' + kind, names, hold, before)
    after = controller.snapshot('calib-after-' + kind)
    action.update(base=base['capture'], after=after['capture'])
    return after if guarded(after) else None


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
        for kind, names, hold in cycle(controller.spec):
            if controller.spec.get('calibration'):
                row = triple(controller, kind, names, hold)
                if row is None:
                    why = 'sustain stopped: overlay, blank/loading-only or unavailable scene'
                    break
            else:
                controller.pulse('sustain-' + kind, names, hold, row)
        else:
            cycles += 1
            continue
        break
    result = dict(cycles=cycles, seconds=seconds, reason=why,
                  review_status='pending/manual-review')
    run.note(sustain=result)
    return result
