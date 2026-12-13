"""Failure-safe final verdicts, runtime faults and killable report generation."""
import json
import multiprocessing
import contextlib
from pathlib import Path

import play_progress

REPORT_SECONDS = 60.0
SHEET_SECONDS = 120.0  # Contact sheets only; the verdict never waits for them.


def runtime_faults(folder):
    rows = []
    for name in ('player.out.txt', 'run.log', 'game/run.log', 'game/lift-run.log'):
        path = Path(folder) / name
        if not path.is_file():
            continue
        with path.open(encoding='utf-8', errors='replace') as stream:
            for number, line in enumerate(stream, 1):
                if 'unavailable: runtime is not active in shell backend' in line:
                    continue
                if play_progress.fault(line):
                    rows.append(dict(file=name, line=number, text=line.rstrip()[:1000]))
    return rows


def save(folder, name, value):
    path = Path(folder) / name
    stage = path.with_suffix(path.suffix + '.tmp')
    stage.write_text(json.dumps(value, indent=1), encoding='utf-8')
    stage.replace(path)


def report_worker(folder, part='report'):
    import play_report
    try:
        (play_report.write if part == 'report' else play_report.write_sheets)(folder)
    except BaseException as error:
        (Path(folder) / 'report-error.txt').write_text(repr(error), encoding='utf-8')
        raise


def sheets(folder, timeout=SHEET_SECONDS):
    """Contact sheets after the verdict: a failure or timeout is recorded, never a verdict."""
    try:
        render(folder, timeout, 'sheets')
        return 'complete'
    except BaseException as error:
        return 'failed: %s' % error


def render(folder, timeout=REPORT_SECONDS, part='report'):
    process = multiprocessing.get_context('spawn').Process(target=report_worker,
                                                           args=(folder, part))
    process.start()
    try:
        process.join(timeout)
        if process.is_alive():
            raise TimeoutError('report exceeded %.1f seconds' % timeout)
        if process.exitcode != 0:
            path = Path(folder) / 'report-error.txt'
            raise RuntimeError(path.read_text(encoding='utf-8') if path.exists()
                               else 'report worker exit %s' % process.exitcode)
    finally:
        if process.is_alive():
            process.kill()
            process.join(2)
        if not process.is_alive():
            process.close()


def finish(folder, result):
    """Write failure by default first; report failure can never leave a successful result."""
    result.update(success=False, outcome='failed', report_status='pending',
                  eligible_for_60fps=False)
    save(folder, 'result.json', result)
    # A run passes on no crash, no hang and its steps done; its fps is in the frame rows and its
    # pictures are for an agent to read (owner, 2026-12-04): no picture decides a run.
    reasons = []
    if result.get('step_error'):
        reasons.append(result['step_error'])
    if result.get('exit_code') != 0:
        reasons.append('player exit is not zero')
    if result.get('steps_done', 0) < result.get('steps', 0):
        reasons.append('required steps incomplete')
    if result.get('image_unchanged') is False:
        reasons.append('package image changed')
    if result.get('cleanup_errors'):
        reasons.extend(result['cleanup_errors'])
    result.update(success=False, outcome='failed', report_status='pending',
                  runtime_faults=None, failure_reasons=reasons, eligible_for_60fps=False)
    save(folder, 'result.json', result)
    try:
        render(folder)
        report = json.loads((Path(folder) / 'report.json').read_text(encoding='utf-8'))
        result['runtime_faults'] = report['anomalies']['runtime_faults']
        if result['runtime_faults']:
            reasons.append('runtime faults in final logs')
        complete = 'discovery only' if result.get('cache_discovery') else 'completed'
        result.update(report_status='complete', success=not reasons,
                      outcome='failed' if reasons else complete)
        report.update(result)
        save(folder, 'report.json', report)
        # The initially conservative heading is replaced only after the worker completed.
        path = Path(folder) / 'report.md'
        text = path.read_text(encoding='utf-8')
        heading, separator, body = text.partition('\n')
        heading = heading.replace(': failed', ': ' + result['outcome'], 1)
        path.write_text(heading + separator + body + '\n- Final verdict: %s\n' %
                        result['outcome'], encoding='utf-8')
        result['sheets_status'] = sheets(folder)
    except BaseException as error:
        reasons.append('report failure: %s' % error)
        result.update(report_status='failed', success=False, outcome='failed')
        with contextlib.suppress(Exception):
            path = Path(folder) / 'report.json'
            partial = json.loads(path.read_text(encoding='utf-8')) if path.exists() else {}
            result['runtime_faults'] = partial.get('anomalies', {}).get('runtime_faults')
            partial.update(result, report_error=str(error))
            save(folder, 'report.json', partial)
            (Path(folder) / 'report.md').write_text(
                '# Failed report\n\n%s\n\nRuntime faults: %s\n\n'
                'See result.json and original logs.\n'
                % (error, result['runtime_faults']),
                encoding='utf-8')
    save(folder, 'result.json', result)
    return result['success']


def exit_code(folder):
    try:
        result = json.loads((Path(folder) / 'result.json').read_text(encoding='utf-8'))
        return 0 if result.get('success') is True else 1
    except (OSError, ValueError):
        return 1
