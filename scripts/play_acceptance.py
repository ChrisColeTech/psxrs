"""docs/09 §7.3 report labels and §7.4 per-frame/audio verdicts for a lift run (C3). Reads only
the run folder: frames.csv (per-flip rows), the progress lines, steps.jsonl, metrics and
captures. Nothing here can make a run eligible: a missing source is reported as missing.
"""
import json
import re
import struct
from pathlib import Path

import play_frames
import play_progress
import play_stalls

DRIFT_MS = 50.0
AUDIO = re.compile(r'lift progress audio device (\d+): (\d+) buffers, (\d+) underruns \((\d+) '
                   r'since open\), queue depth max (\d+) mean ([\d.]+), drift (unknown|[-\d.]+ ms)')
WATCH = re.compile(r'lift progress watch check: (\d+) (\w+) uses; .*?\(skipped (\d+);')
SUBMITS = re.compile(r'lift progress graphics: (\d+) submits(?: \((\d+) of them PS5)?')
SURVEY = re.compile(r'draw survey|not supported yet', re.I)
PRESENT_MODE = 'not logged by the host (gpu chooses MAILBOX, then IMMEDIATE, then FIFO)'


def dimensions(folder):
    """The most common capture size (the presented frame), from the PNG headers. Not the first
    capture: before the title's first frame a capture is the player's own window page."""
    sizes = {}
    for path in sorted(Path(folder).glob('game/captures/*.png')):
        with path.open('rb') as stream:
            head = stream.read(24)
        if head[:8] == b'\x89PNG\r\n\x1a\n' and head[12:16] == b'IHDR':
            size = struct.unpack('>II', head[16:24])
            sizes[size] = sizes.get(size, 0) + 1
    return list(max(sizes, key=sizes.get)) if sizes else None


def progress(folder, low, high):
    """Submits, cache-hit skipped reads, draw-survey lines and the last audio line of each
    device, from the progress rows stamped inside [low, high] (seconds of the progress clock)."""
    found = dict(submits=None, ps5_buffers=0, skipped_reads=None, survey_lines=0, audio={})
    path = Path(folder) / 'player.out.txt'
    if not path.is_file():
        return found
    stamp = 0
    with path.open(encoding='utf-8', errors='replace') as stream:
        for line in stream:
            if match := play_progress.STAMP.match(line):
                stamp = int(match[1])
            if SURVEY.search(line) and not line.startswith(play_progress.PREFIX):
                found['survey_lines'] += 1
            if not low * 1000 <= stamp <= high * 1000:
                continue
            if match := SUBMITS.match(line):
                found['submits'] = (found['submits'] or 0) + int(match[1])
                found['ps5_buffers'] += int(match[2] or 0)
            elif match := WATCH.match(line):
                found['skipped_reads'] = (found['skipped_reads'] or 0) + int(match[3])
            elif match := AUDIO.match(line):
                drift = None if match[7] == 'unknown' else float(match[7].split()[0])
                found['audio'][match[1]] = dict(t=stamp / 1000, underruns_total=int(match[4]),
                                                depth_max=int(match[5]), drift_ms=drift)
    return found


def audio_verdict(devices):
    """docs/09 §7.4 (lead, C3): 0 underruns since open and |drift| <= 50 ms at the window's
    end, for every device; None when no device line was recorded."""
    if not devices:
        return dict(verdict=None, why='no per-device audio line (needs PSXRS_LIFT_PROGRESS)')
    bad = [name for name, row in devices.items() if row['underruns_total'] != 0
           or row['drift_ms'] is None or abs(row['drift_ms']) > DRIFT_MS]
    return dict(verdict=not bad, failing_devices=bad, devices=devices)


def controls(folder, low, high):
    steps = Path(folder) / 'steps.jsonl'
    used = {}
    if steps.is_file():
        for line in steps.read_text(encoding='utf-8').splitlines():
            entry = json.loads(line)
            command = entry.get('ctl', '')
            if command.startswith('press ') and low <= entry.get('t', -1) <= high:
                name = command.split()[1].split('~')[0]
                used[name] = used.get(name, 0) + 1
    return used


def window_of(meta, activity):
    """The verified active intervals of a controlled run, else the scenario window (then
    labelled diagnostic)."""
    intervals = (activity or {}).get('verified_active') or []
    if intervals:
        return [list(pair) for pair in intervals], 'verified active'
    return [list(meta.get('window') or [0, meta.get('seconds', 0)])], 'diagnostic scenario window'


def build(folder, meta, result, activity=None, runtime_faults=()):
    folder = Path(folder)
    intervals, kind = window_of(meta, activity)
    low, high = intervals[0][0], intervals[-1][1]
    frames, stalls = None, None
    if (folder / 'frames.csv').is_file():
        try:
            frames = play_frames.measure(folder, intervals)
            stalls = play_stalls.table(folder, intervals)
        except (OSError, ValueError, KeyError) as error:
            frames = dict(error=str(error))
    counted = progress(folder, low, high)
    flips = (frames or {}).get('frames')
    presents = ((frames or {}).get('presents') or {}).get('shown')
    route = result.get('route_result') or {}
    return dict(
        backend=meta.get('backend'), device_bus=meta.get('gpu'), window=intervals,
        window_kind=kind, frame_source='host per-flip rows (PSXRS_LIFT_FRAMES)' if frames
        else 'no per-frame rows (front 1-s metrics only)', dimensions=dimensions(folder),
        present_mode=PRESENT_MODE, route_state='%s at %s' % (route.get('verdict'),
                                                            route.get('stage')),
        controls_used=controls(folder, low, high), guest_flips=flips, accepted_presents=presents,
        errors=len(runtime_faults), skipped_draws=counted['survey_lines'],
        cache_hit_skipped_reads=counted['skipped_reads'], submits=counted['submits'],
        ps5_command_buffers=counted['ps5_buffers'],
        cpu_load=(frames or {}).get('machine_load'),
        process_cpu_percent=((frames or {}).get('presents') or {}).get('process_cpu_percent'),
        per_frame={key: (frames or {}).get(key) for key in (
            'fps', 'median', 'p95', 'p99', 'most', 'long_share', 'stalls',
            'rolling_60s_min_fps', 'gate', 'error', 'away_from_captures')},
        audio=audio_verdict(counted['audio']), stalls_by_phase=stalls)


def markdown(acceptance):
    a = acceptance
    frame = a['per_frame']
    lines = ['', '## Acceptance fields (docs/09 §7.3-§7.4)', '',
             '- backend `%s`, device bus `%s`, frame source: %s' % (
                 a['backend'], a['device_bus'], a['frame_source']),
             '- window %s (%s); dimensions %s; present mode: %s' % (
                 a['window'], a['window_kind'], a['dimensions'], a['present_mode']),
             '- route %s; controls used %s' % (a['route_state'], a['controls_used'] or 'none'),
             '- guest flips %s, accepted presents %s; submits %s (PS5 command buffers %s)' % (
                 a['guest_flips'], a['accepted_presents'], a['submits'],
                 a['ps5_command_buffers']),
             '- errors %s; skipped draws %s; cache-hit skipped reads %s' % (
                 a['errors'], a['skipped_draws'], a['cache_hit_skipped_reads']),
             '- CPU load %s; player process %s%% of a core' % (
                 a['cpu_load'], a['process_cpu_percent']),
             '- per frame: fps %(fps)s, median %(median)s ms, p95 %(p95)s, p99 %(p99)s, '
             'max %(most)s, >33.34 ms %(long_share)s%%, stalls >100 ms %(stalls)s, '
             'slowest rolling 60 s %(rolling_60s_min_fps)s fps' % frame,
             '- per-frame gate: %s' % (frame['gate'] or frame.get('error') or 'no rows'),
             '- fps away from captures (no capture within 1 s): %s' % (
                 frame.get('away_from_captures'),),
             '- audio verdict: %s' % a['audio']]
    if a.get('stalls_by_phase') is not None:
        lines += play_stalls.markdown(a['stalls_by_phase'])
    return lines
