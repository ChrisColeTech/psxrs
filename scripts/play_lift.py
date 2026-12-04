"""Granted isolated lift scenarios: preflight, independent deadline, cleanup, failure-safe report.
The lead grants GPU bus04; the immediate conflict check covers both cards without quiet waiting.
"""
import contextlib
import json
import os
import subprocess
import time
from pathlib import Path

import play_control
import play_gpu
import play_lift_run
import play_screens
import play_steps
import quiet_play
import play_preflight
import play_result
from play_deadline import Deadline
from play_preflight import sha256

QUIT_WAIT = 30.0
IMAGE = 'lift-image.exe'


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


def preflight(arguments, scenario, source, name=None, records=None):
    """Why the run must not start, or None. Reads only."""
    if arguments.real_save:
        return '--real-save is refused: a test run keeps its saves in its own folder'
    why = play_preflight.unsupported(arguments, scenario)
    if why:
        return why
    image = Path(source) / IMAGE
    if not image.is_file():
        return 'no %s in %s' % (IMAGE, source)
    wanted = getattr(arguments, 'image_sha256', None) or scenario.get('image_sha256')
    if wanted and sha256(image) != wanted:
        return 'the image is not the one wanted (%s)' % wanted
    try:
        play_lift_run.press_hold(scenario)
        found = play_preflight.references(scenario, name)
        if records is not None:
            records.extend(found)
    except Exception as error:
        return 'scenario references: %s' % error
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
    try:
        reply = play_control.pipe(process.pid, 'quit', 5.0).strip()
    except (OSError, TimeoutError) as error:
        reply = 'error: %s' % error
    try:
        process.wait(QUIT_WAIT)
        return 'quit (%s), exit code %s' % (reply, process.poll())
    except subprocess.TimeoutExpired:
        process.terminate()
    try:
        process.wait(QUIT_WAIT)
    except subprocess.TimeoutExpired:
        return 'STILL RUNNING after quit and its handle\'s end: %d' % process.pid
    return 'did not exit 30 s after quit (%s): ended by its handle' % reply


def start(arguments, scenario, name, source, executable, folder, gpu=play_gpu):
    env = environment(scenario, arguments.env)
    if scenario.get('frames'):  # One host row per guest flip, aligned by its start_unix_ms.
        env['PSXRS_LIFT_FRAMES'] = str(folder / 'frames.csv')
    references = []
    why = preflight(arguments, scenario, source, name, references)
    if why:
        raise SystemExit('%s: nothing was started' % why)
    why = why or gpu.start_check(print)
    if why:
        raise SystemExit('%s: nothing was started' % why)
    folder.mkdir(parents=True)
    seconds = arguments.seconds if arguments.seconds is not None else scenario['seconds']
    meta = dict(scenario=name, source=str(source), exe=str(executable), backend='lift',
                seconds=seconds, window=scenario.get('window'), steps=scenario['steps'],
                route=scenario.get('route', []), checks=scenario.get('checks', {}),
                definition=scenario, references=references,
                purpose=scenario.get('purpose', 'route'),
                save_origin='fresh isolated run root',
                env={key: value for key, value in env.items() if key.startswith('PSXRS_')},
                host_sha256=sha256(executable), image_sha256=sha256(Path(source) / IMAGE),
                sheet_every=scenario.get('sheet_every', 0), started=folder.name[:15],
                gpu=play_gpu.BUS, controlled=scenario.get('controlled'))
    manifest = Path(source) / 'manifest.json'
    meta['manifest_sha256'] = sha256(manifest) if manifest.is_file() else None
    (folder / 'run.json').write_text(json.dumps(meta, indent=1), encoding='utf-8')
    print(folder, flush=True)
    matcher = process = run = deadline = None
    error, ended, closed, cleanup = None, None, 'not started', []
    started, spawned_unix = time.monotonic(), None
    try:
        matcher = (play_screens.Matcher(play_screens.config(scenario['match'],
                                                          scenario['references']))
                   if scenario.get('route') else None)
        game, before = folder / 'game', quiet_play.foreground()
        with (folder / 'player.out.txt').open('xb') as stream:
            started, spawned_unix = time.monotonic(), time.time()
            command = [str(executable), 'play', str(source), '--test-run', str(game)]
            process = subprocess.Popen(command,
                                       stdin=subprocess.DEVNULL, stdout=stream,
                                       stderr=subprocess.STDOUT, creationflags=quiet_play.FLAGS,
                                       env=env)
        deadline = Deadline(process, seconds, started)
        run = play_lift_run.QuietRun(folder, process, play_steps.expand(scenario['steps']), seconds,
                                     scenario, matcher, None)
        run.started, run.deadline = started, deadline
        run.reader, run.gpu_text = gpu.look, gpu.memory
        run.watcher = gpu.Watcher(process.pid, lambda found: play_lift_run.quit_now(
            process.pid, run.say))
        error = quiet_play.check_start(quiet_play.Player(process), str(game), before,
                                       note=run.say)
        if error is None:
            run.say('silent test run (window use is only logged)')
            run.watcher.start()
            error = run.execute()
    except play_lift_run.End as end:
        ended = str(end)
        if run and run.current_step in ('watch', 'controlled'):
            run.steps_done += 1
        else:
            error = 'deadline/end before required route or steps completed'
    except (Exception, KeyboardInterrupt) as stop:
        error = '%s: %s' % (type(stop).__name__, stop)
    finally:
        for label, action in cleanup_actions(run, process, matcher, deadline):
            try:
                value = action()
                if label == 'player':
                    closed = value
                    if 'ended by' in value or 'STILL RUNNING' in value:
                        cleanup.append(value)
                elif value:
                    cleanup.append('%s: %s' % (label, value))
            except Exception as failure:
                cleanup.append('%s: %s' % (label, failure))
    try:
        unchanged = sha256(Path(source) / IMAGE) == meta['image_sha256']
    except OSError as failure:
        unchanged, error = False, str(failure)
    result = dict(exit_code=process.poll() if process else None,
                  seconds=round(time.monotonic() - started, 1), spawned_unix=spawned_unix,
                  steps_done=run.steps_done if run else 0,
                  steps=len(play_steps.expand(scenario['steps'])),
                  step_error=error, ended=ended, closed=closed,
                  cleanup_errors=cleanup, image_unchanged=unchanged,
                  route_result=run.route_result if run else dict(
                      required=bool(scenario.get('route')), verdict='not-started'))
    if deadline and deadline.forced:
        cleanup.append('independent deadline ended the player')
    play_result.finish(folder, result)
    return folder


def cleanup_actions(run, process, matcher, deadline):
    if run:
        yield 'input releases', run.release_inputs
        if run.watcher and run.watcher.is_alive():
            yield 'watcher', run.watcher.stop
    if process:
        asked = bool(run and run.watcher and run.watcher.found)
        yield 'player', lambda: close(process, asked=asked)
    if matcher:
        yield 'matcher', matcher.close
    if run:
        yield 'events', run.events.close
    if deadline:
        yield 'deadline', deadline.close
