"""C2 strict sustained combat (lead decisions, 2026-12-04): each cycle locks on and attacks
three times, then moves and turns the camera. Movement and camera are proved per press
(`play_combat`); attacks are proved per cycle, because swings miss: the lock-on must show the
target's HP bar and at least one of the three attacks must drop it by more than its no-input
interval did, or defeat it (bar gone and the minimap losing enemy dots). Over the whole
sample the locked HP must go down by `progress_drop` in all, or an enemy must be defeated.
"""
import play_sustain

CYCLE = (('lock_on', 'L2', 0.3), ('attack', 'Square', 0.3), ('attack', 'Square', 0.3),
         ('attack', 'Square', 0.3), ('move_left', 'LLeft', 0.8), ('camera', 'RRight', 0.4),
         ('move_right', 'LRight', 0.8), ('camera', 'RLeft', 0.4))
# Each action: the no-input interval and the pulse (hold + 0.55 each) plus three captures.
CYCLE_SECONDS = sum(2 * (hold + 0.55) + 1.5 for _, _, hold in CYCLE)


def progressed(stats, needed):
    return stats['defeats'] > 0 or stats['hp_drop'] >= needed


def run(controller, seconds):
    run_ = controller.run
    end = run_.now() + seconds
    needed = float(play_sustain.combat_of(controller).responses['attack'].get(
        'progress_drop', 0.2))
    stats = dict(actions=0, cycles=0, mismatches=0, game_over=False, reason=None, failed=[],
                 hp_drop=0.0, defeats=0, cycle_failures=0, progress_drop=needed,
                 progressed=False)
    try:
        while run_.now() + CYCLE_SECONDS <= end:
            attacks = []
            for kind, names, hold in CYCLE:
                action = play_sustain.proved(controller, kind, names, hold, 'sustain-' + kind)
                if action is None:
                    stats['reason'] = 'combat state ended before %s' % kind
                    return stats
                stats['actions'] += 1
                if kind == 'attack':
                    attacks.append(action)
                elif not action['observed']:
                    stats['mismatches'] += 1
                    stats['failed'].append(dict(kind=kind, before=action['before'],
                                                measured=action['measured']))
                if kind == 'lock_on':
                    locked = action['observed']
            hits = [a for a in attacks if a['observed']]
            defeats = [a for a in attacks if (a['measured'] or {}).get('defeated')]
            proved = locked and bool(hits or defeats)
            for action in attacks:
                action['cycle_proved'] = proved  # the attack gate is the cycle's
            stats['hp_drop'] = round(stats['hp_drop'] + sum(a['measured']['change']
                                                            for a in hits), 3)
            stats['defeats'] += len(defeats)
            if not proved:
                stats['cycle_failures'] += 1
                stats['mismatches'] += 1
                stats['failed'].append(dict(kind='attack cycle', locked=locked,
                                            before=attacks[0]['before']))
            stats['cycles'] += 1
        stats['reason'] = 'sustained budget completed'
        return stats
    finally:
        stats['progressed'] = progressed(stats, needed)
        controller.activity.sustained = stats
        run_.note(sustained=stats)
