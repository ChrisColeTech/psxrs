"""A required capture that timed out while the game was only slow. An ambiguous transport
timeout may still produce its file, so it gets one replacement request and passive file waiting.
A completed explicit-busy response cannot produce a file: after another observed frame advance,
ask again within the same fixed file deadline (R18-BASELINE). Any request's late file counts.
A player that stops answering, or exhausts its progress/file deadline, ends the run.

The player itself answers "no retained game frame" when its presenter stayed busy past the
capture's 3 s patience (a long submission holds it, M7.md §28.11), so that its window thread
keeps answering: that is a capture that ran out of time too, and is retried the same way. The
frames must advance within the retry's wait; one status alone doesn't decide it, as a loading
frame can take longer than the patience.

The frames get their own wait, `FRAMES_WAIT`, and the file its own `RETRY_WAIT` from the moment
they advance: a cold frame that builds hundreds of pipelines can take 30 s by itself
(firstlight-walk, W1 2026-12-10: frame 2487 took 30.1 s, its frames advanced 29.9 s into the
retry's old shared 30 s, and the file had no time left).
"""
import time

# How long the retry waits for the frames to advance: the longest cold frame seen, twice over.
FRAMES_WAIT = 60.0
# How long the retry waits for the capture's file: the player gives up on a reply after 10 s.
RETRY_WAIT = 30.0
POLL = 0.5
BUSY = 'no retained game frame'


def timed_out(reply):
    """Whether a capture's reply says it ran out of time (the player's limit, our pipe's, or the
    presenter's patience)."""
    return reply is None or 'timed out' in reply or BUSY in reply


def landed(path):
    """Whether the capture's file is there and no longer growing."""
    if not path.is_file():
        return False
    size = path.stat().st_size
    time.sleep(0.1)
    return size > 0 and path.stat().st_size == size


def retry(run, file, path, frames_before, stop):
    """Retries a capture that timed out; answers its reply once its file is there, or raises
    `stop` (the run's Stop) with why not. Every outcome is noted and said."""
    asked = run.now()
    run.check()
    while not run.mute and run.frames <= frames_before and run.now() - asked < FRAMES_WAIT:
        time.sleep(POLL)
        run.check()
    if run.mute or run.frames <= frames_before:
        why = 'not answering its status' if run.mute else 'its frames stopped at %d' % run.frames
        run.note(capture_retry=file, outcome='not retried', why=why)
        raise stop('required capture %s timed out, and the player is %s' % (file, why))
    advanced = run.now()
    requested_frame = run.frames
    reply = None

    def ask(timeout):
        reply = run.control('capture %s' % file, timeout)
        if reply and reply.startswith('error') and not timed_out(reply):
            raise stop('required capture %s failed: %s' % (file, reply))
        return reply

    if not landed(path):
        reply = ask(RETRY_WAIT)
    while not landed(path):
        if run.now() - advanced >= RETRY_WAIT:
            run.note(capture_retry=file, outcome='timed out again', waited=round(RETRY_WAIT, 1))
            why = 'busy retry deadline exceeded' if reply and BUSY in reply else 'timed out twice'
            raise stop('required capture %s %s (%.0f s retry)' % (file, why, RETRY_WAIT))
        run.check()
        if run.mute:
            raise stop('required capture %s: player is not answering its status' % file)
        remaining = RETRY_WAIT - (run.now() - advanced)
        if reply and BUSY in reply and run.frames > requested_frame and remaining > 0:
            requested_frame = run.frames
            if not landed(path):
                reply = ask(remaining)
        time.sleep(POLL)
    waited = round(run.now() - asked, 1)
    run.note(capture_retry=file, outcome='taken', waited=waited)
    run.say('capture %s timed out while the game was slow; retried, taken after %.1f s more'
            % (file, waited))
    return 'captured (retried)'
