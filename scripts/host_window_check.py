"""Opt-in, single-launch Win32 host integration; requires a fresh explicit lead GPU grant."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

import play_gpu
from host_window_matrix import matrix, settings
from host_window_owner import Job
from host_window_run import Run
from host_window_win32 import user

ROOT = Path(__file__).resolve().parents[1]
EXE = ROOT / 'target/x86_64-pc-windows-msvc/release/psxrs-build.exe'
PACKAGE = ROOT / 'target/packages/tetris-slots'
HOST_HASH = 'd8ad1203f80e8977dcbb72a4005844d96af3c9e6b49ed6cf83f162e298792b4f'
IMAGE_HASH = '986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c'
GRANT = 'X9-HOST-CONTROLS-bus04-240s'


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def contents(path):
    return path.read_text(encoding='utf-8') if path.is_file() else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--grant', required=True, choices=[GRANT])
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if not __debug__:
        parser.error('fixture assertions require Python without -O')
    folder = args.output.resolve()
    if not folder.is_relative_to(ROOT / 'build') or folder.exists():
        parser.error('output must be a new owned directory beneath build/')
    inherited = [key for key in os.environ if key != 'VK_SDK_PATH' and
                 key.startswith(('PSXRS_', 'NXGFX_', 'NXOS_', 'VK_'))]
    if inherited:
        parser.error('unexpected inherited runtime overrides: ' + ', '.join(inherited))
    assert sha(EXE) == HOST_HASH, 'fresh host does not match this grant'
    assert sha(PACKAGE / 'lift-image.exe') == IMAGE_HASH, 'package image changed'
    identity = json.loads(subprocess.check_output([str(EXE), 'identity'], text=True, timeout=10))
    ini = PACKAGE.with_name(PACKAGE.name + '.host') / 'psxrs.ini'
    legacy = PACKAGE.parent / 'psxrs.ini'
    original = settings(ini if ini.exists() else legacy)
    report = dict(grant=args.grant, executable=identity, package=str(PACKAGE),
                  image_sha256=IMAGE_HASH, manifest_sha256=sha(PACKAGE / 'manifest.json'),
                  ini_path=str(ini), ini_before=contents(ini), legacy_before=contents(legacy),
                  initial_settings=original, physical_input_verified=False)
    folder.mkdir(parents=True)
    user.SetProcessDpiAwarenessContext(-4)
    environment = dict(os.environ, PSXRS_GPU='1', PSXRS_RUN_DIR=str(folder))
    report['environment'] = {key: environment[key] for key in ('PSXRS_GPU', 'PSXRS_RUN_DIR')}
    report['gpu_selector'] = 'compiled PCI-sorted index1; PSXRS_GPU not consumed by this binary'
    job, process, run, watcher = Job(), None, None, None
    output = folder / 'player.out.txt'
    try:
        # The availability check is immediately before the only spawn; there is no retry loop.
        report['preflight'] = []
        def preflight(line):
            report['preflight'].append(line)
            print(line, flush=True)
        reason = play_gpu.start_check(preflight)
        if reason:
            raise RuntimeError(reason)
        with output.open('xb') as stream:
            process = subprocess.Popen([str(EXE), 'play', str(PACKAGE)], cwd=ROOT,
                                       env=environment, stdout=stream, stderr=subprocess.STDOUT)
        job.attach(process)
        report['pid'] = process.pid
        run = Run(process, folder, output)
        run.log('launched', pid=process.pid, executable=str(EXE), sha256=HOST_HASH)
        watcher = play_gpu.Watcher(process.pid, run.fail)
        watcher.start()
        def landed():
            rows, processes = play_gpu.look()
            done, why = play_gpu.landed(rows, processes, process.pid,
                                       output.read_text(encoding='utf-8', errors='replace'))
            if done and why:
                raise RuntimeError(why)
            if done:
                report['gpu_bus'] = play_gpu.BUS
                report['owned_pids'] = sorted(play_gpu.descendants(process.pid, processes))
                run.log('device-confirmed', bus=play_gpu.BUS, owned_pids=report['owned_pids'])
            return done
        run.wait(landed, 'actual bus04 device', seconds=30)
        matrix(run, ini)
        report['matrix'] = 'programmatic assertions passed; PNG review pending'
    except Exception as error:
        report['error'] = repr(error)
        if run:
            run.log('matrix-stopped', reason=str(error))
    finally:
        if run:
            # Restore only through the actual host, before normal close, and never after a fault.
            if not run.failure and process.poll() is None:
                try:
                    if settings(ini) != original:
                        run.command('cap %d' % original['fps_limit'])
                        run.command('fullscreen %d' % original['fullscreen'])
                except Exception as error:
                    report['restore_error'] = repr(error)
            try:
                report['run'] = run.finish()
            except Exception as error:
                report['cleanup_error'] = repr(error)
        if watcher:
            report['watcher_stop'] = watcher.stop()
        job.close()
        if process and process.poll() is None:
            process.wait(5)
        report['ini_after'] = contents(ini)
        report['settings_restored'] = settings(ini) == original
        report['legacy_unchanged'] = contents(legacy) == report['legacy_before']
        report['runtime_log'] = contents(ini.parent / 'lift-run.log')
        report['image_unchanged'] = sha(PACKAGE / 'lift-image.exe') == IMAGE_HASH
        report['manifest_unchanged'] = sha(PACKAGE / 'manifest.json') == report['manifest_sha256']
        processes = play_gpu.family()
        report['remaining_owned_pids'] = [pid for pid in report.get('owned_pids', [])
                                         if pid in processes]
        (folder / 'result.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
        print('RESULT ' + str(folder / 'result.json'), flush=True)
    outcome = report.get('run', {})
    return int(bool(report.get('error') or report.get('cleanup_error') or
                    report.get('restore_error') or report.get('watcher_stop') or
                    outcome.get('faults') or outcome.get('failure') or outcome.get('forced') or
                    outcome.get('exit_code', 0) != 0 or report.get('remaining_owned_pids') or
                    not all(report[key] for key in ('settings_restored', 'legacy_unchanged',
                                                   'image_unchanged', 'manifest_unchanged'))))


if __name__ == '__main__':
    raise SystemExit(main())
