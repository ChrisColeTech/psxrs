"""Bounded headless native runs using native-run, with the shared play report schema."""
import json
import subprocess
import time
from pathlib import Path

import play_lift
import play_preflight
import play_result


def preflight(scenario, source):
    if not scenario.get('headless') or scenario.get('steps') or scenario.get('route'):
        return 'native interactive scenarios need player integration; use a headless empty route'
    manifest = Path(source) / 'manifest.json'
    try:
        data = json.loads(manifest.read_text(encoding='utf-8'))
    except (OSError, ValueError) as error:
        return 'native manifest: %s' % error
    if data.get('backend') != 'native':
        return 'native scenario requires a native package'
    if not Path(scenario.get('app0', '')).joinpath('eboot.bin').is_file():
        return 'native scenario requires its read-only app0 folder'
    return None


def start(arguments, scenario, name, source, executable, folder):
    why = play_preflight.unsupported(arguments, scenario) or preflight(scenario, source)
    if arguments.real_save:
        why = '--real-save is unavailable for a native headless test'
    wanted = getattr(arguments, 'image_sha256', None) or scenario.get('image_sha256')
    if wanted:
        image = Path(source) / 'app.exe'
        if not image.is_file() or play_lift.sha256(image) != wanted:
            why = 'the native app.exe image is not the one wanted'
    if why:
        raise SystemExit('%s: nothing was started' % why)
    seconds = arguments.seconds or scenario['seconds']
    if seconds <= 0:
        raise SystemExit('native timeout must be positive')
    env = play_lift.environment(scenario, arguments.env)
    folder.mkdir(parents=True)
    env.update(PSXRS_NATIVE_EXEC='1', PSXRS_APP0=scenario['app0'],
               PSXRS_RUN_ROOT=str(folder / 'runtime'), PSXRS_X5_CONTINUE='1',
               PSXRS_X5_IMPORT_TRACE='1')
    meta = dict(scenario=name, source=str(source), exe=str(executable), backend='native',
                seconds=seconds, steps=[], checks={}, headless=True,
                host_sha256=play_lift.sha256(executable),
                manifest_sha256=play_lift.sha256(Path(source) / 'manifest.json'))
    (folder / 'run.json').write_text(json.dumps(meta, indent=1), encoding='utf-8')
    print(folder, flush=True)
    started, timed_out, code = time.monotonic(), False, None
    process, failure, cleanup = None, None, []
    try:
        with (folder / 'run.log').open('xb') as stream:
            process = subprocess.Popen([str(executable), str(source)], env=env,
                                       stdin=subprocess.DEVNULL, stdout=stream,
                                       stderr=subprocess.STDOUT)
            code = process.wait(timeout=seconds)
    except subprocess.TimeoutExpired:
        timed_out = True
    except (Exception, KeyboardInterrupt) as error:
        failure = '%s: %s' % (type(error).__name__, error)
    finally:
        if process and code is None:
            try:
                process.kill()
                code = process.wait(timeout=5)
            except Exception as error:
                cleanup.append('native cleanup: %s' % error)
    lines = (folder / 'run.log').read_text(encoding='utf-8', errors='replace').splitlines()
    stops = [line for line in lines if 'error:' in line or 'trap:' in line or 'fault' in line]
    outcome = 'timeout' if timed_out else 'completed' if code == 0 else 'exited'
    result = dict(process_outcome=outcome,
                  exit_code=code, seconds=round(time.monotonic() - started, 3),
                  steps_done=0, steps=0, step_error='bounded timeout' if timed_out else
                  (failure or (stops[-1] if stops else None)), cleanup_errors=cleanup,
                  native_imports=sum(line.startswith('native import:') for line in lines),
                  native_metrics=[line for line in lines if line.startswith('metrics ')],
                  first_flip=False)
    play_result.finish(folder, result)
    return folder
