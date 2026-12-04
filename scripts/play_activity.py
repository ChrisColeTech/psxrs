"""Conservative observed-state intervals; issued inputs alone never verify activity/effects."""
import json
from pathlib import Path


class Activity:
    def __init__(self, maximum_gap=10, observation_only=False):
        self.maximum_gap = maximum_gap
        self.observation_only = observation_only
        self.observations, self.actions, self.intervals = [], [], []
        self.last = None
        self.game_over_at = None
        self.required = set()
        self.sustained = None  # play_tetris_play.Player's stats, when a sustained policy ran

    def observe(self, time, frame, observation, capture):
        row = dict(t=time, frame=frame, capture=str(capture), **observation)
        if self.observation_only:
            row['review_status'] = 'pending/manual-review'
            if row['state'] not in ('tutorial', 'game-over'):
                row['candidate_state'], row['state'] = row['state'], 'unknown'
        self.observations.append(row)
        if row['state'] == 'game-over' and self.game_over_at is None:
            self.game_over_at = time
        prior = self.last
        if (not self.observation_only and self.game_over_at is None and prior
                and prior['state'] == row['state'] == 'play'
                and 0 < time - prior['t'] <= self.maximum_gap and frame > prior['frame']):
            if self.intervals and self.intervals[-1][1] == prior['t']:
                self.intervals[-1][1] = time
            else:
                self.intervals.append([prior['t'], time])
        self.last = row
        return row

    def uncertain(self):
        self.last = None  # Never bridge a rejected control, unknown observation or failed capture.

    def result(self, reason):
        probes = [a for a in self.actions if a['kind'] != 'close']
        verified = {a['kind'].replace('sustain-', '') for a in probes if proven(a)}
        return dict(reason=reason, observations=self.observations, actions=self.actions,
                    mode='observation' if self.observation_only else 'strict',
                    active_interval_status='pending/manual-review' if self.observation_only else 'observed',
                    verified_active=[] if self.observation_only else self.intervals,
                    game_over_at=self.game_over_at, sustained=self.sustained,
                    sustained_verified=sustained_verified(self.sustained, self.observation_only),
                    input_response_verified=not self.observation_only and bool(probes) and self.required <= verified and all(
                        proven(a) for a in self.actions))

    def save(self, folder, reason):
        (Path(folder) / 'activity.json').write_text(
            json.dumps(self.result(reason), indent=1), encoding='utf-8')


def proven(action):
    """An action's verified response; a C2 attack in a sustained cycle is proved by its cycle
    (one hit or defeat per lock-on and three attacks; lead, swings miss)."""
    if action.get('navigation'):
        return True  # a move toward an enemy (no-target cycle) is not a claimed response
    return action.get('cycle_proved', action.get('observed')) is True


def sustained_verified(stats, observation_only=False):
    """A sustained policy ran its whole budget: pieces placed, every landing exact, no
    game-over. Never true for observation-only acquisition or when no policy ran."""
    done = stats.get('pieces', stats.get('actions', 0)) if stats else 0
    return bool(stats) and not observation_only and done > 0 and \
        stats.get('progressed', True) and stats.get('engaged', True) and \
        stats['mismatches'] == 0 and not stats['game_over'] and \
        stats['reason'] == 'sustained budget completed'


def load(folder):
    path = Path(folder) / 'activity.json'
    result = (json.loads(path.read_text(encoding='utf-8')) if path.is_file() else
              dict(reason='no observed control evidence', verified_active=[], actions=[],
                   observations=[], sustained_verified=False, input_response_verified=False))
    meta = Path(folder) / 'run.json'
    controlled = (json.loads(meta.read_text(encoding='utf-8')).get('controlled') or {}) if meta.is_file() else {}
    if result.get('mode') == 'observation' or controlled.get('mode') == 'observation':
        result.update(mode='observation', verified_active=[], input_response_verified=False,
                      sustained_verified=False, active_interval_status='pending/manual-review')
    return result


def inside(start, end, intervals):
    return end > start and any(a <= start and end <= b for a, b in intervals)


def progress(folder, low=None, high=None):
    """Only complete graphics rows inside positively observed active intervals. Reads only."""
    import play_progress
    activity = load(folder)
    intervals = [] if activity.get('mode') == 'observation' else activity['verified_active']
    rows, stamp, all_faults = [], 0, []
    path = Path(folder) / 'player.out.txt'
    if path.is_file():
        with path.open(encoding='utf-8', errors='replace') as stream:
            for number, line in enumerate(stream, 1):
                if found := play_progress.STAMP.match(line):
                    stamp = int(found[1]) / 1000
                if play_progress.fault(line):
                    all_faults.append(dict(line=number, text=line.rstrip()))
                if found := play_progress.GRAPHICS.search(line):
                    duration = int(found[5]) / 1000
                    if (inside(stamp - duration, stamp, intervals)
                            and (low is None or stamp-duration >= low)
                            and (high is None or stamp <= high)):
                        rows.append(dict(line=number, start=stamp-duration, end=stamp,
                                         flips=int(found[3]), seconds=duration))
    seconds = sum(row['seconds'] for row in rows)
    flips = sum(row['flips'] for row in rows)
    return dict(rows=rows, seconds=seconds, flips=flips,
                fps=flips/seconds if seconds else None, faults=all_faults,
                frame_source='guest graphics progress flips',
                accepted_presents='see report acceptance (front metrics frames shown)',
                ps5_submit_counters='counted in graphics submits (C3)',
                eligible_for_60fps=False)


def markdown(activity, measured):
    return ['', '## Controlled observations', '',
            '- Mode: %s; active interval status: %s' % (
                activity.get('mode', 'strict'), activity.get('active_interval_status', 'unknown')),
            '- Result: %s' % activity['reason'],
            '- Verified active intervals: %s' % activity['verified_active'],
            '- Game-over first observed: %s' % activity.get('game_over_at'),
            '- Observed input responses verified: %s' % activity['input_response_verified'],
            '- Whole active progress rows: %d; flips %d / %.3f s; FPS %s' % (
                len(measured['rows']), measured['flips'], measured['seconds'], measured['fps']),
            '- Sustained control verified: %s (%s); 60 fps: see acceptance fields; no '
            'fallback to whole-run/menu FPS' % (
                activity.get('sustained_verified'), activity.get('sustained')),
            '- Frame source: %s; accepted presents: %s; PS5 submit counters: %s' % (
                measured['frame_source'], measured['accepted_presents'],
                measured['ps5_submit_counters']),
            '- Full-log faults: %d' % len(measured['faults']),
            '', '| probe | command accepted | observed response | change / no-input baseline '
            '(min, margin) | before / after |', '|---|---|---|---|---|'] + [
                '| %s | %s | %s | %s | %s / %s |' % (
                    a['kind'], a.get('issued', False), a.get('observed', False),
                    against_baseline(a.get('measured')), a.get('before', ''), a.get('after', ''))
                for a in activity['actions']]


def against_baseline(found):
    """A C2 response beside its no-input baseline, or '-' for actions without one."""
    if not found:
        return '-'
    return '%s / %s (%s, %s)' % (found['change'], found['baseline'], found['min_change'],
                                 found['margin'])
