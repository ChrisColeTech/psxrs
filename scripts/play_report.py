"""A shell scenario run folder to nxrs-shaped report.md/report.json and contact sheets."""
import json
from pathlib import Path

import play_events
import play_acceptance
import play_close
from play_artifacts import metrics, places, screenshots, sheets, spaced
from play_result import runtime_faults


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


SAID = ('GAME STOPPED', 'card', 'activated', 'test_run_used', 'window', 'END:', 'OPERATOR',
        'NOT ON', 'retried', 'does not answer')


def said(folder):
    """A lift run's events, from what its driver said (window use is information only)."""
    lines = ['', '## Run', '']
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


def relocks(folder):
    """One witnessed sequence and the final counts, never inferred from capped samples."""
    path = folder / 'player.out.txt'
    lines = []
    if path.is_file():
        with path.open(encoding='utf-8', errors='replace') as stream:
            for line in stream:
                if ('lift image: F6 totals:' in line or
                        (not lines and 'lift image: mutex relock sequence (F6)' in line)):
                    lines.append(line.strip()[:400])
    return lines


def write(folder):
    folder = Path(folder)
    meta = json.loads((folder / 'run.json').read_text(encoding='utf-8'))
    result = json.loads((folder / 'result.json').read_text(encoding='utf-8'))
    shots = screenshots(folder)
    lift = meta['backend'] == 'lift'
    measured = metrics(folder, meta.get('window'))
    if lift:
        measured.update(backend='lift', game_reason=None, gpu_reason=None)
    elif meta['backend'] == 'native':
        measured.update(backend='native', game_reason='headless native probe',
                        gpu_reason='graphics not connected', frames=None)
    report = dict(scenario=meta['scenario'], source=meta['source'],
                  backend=meta['backend'], **result, metrics=measured,
                  anomalies=anomalies(folder, meta.get('window'), shots),
                  screenshots=[path.relative_to(folder.resolve()).as_posix() for path, _ in shots],
                  sheets=[])
    report.update(purpose=meta.get('purpose', 'play'), run=meta)
    if report['anomalies']['runtime_faults']:
        report.update(outcome='failed', success=False)
    if lift:
        # The fps comes from the frame rows; the pictures are for an agent to read.
        report['acceptance'] = play_acceptance.build(
            folder, meta, result, report['anomalies']['runtime_faults'])
        report['close_order'] = play_close.summary(folder)
        report['relocks'] = relocks(folder)
    # Contact sheets are a separate, separately bounded step (`write_sheets`): decoding many
    # captures must never fail or delay the verdict (S1: 144 captures exceeded 60 s).
    report['sheets_status'] = 'pending'
    (folder / 'report.json').write_text(json.dumps(report, indent=1), encoding='utf-8')
    lines = ['# %s: %s' % (meta['scenario'], report['outcome']), '',
             '- backend: `%s`' % meta['backend'], '- source: `%s`' % meta['source'],
             '- exit: %s' % result.get('exit_code'),
             '- ran %s s, steps %s/%s' %
             (result['seconds'], result['steps_done'], result['steps'])]
    if lift:
        lines += ['- ' + line for line in report['relocks']]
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
    lines += ['- Purpose: %s. The harness drives and takes pictures; read the sheets '
              '(it judges no picture).' % report['purpose']]
    lines += said(folder) if lift else []
    lines += anomaly_markdown(report['anomalies'])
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
