"""Bounded sustained Neptunia acquisition after the observation probes: alternating movement,
camera and attack pulses with one capture a cycle, guarded like the probes. Observation only:
effects and activity stay pending/manual-review and never promote a verdict or an FPS row.
"""

# One cycle: about 5 s of acknowledged pulses (each also waits for its release and 0.5 s).
CYCLE = (('move_left', 'LLeft', 0.8), ('camera', 'RRight', 0.4), ('attack', 'Square', 0.3),
         ('move_right', 'LRight', 0.8), ('attack', 'Square', 0.3), ('camera', 'RLeft', 0.4))
CYCLE_SECONDS = sum(hold + 0.6 for _, _, hold in CYCLE)


def guarded(row):
    return row.get('overlay_gone') is True and row.get('world_candidate') is True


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
