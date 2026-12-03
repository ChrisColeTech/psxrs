"""A shell scenario run folder to nxrs-shaped report.md/report.json and contact sheets."""
import json
import re
from pathlib import Path

import play_events
import play_route
import play_sheet
import play_activity

SHEET_COLUMNS, SHEET_ROWS, CELL_WIDTH = 4, 3, 480


def places(folder):
    """The run folder, and a lift run's test-run folder inside it."""
    folder = Path(folder)
    return [folder] + ([folder / 'game'] if (folder / 'game').is_dir() else [])


def metrics(folder, window):
    rows, names = [], []
    for path in sorted(path for place in places(folder) for path in place.glob('metrics-*.csv')):
        for line in path.read_text(encoding='utf-8', errors='replace').splitlines():
            if line.startswith('#seconds'):
                names = line[1:].split(',')
            elif names and not line.startswith('#'):
                values = line.split(',')
                try:
                    rows.append(dict(zip(names, map(float, values))))
                except ValueError:
                    pass
    result = dict(seconds_recorded=len(rows), backend='shell',
                  game_reason='runtime not active', gpu_reason='runtime not active')
    if not rows:
        return result
    low, high = window or (0, 1e9)
    selected = [row for row in rows if low <= row['seconds'] <= high] or rows
    result.update(window=[low, high], frames=int(max(row['frames'] for row in rows)),
                  fps_mean=round(sum(row['fps'] for row in selected) / len(selected), 1),
                  memory_mb_start=selected[0]['private_mb'],
                  memory_mb_end=selected[-1]['private_mb'],
                  memory_mb_peak=max(row['private_mb'] for row in rows),
                  input_events=int(max(row['input_events'] for row in rows)),
                  captures=int(max(row['captures'] for row in rows)),
                  final_lifecycle=int(rows[-1]['lifecycle']))
    return result


def screenshots(folder):
    folder = Path(folder)
    times = {}
    steps = folder / 'steps.jsonl'
    if steps.exists():
        for line in steps.read_text(encoding='utf-8').splitlines():
            entry = json.loads(line)
            match = re.search(r'(?:capture|shot) (.+?\.png)', entry.get('ctl', ''))
            if match:
                times[Path(match.group(1)).name] = entry.get('t')
    paths = sorted(folder.glob('[0-9][0-9]-*.png'))
    paths += sorted((folder / 'game' / 'captures').glob('[0-9][0-9][0-9]-*.png'))
    return [(path, times.get(path.name)) for path in paths]


def spaced(shots, every):
    """At most one shot every `every` seconds (all of them for 0): decoding a full frame takes
    about 2 s, and a lift run takes hundreds."""
    if not every:
        return shots
    kept, last = [], None
    for path, seconds in shots:
        if seconds is not None and (last is None or seconds - last >= every):
            kept.append((path, seconds))
            last = seconds
    return kept


def sheets(folder, shots):
    folder = Path(folder)
    for old in folder.glob('sheet-*.png'):
        old.unlink(missing_ok=True)
    made, per_sheet = [], SHEET_COLUMNS * SHEET_ROWS
    for start in range(0, len(shots), per_sheet):
        output = folder / ('sheet-%d.png' % (start // per_sheet + 1))
        items = [(path, '%s @%ss' % (path.stem, '?' if seconds is None else round(seconds)))
                 for path, seconds in shots[start:start + per_sheet]]
        play_sheet.sheet(output, items, min(SHEET_COLUMNS, len(items)), CELL_WIDTH)
        made.append(output.name)
    return made


def anomalies(folder, window, shots):
    events, engine_shots = play_events.from_log(places(folder)[-1] / 'run.log')
    events += play_events.from_steps(Path(folder) / 'steps.jsonl')
    events.sort(key=lambda event: event[0])
    near = []
    for path, seconds in shots:
        event_time = engine_shots.get(path.name, (seconds, None))[0]
        if event_time is not None:
            near.append(dict(shot=path.name, t=event_time,
                             events=[dict(kind=kind, count=count, first=text)
                                     for kind, count, text in play_events.near(events, event_time)]))
    faults = sorted(path.relative_to(folder).as_posix()
                    for path in (Path(folder) / 'faults').glob('*.png')) \
        if (Path(folder) / 'faults').is_dir() else []
    return dict(kinds=play_events.summary(events, window), near_shots=near, captures=faults)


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
        'ACTIVATED', 'test_run_used', 'END:', 'PRESS', 'OPERATOR', 'NOT ON')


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
    route = play_route.check(folder, meta['scenario'], meta.get('checks', {}), [path for path, _ in shots])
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
    elif meta['backend'] == 'native':
        measured.update(backend='native', game_reason='headless native probe',
                        gpu_reason='graphics not connected', frames=None)
    report = dict(scenario=meta['scenario'], source=meta['source'], backend=meta['backend'], **result,
                  metrics=measured, route=route, off_route=off_route,
                  anomalies=anomalies(folder, meta.get('window'), shots),
                  screenshots=[path.name for path, _ in shots],
                  sheets=sheets(folder, spaced(shots, meta.get('sheet_every', 0))))
    if controlled:
        report.update(control_evidence=activity, active_progress=active_progress,
                      host_sha256=meta.get('host_sha256'), image_sha256=meta.get('image_sha256'))
    (folder / 'report.json').write_text(json.dumps(report, indent=1), encoding='utf-8')
    lines = ['# %s: %s%s' % (meta['scenario'], result['outcome'], ' - OFF-ROUTE' if off_route else ''), '',
             '- backend: `%s`' % meta['backend'], '- source: `%s`' % meta['source'],
             '- exit: %s' % result.get('exit_code'),
             '- ran %s s, steps %s/%s' % (result['seconds'], result['steps_done'], result['steps'])]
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
    lines += (said(folder) if lift else route_markdown(route)) + anomaly_markdown(report['anomalies'])
    if controlled:
        lines += play_activity.markdown(activity, active_progress)
    lines += ['', '## Screenshots'] + ['- sheet: `%s`' % name for name in report['sheets']]
    lines += ['- `%s`' % name for name in report['screenshots']]
    text = '\n'.join(lines) + '\n'
    (folder / 'report.md').write_text(text, encoding='utf-8')
    return text
