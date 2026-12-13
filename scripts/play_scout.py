"""Unscored lift scout. Only an operator can confirm the four pictured landmarks."""
import secrets

import play_steps
from play_watch import Stop

GATES = ('Continue', 'pier', 'move', 'Circle')
ACK_SECONDS = 35
HOLD = 36
INPUT = 'Circle+LUp'


def checkpoint(run, name):
    """Append the printed line to commands.txt after inspecting the named capture."""
    previous = getattr(run, 'confirmed', ())
    if GATES[len(previous):len(previous) + 1] != (name,):
        raise Stop('unexpected checkpoint: ' + name)
    shot = run.capture(name)
    expected = f'ack {name} {shot.name} {secrets.token_hex(8)}'
    until = min(run.limit, run.now() + ACK_SECONDS)
    run.say(f'inspect {shot.name} then append exactly: {expected}')
    while True:
        run.check()
        text = run.commands.read_text(encoding='utf-8') if run.commands.exists() else ''
        if run.now() >= until:
            raise Stop('checkpoint timeout: ' + name)
        history = ''.join(line + '\n' for line in previous)
        if text == history + expected + '\n':
            run.confirmed = (*previous, expected)
            run.note(confirmed=name, capture_name=shot.name)
            return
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
