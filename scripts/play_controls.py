"""Bounded controlled probes through the existing pipe, gated by observable checkpoints."""
from pathlib import Path
import struct, zlib
import play_activity
import play_board
import play_observe
import play_sustain


class Inconclusive(Exception):
    pass


class Controller:
    def __init__(self, run, spec, observer=None):
        self.run, self.spec = run, spec
        mode = spec.get('mode', 'strict')
        if mode not in ('strict', 'observation') or (
                mode == 'observation' and spec['kind'] != 'neptunia'):
            raise ValueError('observation mode is a Neptunia evidence-acquisition variant only')
        self.observation_only = mode == 'observation'
        self.observer = observer or (play_observe.Neptunia(spec) if spec['kind'] == 'neptunia'
                                     else play_board)
        self.activity = play_activity.Activity(observation_only=self.observation_only)
        self.required = ({'move_left', 'move_right', 'camera', 'attack'}
                         if spec['kind'] == 'neptunia'
                         else {'lateral', 'rotation', 'landing'})

    def snapshot(self, name):
        self.run.check()
        if getattr(self.run, 'mute', False):
            raise Inconclusive('fresh status unavailable; no checkpoint/input')
        path, _ = self.run.capture(name)
        at = self.run.now()
        observation = self.observer.observe(path) if Path(path).is_file() else dict(
            state='unknown', reason='capture missing')
        row = self.activity.observe(at, self.run.frames, observation, path)
        self.run.note(observation=row)
        return row

    def await_state(self, state, seconds, name):
        end = self.run.now() + seconds
        while self.run.now() < end:
            row = self.snapshot(name)
            if row['state'] == state:
                return row
            if row['state'] == 'game-over':
                raise Inconclusive('game-over: active interval ended')
            self.run.wait(0.5)
        raise Inconclusive('required %s checkpoint not established' % state)

    def pulse(self, kind, names, hold, before):
        action = dict(kind=kind, command='press %s~%g' % (names, hold),
                      before=before['capture'], issued=False,
                      observed=None if self.observation_only else False,
                      review_status='pending/manual-review' if self.observation_only
                      else 'automatic')
        self.activity.actions.append(action)
        try:
            self.run.check()
            if getattr(self.run, 'mute', False):
                raise Inconclusive('fresh status unavailable; press withheld')
            action['requested_at'] = self.run.now()
            reply = self.run.control(action['command'])
            action['acknowledged_at'] = self.run.now()
            action['host_applied_at'] = None  # Current runtime reply has no application timestamp.
            action['reply'] = reply
            if not reply or not reply.startswith('pressed '):
                raise Inconclusive('missing/rejected press response: %r' % reply)
            action['issued'] = True
            self.run.wait(hold + 0.05)
        finally:
            # Even a lost reply may follow a delivered press. Release the exact buttons/axes.
            action['release_requested_at'] = self.run.now()
            reply = self.run.control('release ' + names)
            action['release_acknowledged_at'] = self.run.now()
            action['release_reply'] = reply
            self.run.note(control_probe=action.copy())
            if not reply or not reply.startswith('released '):
                self.activity.uncertain()
                raise Inconclusive('missing/rejected release response: %r' % reply)
        self.run.wait(0.5)
        return action

    def neptunia(self):
        before = self.await_state('tutorial', 75, 'controls-tutorial')
        self.run.wait(0.5)
        if self.snapshot('controls-tutorial-confirm')['state'] != 'tutorial':
            raise Inconclusive('tutorial checkpoint was not stable; no Circle sent')
        action = self.pulse('close', 'Circle', 0.3, before)
        gone = []
        after_close = []
        for _ in range(2):
            row = self.snapshot('controls-after-close')
            gone.append(row.get('overlay_gone') is True)
            after_close.append(row)
            self.run.wait(0.5)
        action.update(after=row['capture'], dismissal_guard_passed=all(gone),
                      observed=None if self.observation_only else all(gone))
        if not all(gone):
            raise Inconclusive('tutorial disappearance not verified; movement/attacks withheld')
        if self.observation_only:
            for row in after_close:
                self.world_frame(row)
        for kind, names, hold in [('move_left', 'LLeft', 0.8), ('move_right', 'LRight', 0.8),
                                  ('camera', 'RRight', 0.5), ('attack', 'Square', 0.3)]:
            before = self.snapshot('controls-before-' + kind)
            if self.observation_only:
                self.world_frame(before)
            elif not self.observer.ready(kind, before):
                raise Inconclusive('needs reviewed HUD and localized %s before/after references; '
                                   'no input' % kind)
            action = self.pulse(kind, names, hold, before)
            after = self.snapshot('controls-after-' + kind)
            if self.observation_only:
                action.update(after=after['capture'], observed=None,
                              response_note='command acknowledged; effect unverified')
                if kind == 'attack': action['enemy_progress_observed'] = None
                self.world_frame(after)
                continue
            action.update(after=after['capture'],
                          observed=self.observer.response(kind, before, after))
            if kind == 'attack':
                action['enemy_progress_observed'] = self.observer.response('enemy', before, after)
            if not action['observed']:
                raise Inconclusive('%s input issued, response not established' % kind)

    def world_frame(self, row):
        if row.get('overlay_gone') is not True or row.get('world_candidate') is not True:
            raise Inconclusive('observation probe stopped: overlay, blank/loading-only '
                               'or unavailable scene')

    def observe_after(self):
        if self.spec.get('sustain'):  # Bounded pulses; else no inputs (outer hard limit kept).
            return play_sustain.neptunia(self, float(self.spec['sustain']))
        end = self.run.now() + 20
        while self.run.now() < end:
            self.world_frame(self.snapshot('observation-post-probes'))
            self.run.wait(1)

    def tetris(self):
        for _ in range(3):  # Bounded manipulation probes, not a survival policy.
            for kind in ('lateral', 'rotation', 'landing'):
                before = self.await_state('play', 15, 'controls-before-' + kind)
                direction = -1
                if kind == 'lateral':
                    move = play_board.lateral(before)
                    if move is None:
                        raise Inconclusive('no verified clear lateral cell')
                    names, direction = move
                elif kind == 'rotation':
                    piece = set(map(tuple, before['piece']))
                    if play_board.normalized(piece) == play_board.rotated(piece):
                        continue  # O rotation has no visible board effect; never claim a pass.
                    names = 'Cross'
                else:
                    names = 'Up'
                action = self.pulse(kind, names, 0.15, before)
                after = self.await_state('play', 10, 'controls-after-' + kind)
                action.update(after=after['capture'],
                              observed=play_board.response(kind, before, after, direction))
                if not action['observed']:
                    raise Inconclusive('%s input issued, board response not established' % kind)

    def drive(self):
        reason = 'interrupted; no unobserved tail counted'
        try:
            if self.spec['kind'] == 'neptunia': self.neptunia()
            else: self.tetris()
            if self.observation_only:
                self.observe_after()
                reason = ('observation-only probes captured; effects and activity '
                          'pending/manual-review')
                return
            while True:
                row = self.snapshot('controls-watch')
                if row['state'] == 'game-over':
                    reason = 'game-over observed; active interval ended'
                    return
                if row['state'] != 'play':
                    raise Inconclusive('active state lost; unknown time excluded')
                self.run.wait(1)
        except Inconclusive as error:
            self.activity.uncertain()
            reason = 'inconclusive: ' + str(error)
            raise
        finally:
            self.activity.required = self.required
            self.activity.save(self.run.folder, reason)


def drive(run, spec):
    try:
        controller = Controller(run, spec)
    except (OSError, ValueError, KeyError, TypeError, IndexError,
            struct.error, zlib.error) as error:
        play_activity.Activity(observation_only=spec.get('mode') == 'observation').save(
            run.folder, 'inconclusive: observer configuration: %s' % error)
        raise Inconclusive(str(error)) from error
    controller.drive()
