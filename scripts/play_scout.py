"""Unscored lift scout. Only an operator can confirm the four pictured landmarks."""
import secrets

import play_steps
from play_watch import Stop

GATES = ('Continue', 'pier', 'move', 'Circle')
ACK_SECONDS = 35
HOLD = 36
INPUT = 'Circle+LUp'
PULSES = {f'{axis}~{duration}' for axis in ('RLeft', 'RRight', 'RUp', 'RDown')
          for duration in ('0.08', '0.12')}
MAX_AIM = 4
SETTLE = 12
# Walk, stopped and Circle shots, full Circle decision, timed neon and cleanup.
ROUTE_RESERVE = 95
NEUTRAL = ('Snapshot { buttons: {}, axes: Axes { left: (128, 128), right: (128, 128), '
           'l2: 0, r2: 0 } }')


def pulse(run, value):
    if value not in PULSES:
        raise Stop('invalid aim')
    axis = value.partition('~')[0]
    coordinate = 'x' if axis in ('RLeft', 'RRight') else 'y'
    level = 0 if axis in ('RLeft', 'RUp') else 255
    if run.limit - run.now() < ROUTE_RESERVE + SETTLE + 12:
        raise Stop('insufficient time for aim and route')
    if run.status(2).get('effective_input') != NEUTRAL:
        raise Stop('aim requires neutral')
    try:
        if run.control('press ' + value, 1) != f'pressed right stick {coordinate} {level}':
            raise Stop('aim press failed')
        run.wait(0.25)
    finally:
        # Like neon, attempt release even if a status check latched the guard.
        if run.process.poll() is None:
            reply = play_steps.Run.control(run, 'release ' + axis, 1)
            if reply != 'released right stick ' + coordinate:
                raise Stop('aim release failed')
    run.check()
    if run.status(2).get('effective_input') != NEUTRAL:
        raise Stop('aim did not return to neutral')
    run.wait(SETTLE)


def checkpoint(run, name):
    """Append the printed line to commands.txt after inspecting the named capture."""
    previous = getattr(run, 'confirmed', ())
    if GATES[len(previous):len(previous) + 1] != (name,):
        raise Stop('unexpected checkpoint: ' + name)
    aim = name == 'move' and getattr(run, 'source_probe', False) and run.guard is not None
    history = getattr(run, 'checkpoint_history', '')
    for count in range(MAX_AIM + 1):
        shot = run.capture(name)
        proof = f'{name} {shot.name} {secrets.token_hex(8)}'
        expected = 'ack ' + proof
        choices = {}
        if aim and count < MAX_AIM:
            choices = {f'aim {proof} {value}': value for value in PULSES}
        deadline = run.limit - ROUTE_RESERVE if aim else run.limit
        until = min(deadline, run.now() + ACK_SECONDS)
        run.say(f'inspect {shot.name} then append exactly: {expected}')
        line = decision(run, name, history, expected, choices, until)
        history += line + '\n'
        if line == expected:
            run.checkpoint_history = history
            run.confirmed = (*previous, expected)
            run.note(confirmed=name, capture_name=shot.name)
            return
        run.note(aim=choices[line], capture_name=shot.name)
        pulse(run, choices[line])


def decision(run, name, history, expected, choices, until):
    while True:
        run.check()
        text = run.commands.read_text(encoding='utf-8') if run.commands.exists() else ''
        if run.now() >= until:
            raise Stop('checkpoint timeout: ' + name)
        for line in (expected, *choices):
            if text == history + line + '\n':
                return line
        if text != history:
            raise Stop('stale or invalid checkpoint input: ' + name)
        run.wait(0.25)


def neon(run):
    """One uninterrupted input, with time for the last capture and a bounded release."""
    if len(getattr(run, 'confirmed', ())) != len(GATES):
        raise Stop('missing scout checkpoint')
    if run.limit - run.now() < HOLD + 16:
        raise Stop('insufficient scout time')
    try:
        play_steps.Run.step(run, 'press', INPUT, 'press ' + INPUT)
        start = run.now()
        for offset in (5, 10, 15, 20, 25, 30):
            run.wait(start + offset - run.now())
            if run.now() >= start + HOLD - 4:
                raise Stop('late scout capture')
            run.capture(f'neon-{offset}')
        run.wait(start + HOLD - run.now())
    finally:
        # The guard may already have asked for quit. Attempt release even when latched,
        # never contact an exited process and never reset or suppress the watchdog.
        if run.process.poll() is None:
            reply = play_steps.Run.control(run, 'release ' + INPUT, 1)
            if not reply or not reply.startswith('released '):
                raise Stop('scout release failed')
    run.wait(1.5)
