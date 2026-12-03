"""A `lift` scenario: the title played as a quiet test run (docs/waves/QUIET.md) on GPU 1.

Before the start: the image's SHA-256 is the scenario's, no PSXRS_ variable is set but the
scenario's and --env's, the screen references exist, and GPU 1 (PCI bus 04) is free at two looks
30 s apart. The player starts with `play <package> --test-run <run>\\game`, without a console, at
Below Normal. Within 30 s it must be on bus 04 by its log and nvidia-smi; while it runs, it is
asked to quit within 2 s of anything busy appearing there. At the end it is always closed: the
pipe's quit, then, 30 s later, its own process through the handle it was started with.
"""
import contextlib
import hashlib
import json
import os
import subprocess
from pathlib import Path

import play_control
import play_gpu
import play_lift_run
import play_progress
import play_report
import play_screens
import play_steps
import quiet_play

QUIT_WAIT = 30.0
IMAGE = 'lift-image.exe'


def sha256(path):
    value = hashlib.sha256()
    with open(path, 'rb') as stream:
        while block := stream.read(1 << 22):
            value.update(block)
    return value.hexdigest()


def environment(scenario, extra, current=None):
    """The player's environment: the current one with only the intended PSXRS_ variables."""
    current = dict(os.environ if current is None else current)
    # Harness input location was resolved when loading scenarios; it is not a runtime option.
    current.pop('PSXRS_REFERENCES_DIR', None)
    given = sorted(name for name in current if name.startswith('PSXRS_'))
    if given:
        raise SystemExit('PSXRS_ variables are already set (%s): nothing was started'
                         % ', '.join(given))
    wanted = dict(value.split('=', 1) for value in [*scenario.get('env', []), *extra])
    return dict(current, **wanted)


def preflight(arguments, scenario, source):
    """Why the run must not start, or None. Reads only."""
    if arguments.real_save:
        return '--real-save is refused: a test run keeps its saves in its own folder'
    image = Path(source) / IMAGE
    if not image.is_file():
        return 'no %s in %s' % (IMAGE, source)
    wanted = getattr(arguments, 'image_sha256', None) or scenario.get('image_sha256')
    if wanted and sha256(image) != wanted:
        return 'the image is not the one wanted (%s)' % wanted
    if scenario.get('route'):
        missing = play_screens.missing_references(scenario['match'], scenario['references'])
        if missing:
            return 'screen references are missing: %s' % ', '.join(missing)
    controlled = scenario.get('controlled', {})
    if controlled.get('kind') == 'neptunia' and not Path(controlled['tutorial_reference']).is_file():
        return 'controlled tutorial reference is missing: %s' % controlled['tutorial_reference']
    if controlled.get('mode') == 'observation' and not Path(controlled['loading_reference']).is_file():
        return 'observation loading reference is missing: %s' % controlled['loading_reference']
    return None


def close(process, asked=False):
    """Always: the pipe's quit, then, if the player has not exited 30 s later, its own process
    through this handle (its job ends the game's process with it). Nothing else is ended.
    `asked`: quit was sent already (GPU 1 became busy), so its exit is waited for first."""
    if asked:
        with contextlib.suppress(subprocess.TimeoutExpired):
            process.wait(QUIT_WAIT)
    if process.poll() is not None:
        return 'exited (code %s)%s' % (process.poll(), ' after the quit sent' if asked else '')
    status = quiet_play.fields(process.pid)
    used = status and status.get('test_run_used')
    try:
        reply = play_control.pipe(process.pid, 'quit', 5.0).strip()
    except (OSError, TimeoutError) as error:
        reply = 'error: %s' % error
    try:
        process.wait(QUIT_WAIT)
        return 'quit (%s), test_run_used %s, exit code %s' % (reply, used, process.poll())
    except subprocess.TimeoutExpired:
        process.terminate()
    try:
        process.wait(QUIT_WAIT)
    except subprocess.TimeoutExpired:
        return 'STILL RUNNING after quit and its handle\'s end: %d' % process.pid
    return 'did not exit 30 s after quit (%s): ended by its handle' % reply


def start(arguments, scenario, name, source, executable, folder, gpu=play_gpu):
    env = environment(scenario, arguments.env)
    why = preflight(arguments, scenario, source)
    why = why or gpu.start_check(print)
    if why:
        raise SystemExit('%s: nothing was started' % why)
    folder.mkdir(parents=True)
    seconds = arguments.seconds or scenario['seconds']
    meta = dict(scenario=name, source=str(source), exe=str(executable), backend='lift',
                seconds=seconds, window=scenario.get('window'), steps=scenario['steps'],
                route=[step['screen'] for step in scenario.get('route', [])],
                env=sorted(key for key in env if key.startswith('PSXRS_')),
                host_sha256=sha256(executable), image_sha256=sha256(Path(source) / IMAGE),
                sheet_every=scenario.get('sheet_every', 0), started=folder.name[:15],
                 gpu=play_gpu.BUS, controlled=scenario.get('controlled'))
    (folder / 'run.json').write_text(json.dumps(meta, indent=1), encoding='utf-8')
    print(folder, flush=True)
    matcher = (play_screens.Matcher(play_screens.config(scenario['match'],
                                                        scenario['references']))
               if scenario.get('route') else None)
    game, before = folder / 'game', quiet_play.foreground()
    with (folder / 'player.out.txt').open('xb') as stream:
        process = subprocess.Popen([str(executable), 'play', str(source), '--test-run', str(game)],
                                   stdin=subprocess.DEVNULL, stdout=stream,
                                   stderr=subprocess.STDOUT, creationflags=quiet_play.FLAGS,
                                   env=env)
    run = play_lift_run.QuietRun(folder, process, play_steps.expand(scenario['steps']), seconds,
                                 scenario, matcher, None)
    run.reader, run.gpu_text = gpu.look, gpu.memory
    run.watcher = gpu.Watcher(process.pid, lambda found: play_lift_run.quit_now(
        process.pid, run.say))
    error, ended = None, None
    try:
        error = quiet_play.check_start(quiet_play.Player(process), str(game), before)
        if error is None:
            run.say('silent test run, unused; the foreground window has not changed')
            run.watcher.start()
            error = run.execute()
    except play_lift_run.End as end:
        ended = str(end)
    except play_lift_run.Stop as stop:
        error = str(stop)
    finally:
        if run.watcher.is_alive():
            run.watcher.stop()
        closed = close(process, asked=run.watcher.found is not None)
        run.say('END: %s; closed: %s' % (ended or error or 'the steps are done', closed))
        if matcher:
            matcher.close()
        run.events.close()
    image = sha256(Path(source) / IMAGE)
    result = dict(outcome='exited' if error else 'completed', exit_code=process.poll(),
                  seconds=round(run.now(), 1), steps_done=run.steps_done, steps=len(run.steps),
                  step_error=error, ended=ended, closed=closed,
                  image_unchanged=image == meta['image_sha256'])
    (folder / 'result.json').write_text(json.dumps(result, indent=1), encoding='utf-8')
    print(play_report.write(folder))
    low, high = scenario.get('window', [0, seconds])
    print(play_progress.summary(folder, low, high))
    return folder
