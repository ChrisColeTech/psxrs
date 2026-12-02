"""Bounded headless native runs using native-run, with the shared play report schema."""
import json
import subprocess
import time
from pathlib import Path

import play_lift
import play_report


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
    why = preflight(scenario, source)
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
    started, timed_out = time.monotonic(), False
    with (folder / 'run.log').open('xb') as stream:
        process = subprocess.Popen([str(executable), str(source)], env=env,
                                   stdin=subprocess.DEVNULL, stdout=stream,
                                   stderr=subprocess.STDOUT)
        try:
            code = process.wait(timeout=seconds)
        except subprocess.TimeoutExpired:
            timed_out = True
            process.kill()
            code = process.wait()
    lines = (folder / 'run.log').read_text(encoding='utf-8', errors='replace').splitlines()
    stops = [line for line in lines if 'error:' in line or 'trap:' in line or 'fault' in line]
    result = dict(outcome='timeout' if timed_out else 'completed' if code == 0 else 'exited',
                  exit_code=code, seconds=round(time.monotonic() - started, 3),
                  steps_done=0, steps=0, step_error='bounded timeout' if timed_out else
                  (stops[-1] if stops else None),
                  native_imports=sum(line.startswith('native import:') for line in lines),
                  native_metrics=[line for line in lines if line.startswith('metrics ')],
                  first_flip=False)
    (folder / 'result.json').write_text(json.dumps(result, indent=1), encoding='utf-8')
    print(play_report.write(folder))
    return folder
