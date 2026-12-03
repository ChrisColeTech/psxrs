"""Metric windows, metadata-backed capture discovery and contact sheets."""
import json
import re
from pathlib import Path

import play_sheet


def places(folder):
    folder = Path(folder)
    return [folder] + ([folder / 'game'] if (folder / 'game').is_dir() else [])


def metrics(folder, window):
    rows, names = [], []
    for path in sorted(path for place in places(folder) for path in place.glob('metrics-*.csv')):
        for line in path.read_text(encoding='utf-8', errors='replace').splitlines():
            if line.startswith('#seconds'):
                names = line[1:].split(',')
            elif names and not line.startswith('#'):
                try:
                    rows.append(dict(zip(names, map(float, line.split(',')))))
                except ValueError:
                    pass
    low, high = window or (0, 1e9)
    selected = [row for row in rows if low <= row['seconds'] <= high]
    result = dict(seconds_recorded=len(rows), backend='shell', fps_mean=None,
                  window=[low, high], selected_rows=len(selected), eligible_for_60fps=False,
                  game_reason='runtime not active', gpu_reason='runtime not active')
    if not rows:
        return result
    result.update(frames=int(max(row['frames'] for row in rows)),
                  memory_mb_peak=max(row['private_mb'] for row in rows),
                  input_events=int(max(row['input_events'] for row in rows)),
                  captures=int(max(row['captures'] for row in rows)),
                  final_lifecycle=int(rows[-1]['lifecycle']))
    if selected:
        result.update(fps_mean=round(sum(row['fps'] for row in selected) / len(selected), 1),
                      memory_mb_start=selected[0]['private_mb'],
                      memory_mb_end=selected[-1]['private_mb'])
    return result


def screenshots(folder):
    folder = Path(folder).resolve()
    times = {}
    steps = folder / 'steps.jsonl'
    if steps.exists():
        for line in steps.read_text(encoding='utf-8').splitlines():
            entry = json.loads(line)
            if entry.get('capture'):
                path = (folder / entry['capture']).resolve()
                if not path.is_relative_to(folder):
                    raise ValueError('capture metadata escapes run folder')
                times[path] = entry.get('t')
            elif match := re.search(r'(?:capture|shot) (.+?\.png)', entry.get('ctl', '')):
                path = Path(match[1].replace('\\', '/'))
                if not path.is_absolute():
                    path = folder / ('game' if (folder / 'game').is_dir() else '') / path
                path = path.resolve()
                if path.is_relative_to(folder):
                    times[path] = entry.get('t')
    # Legacy runs lack explicit capture metadata. Match any digit width, only owned locations.
    paths = {path.resolve() for base in (folder, folder / 'game' / 'captures')
             for path in base.glob('*.png') if re.match(r'^\d+-', path.name)}
    paths.update(path for path in times if path.is_file())
    return [(path, times.get(path)) for path in sorted(paths)]


def spaced(shots, every):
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
    made, per_sheet = [], 12
    for start in range(0, len(shots), per_sheet):
        output = folder / ('sheet-%d.png' % (start // per_sheet + 1))
        items = [(path, '%s @%ss' % (path.stem, '?' if seconds is None else round(seconds)))
                 for path, seconds in shots[start:start + per_sheet]]
        play_sheet.sheet(output, items, min(4, len(items)), 480)
        made.append(output.name)
    return made
