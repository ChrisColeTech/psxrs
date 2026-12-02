"""A lift scenario's screen route: each press waits for its screen, matched twice by
play_match.ps1, before it is sent. A screen that does not come stops the presses; the run goes on
watching. The scenario gives the screens, limits and references (`route`, `dialog`, `match`).
"""
import json
import re
import subprocess
from pathlib import Path

MATCHER = Path(__file__).resolve().parent / 'play_match.ps1'
FLAGS = getattr(subprocess, 'CREATE_NO_WINDOW', 0) | getattr(
    subprocess, 'BELOW_NORMAL_PRIORITY_CLASS', 0)
NEED = re.compile(r'\s*([A-Za-z]\w*)\s*(<=|>=)\s*(-?[\d.]+)\s*')
AGAIN_LIMIT = 20.0
DIALOG_LIMIT = 15.0
LOOK_EVERY = 1.5
PRESS_HOLD = '~1.2'


class Missing(Exception):
    """A screen did not come: no press is sent for it, and the presses stop."""


def config(match, references):
    """The scenario's match table with its references made full paths."""
    root = Path(references)
    return dict(screens={name: str(root / path) for name, path in match['screens'].items()},
                parts={name: dict(region=part['region'], refs=[str(root / ref)
                                                               for ref in part['refs']])
                       for name, part in match.get('parts', {}).items()},
                colours=dict(match.get('colours', {})))


def missing_references(match, references):
    table = config(match, references)
    paths = [*table['screens'].values(), *(ref for part in table['parts'].values()
                                           for ref in part['refs'])]
    return [path for path in paths if not Path(path).is_file()]


class Matcher:
    def __init__(self, table, command=None):
        self.process = subprocess.Popen(
            command or ['pwsh', '-NoProfile', '-File', str(MATCHER)], text=True,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, creationflags=FLAGS)
        self.process.stdin.write(json.dumps(table) + '\n')
        self.process.stdin.flush()
        if self.process.stdout.readline().strip() != 'ready':
            self.close()
            raise RuntimeError('the matcher did not start')

    def score(self, path, kind='frame'):
        """The scores of a capture, or {} for one that is not the title's frame."""
        self.process.stdin.write('%s %s\n' % (kind, path))
        self.process.stdin.flush()
        answer = self.process.stdout.readline().strip()
        if not answer or answer.startswith('error='):
            return {}
        return {key: float(value) for key, value in (part.split('=') for part in answer.split())}

    def close(self):
        if self.process.stdin and not self.process.stdin.closed:
            self.process.stdin.close()
        self.process.wait(20)
        self.process.stdout.close()


def need(text, scores):
    found = NEED.fullmatch(text)
    if not found:
        raise ValueError('bad need %r: "<score> <= <number>" or ">="' % text)
    name, sign, value = found.groups()
    return scores[name] <= float(value) if sign == '<=' else scores[name] >= float(value)


def meets(step, scores):
    return (bool(scores) and scores[step['screen']] <= step['limit']
            and all(need(text, scores) for text in step.get('need', [])))


def until(run, name, good, limit):
    """Captures `name` until `good` holds: (path, scores), or Missing without a press."""
    end, last = run.now() + limit, (None, {})
    while run.now() < end:
        run.check()
        last = run.capture(name)
        if last[1] and good(last[1]):
            return last
        run.wait(LOOK_EVERY)
    raise Missing('%s did not come in %d s: no press; last %s %s' % (name, limit, *last))


def seen(run, step):
    """The screen, then after its settle time the screen again, straight before the press."""
    name = step['screen']
    path, scores = until(run, name, lambda scores: meets(step, scores), step['wait'])
    run.say('%s seen: %s %s' % (name, path.name, scores[name]))
    run.wait(step.get('settle', 0))
    path, scores = until(run, name, lambda scores: meets(step, scores), AGAIN_LIMIT)
    named = [name, *(NEED.fullmatch(text).group(1) for text in step.get('need', []))]
    run.say('%s again: %s %s' % (name, path.name, {key: scores[key] for key in named}))


def skip(run, name, dialog):
    """Options opens the skip dialog on No; Left moves to Yes; Cross takes it. Each move waits
    for the dialog's box and buttons to match, with a margin over the other choice."""
    box, buttons, margin = dialog['box'], dialog['buttons'], dialog['margin']

    def on(choice, other):
        return lambda s: (s[choice + 'box'] <= box and s[choice] <= buttons
                          and s[other] - s[choice] >= margin)
    run.press('Options', name)
    path, scores = until(run, name + '-no', on('no', 'yes'), DIALOG_LIMIT)
    run.say('dialog on No: %s %s' % (path.name, scores))
    run.press('Left', name + ' dialog, No')
    path, scores = until(run, name + '-yes', on('yes', 'no'), DIALOG_LIMIT)
    run.say('dialog on Yes: %s %s' % (path.name, scores))
    run.press('Cross', name + ' dialog, Yes')


def drive(run, route, dialog):
    """Every route step in order. Missing stops the presses and is said; the run goes on."""
    try:
        for step in route:
            seen(run, step)
            if step['press'] == 'skip':
                skip(run, step['screen'], dialog)
            else:
                run.press(step['press'], step['screen'])
    except Missing as missing:
        run.say('NO MORE SCRIPTED PRESSES: %s' % missing)
        return False
    run.say('the route is done')
    return True
