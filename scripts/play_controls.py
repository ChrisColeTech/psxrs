"""Bounded controlled probes through the existing pipe, gated by observable checkpoints."""
from pathlib import Path
import struct, zlib
import play_activity
import play_board
import play_observe
import play_sustain
import play_tetris
import play_tetris_play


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

    def fresh(self, why, tries=3):
        """A fresh status before any checkpoint or input; one slow reply (a long guest frame)
        is retried, a player that stays silent is still inconclusive."""
        for _ in range(tries):
            self.run.check()
            if not getattr(self.run, 'mute', False):
                return
        raise Inconclusive('fresh status unavailable; ' + why)

    def snapshot(self, name):
        self.fresh('no checkpoint/input')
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
            if row['state'] in ('game-over', 'complete'):
                raise Inconclusive('%s: active interval ended' % row['state'])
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
            self.fresh('press withheld')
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
            if not self.observation_only and play_sustain.combat_of(self):  # C2 baseline proof
                if kind == 'attack':
                    continue  # swings miss: attacks are proved per lock-on cycle (sustained)
                if not (play_sustain.proved(self, kind, names, hold, kind) or {}).get('observed'):
                    raise Inconclusive('%s not proved over its no-input baseline' % kind)
                continue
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
        if self.spec.get('sustain') and not self.observation_only:  # C2: proved cycles
            return play_sustain.strict(self, float(self.spec['sustain']))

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
        if self.spec.get('sustain'):  # docs/11 C1: state-aware placement for a bounded time
            return play_tetris_play.Player(self, Inconclusive).play(float(self.spec['sustain']))
        play_tetris.probes(self, Inconclusive)

    def drive(self):
        reason = 'interrupted; no unobserved tail counted'
        try:
            sustained = self.neptunia() if self.spec['kind'] == 'neptunia' else self.tetris()
            if sustained:  # A sustained policy ends its own sample (budget or game-over).
                reason = 'sustained: %s' % sustained['reason']
                return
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
