"""C2 strict sustained combat (lead decisions, 2026-12-04): each cycle locks on and attacks
three times, then moves and turns the camera. Movement and camera are proved per press
(`play_combat`); attacks are proved per cycle, because swings miss: after a lock-on that shows
the target's HP bar, at least one of the three attacks must drop it by more than its no-input
interval did, or defeat it (bar gone and the minimap losing enemy dots). A lock-on without a
bar is a "no target" cycle: no attacks, a move toward the nearest minimap enemy instead
(`play_approach`). At most a third of the cycles may be no-target ("couldn't engage"). Over
the sample the locked HP must go down by `progress_drop` in all, or an enemy must be defeated.
"""
import play_approach
import play_sustain

LOCK = ('lock_on', 'L2', 0.3)
ATTACKS = (('attack', 'Square', 0.3),) * 3
PRESSES = (('move_left', 'LLeft', 0.8), ('camera', 'RRight', 0.4),
           ('move_right', 'LRight', 0.8), ('camera', 'RLeft', 0.4))
# Each action: the no-input interval and the pulse (hold + 0.55 each) plus three captures.
CYCLE_SECONDS = sum(2 * (hold + 0.55) + 1.5 for _, _, hold in (LOCK, *ATTACKS, *PRESSES))


class Ended(Exception):
    pass


def act(controller, stats, kind, names, hold):
    action = play_sustain.proved(controller, kind, names, hold, 'sustain-' + kind)
    if action is None:
        raise Ended('combat state ended before %s' % kind)
    stats['actions'] += 1
    return action


def attack_cycle(controller, stats):
    attacks = [act(controller, stats, *step) for step in ATTACKS]
    hits = [a for a in attacks if a['observed']]
    defeats = [a for a in attacks if (a['measured'] or {}).get('defeated')]
    proved = bool(hits or defeats)
    for action in attacks:
        action['cycle_proved'] = proved  # the attack gate is the cycle's
    stats['hp_drop'] = round(stats['hp_drop'] + sum(a['measured']['change'] for a in hits), 3)
    stats['defeats'] += len(defeats)
    if not proved:
        stats['cycle_failures'] += 1
        stats['mismatches'] += 1
        stats['failed'].append(dict(kind='attack cycle', before=attacks[0]['before']))


def run(controller, seconds):
    run_ = controller.run
    end = run_.now() + seconds
    combat = play_sustain.combat_of(controller)
    needed = float(combat.responses['attack'].get('progress_drop', 0.2))
    approach = play_approach.Approach()
    stats = dict(actions=0, cycles=0, mismatches=0, game_over=False, reason=None, failed=[],
                 hp_drop=0.0, defeats=0, cycle_failures=0, no_target=0, approaches=[],
                 progress_drop=needed, progressed=False, engaged=False)
    try:
        while run_.now() + CYCLE_SECONDS <= end:
            lock = act(controller, stats, *LOCK)
            if lock['observed']:
                attack_cycle(controller, stats)
            else:  # no target: recorded, not a failed response; go toward the nearest enemy
                lock.update(no_target=True, navigation=True)
                stats['no_target'] += 1
                stats['approaches'].append(approach.step(controller, combat))
            for kind, names, hold in PRESSES:
                action = act(controller, stats, kind, names, hold)
                if not action['observed']:
                    stats['mismatches'] += 1
                    stats['failed'].append(dict(kind=kind, before=action['before'],
                                                measured=action['measured']))
            stats['cycles'] += 1
        stats['reason'] = 'sustained budget completed'
        return stats
    except Ended as ended:
        stats['reason'] = str(ended)
        return stats
    finally:
        stats['progressed'] = stats['defeats'] > 0 or stats['hp_drop'] >= needed
        stats['engaged'] = stats['cycles'] > 0 and 3 * stats['no_target'] <= stats['cycles']
        if stats['cycles'] and not stats['engaged']:
            stats['failed'].append(dict(kind="couldn't engage", no_target=stats['no_target'],
                                        cycles=stats['cycles']))
        controller.activity.sustained = stats
        run_.note(sustained=stats)
