"""A shell scenario run folder to nxrs-shaped report.md/report.json and contact sheets."""
import json
from pathlib import Path

import play_events
import play_route
import play_acceptance
import play_activity
import play_close
from play_artifacts import metrics, places, screenshots, sheets, spaced
from play_result import runtime_faults
from play_preflight import sha256


def anomalies(folder, window, shots):
    events, engine_shots = play_events.from_log(places(folder)[-1] / 'run.log')
    events += play_events.from_steps(Path(folder) / 'steps.jsonl')
    events.sort(key=lambda event: event[0])
    near = []
    for path, seconds in shots:
        event_time = engine_shots.get(path.name, (seconds, None))[0]
        if event_time is not None:
            near.append(dict(shot=path.name, t=event_time,
                             events=[dict(kind=kind, count=count, first=text) for kind, count, text
                                     in play_events.near(events, event_time)]))
    faults = sorted(path.relative_to(folder).as_posix()
                    for path in (Path(folder) / 'faults').glob('*.png')) \
        if (Path(folder) / 'faults').is_dir() else []
    return dict(kinds=play_events.summary(events, window), near_shots=near, captures=faults,
                runtime_faults=runtime_faults(folder))


def route_markdown(route):
    lines = ['', '## Route checks', '', '| shot | should show | distance | verdict | reference |',
             '|---|---|---|---|---|']
    if not route:
        return lines + ['| - | no checks declared | - | n/a | - |']
    for result in route:
        verdict = ('n/a (%s)' % result['why'] if result['off'] is None
                   else '**OFF ROUTE**' if result['off'] else 'on route')
        lines.append('| `%s` | %s | %s | %s | %s |' %
                     (result['shot'], result['about'], play_route.describe(result), verdict,
                      result.get('ref', '-')))
    return lines


SAID = ('seen:', 'again:', 'dialog on', 'NO MORE', 'route is done', 'GAME STOPPED', 'GPU 1',
        'ACTIVATED', 'test_run_used', 'END:', 'PRESS', 'OPERATOR', 'NOT ON', 'RETRY')


def said(folder):
    """A lift run's route and run events, from what its driver said."""
    lines = ['', '## Route and run', '']
    steps = Path(folder) / 'steps.jsonl'
    entries = ([json.loads(line) for line in steps.read_text(encoding='utf-8').splitlines()]
               if steps.exists() else [])
    for entry in entries:
        if any(word in entry.get('say', '') for word in SAID):
            lines.append('- %.1f s: %s' % (entry['t'], entry['say'][:300]))
    return lines if len(lines) > 3 else lines + ['- nothing said']


def anomaly_markdown(anomaly):
    lines = ['', '## Anomaly timeline', '']
    lines += ['- Runtime fault `%s:%s`: %s' % (row['file'], row['line'], row['text'])
              for row in anomaly['runtime_faults']]
    if not anomaly['kinds']:
        lines.append('- none')
    else:
        lines += ['| kind | run | window | first s | last s | example |',
                  '|---|---|---|---|---|---|']
        for kind, value in anomaly['kinds'].items():
            lines.append('| %s | %d | %d | %.1f | %.1f | `%s` |' %
                         (kind, value['total'], value['in_window'], value['first'], value['last'],
                          value['example'].replace('|', '/')[:160]))
    lines += ['', '## Near each screenshot']
    for shot in anomaly['near_shots']:
        events = ', '.join('%s %s' % (event['kind'], event['count']) for event in shot['events'])
        lines.append('- `%s`: %s' % (shot['shot'], events or 'nothing'))
    lines += ['', '## Fault captures (--faults)',
              '- files: ' + (', '.join('`%s`' % path for path in anomaly['captures']) or 'none')]
    return lines


def write(folder):
    folder = Path(folder)
    meta = json.loads((folder / 'run.json').read_text(encoding='utf-8'))
    result = json.loads((folder / 'result.json').read_text(encoding='utf-8'))
    shots = screenshots(folder)
    route = play_route.check(folder, meta['scenario'], meta.get('checks', {}),
                             [path for path, _ in shots])
    off_route = [item['shot'] for item in route if item['off']]
    lift = meta['backend'] == 'lift'
    measured = metrics(folder, meta.get('window'))
    controlled = meta.get('controlled')
    activity = play_activity.load(folder) if controlled else None
    active_progress = play_activity.progress(folder) if controlled else None
    if controlled:
        measured.update(fps_mean=None, window=None, verified_active_fps=active_progress['fps'])
    if lift:
        measured.update(backend='lift', game_reason=None, gpu_reason=None)
        measured.update(diagnostic_fps_mean=measured.get('fps_mean'), fps_mean=None,
                        eligible_for_60fps=False)
        required = result.get('route_result') or {}
        if required.get('required') and required.get('verdict') != 'passed':
            measured['diagnostic_fps_mean'] = None
    elif meta['backend'] == 'native':
        measured.update(backend='native', game_reason='headless native probe',
                        gpu_reason='graphics not connected', frames=None)
    report = dict(scenario=meta['scenario'], source=meta['source'],
                  backend=meta['backend'], **result,
                  metrics=measured, route=route, off_route=off_route,
                  anomalies=anomalies(folder, meta.get('window'), shots),
                  screenshots=[path.relative_to(folder.resolve()).as_posix() for path, _ in shots],
                  sheets=[])
    report.update(purpose=meta.get('purpose', 'diagnostic'),
                  route_result=result.get('route_result'), references=meta.get('references', []),
                  checks=meta.get('checks', {}), eligible_for_60fps=False, run=meta)
    report['reference_changes'] = [row['path'] for row in meta.get('references', [])
                                   if not Path(row['path']).is_file()
                                   or sha256(row['path']) != row['sha256']]
    if any(item['off'] is not False for item in route) or report['anomalies']['runtime_faults']:
        report.update(outcome='failed', success=False)
    if controlled:
        report.update(control_evidence=activity, active_progress=active_progress,
                      host_sha256=meta.get('host_sha256'), image_sha256=meta.get('image_sha256'))
    if lift:
        report['acceptance'] = play_acceptance.build(
            folder, meta, result, activity, report['anomalies']['runtime_faults'])
        report['close_order'] = play_close.summary(folder)
    # Contact sheets are a separate, separately bounded step (`write_sheets`): decoding many
    # captures must never fail or delay the verdict (S1: 144 captures exceeded 60 s).
    report['sheets_status'] = 'pending'
    (folder / 'report.json').write_text(json.dumps(report, indent=1), encoding='utf-8')
    lines = ['# %s: %s%s' % (meta['scenario'], report['outcome'],
                            ' - OFF-ROUTE' if off_route else ''), '',
             '- backend: `%s`' % meta['backend'], '- source: `%s`' % meta['source'],
             '- exit: %s' % result.get('exit_code'),
             '- ran %s s, steps %s/%s' %
             (result['seconds'], result['steps_done'], result['steps'])]
    if lift:
        lines += ['- host SHA-256 `%s`; image SHA-256 `%s`, unchanged after: %s' % (
                      meta['host_sha256'], meta['image_sha256'], result.get('image_unchanged')),
                  '- error: %s; end: %s; closed: %s' % (result.get('step_error'),
                                                        result.get('ended'), result.get('closed')),
                  '- frames %s; fps mean %s over the window %s' % (
                      measured.get('frames'), measured.get('fps_mean'), meta.get('window'))]
    elif meta['backend'] == 'native':
        lines += ['- headless imports: %s; first flip: %s' % (
                      result.get('native_imports'), result.get('first_flip')),
                  '- stop: %s' % result.get('step_error'),
                  '- GPU counters: unavailable (graphics not connected)']
    else:
        lines.append('- runtime frames: 0 (runtime not active); '
                     'GPU counters: unavailable (runtime not active)')
    lines.append('- metrics rows: %s; input events: %s; captures: %s' %
                 (measured['seconds_recorded'], measured.get('input_events', 0),
                  measured.get('captures', 0)))
    lines += ['- Purpose: %s; performance eligible: false' % report['purpose'],
              '- Required route: %s' % result.get('route_result', 'not recorded')]
    lines += (said(folder) if lift else []) + route_markdown(route)
    lines += anomaly_markdown(report['anomalies'])
    if controlled:
        lines += play_activity.markdown(activity, active_progress)
    if lift:
        lines += play_acceptance.markdown(report['acceptance'])
        lines += play_close.markdown(report['close_order'])
    lines += ['', '## Screenshots'] + ['- `%s`' % name for name in report['screenshots']]
    text = '\n'.join(lines) + '\n'
    (folder / 'report.md').write_text(text, encoding='utf-8')
    return text


def write_sheets(folder):
    """The contact sheets for a written report; adds them to report.json and report.md."""
    folder = Path(folder)
    meta = json.loads((folder / 'run.json').read_text(encoding='utf-8'))
    made = sheets(folder, spaced(screenshots(folder), meta.get('sheet_every', 0)))
    path = folder / 'report.json'
    report = json.loads(path.read_text(encoding='utf-8'))
    report.update(sheets=made, sheets_status='complete')
    path.write_text(json.dumps(report, indent=1), encoding='utf-8')
    with (folder / 'report.md').open('a', encoding='utf-8') as stream:
        stream.write(''.join('- sheet: `%s`\n' % name for name in made))
    return made
