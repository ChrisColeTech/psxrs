"""Strict Neptunia combat checkpoints (docs/11 C2) from a reviewed external manifest.

Combat state: the tutorial overlay is gone and every static HUD checkpoint (portrait panel,
objective line, minimap frame...) matches its reviewed reference within its limit. A response
to an action: inside the action's declared localized region, before and after differ by at
least the calibrated `min_change` AND by the calibrated `margin` more than the same region
changed over a matched no-input interval just before (the fight animates by itself), while
the HUD still matches (so a loading screen, menu or overlay cannot pass as a response).
Directional movement (minimap shift) is not checked: it needs its own calibration. Every
region, limit, minimum and margin comes from the manifest; with no manifest nothing is ready
and no input is sent.

Manifest (`neptunia-combat.json` beside the references; values below are a shape, not data):
{"reviewed": true, "hud": {"portrait": {"file": "combat/hud.png", "region": [x,y,w,h],
 "limit": 3}}, "responses": {"move": {"region": [...], "min_change": 12, "margin": 6},
 "camera": {...}, "attack": {...}, "enemy": {...}}}
`move` serves move_left and move_right; `enemy` (optional) is hit/HUD progression.
"""
import json
from pathlib import Path

import play_hpbar
import play_minimap
import play_png
from play_observe import distance, region

KINDS = dict(move_left='move', move_right='move', camera='camera', attack='attack',
             lock_on='attack', enemy='enemy')
HPBAR_KEYS = ('rows', 'shortest', 'full_width', 'chevron_below', 'chevron_pixels',
              'min_drop', 'margin')
REQUIRED = ('move', 'camera', 'attack')
MASK_PIXELS = 20  # fewest reference-bright pixels a masked HUD check may compare


def glyphs(held, bright, name):
    """The sample channels a HUD check compares: all of them, or with `mask` only the pixels
    whose every channel is at least `mask` in the reference (opaque text glyphs; the
    see-through panels behind them move with the world). C2 calibration: a whole-panel
    distance varied 12-59 in combat, the masked one at most 0.3."""
    if bright is None:
        return list(range(len(held)))
    pixels = [i for i in range(0, len(held), 3) if min(held[i:i + 3]) >= float(bright)]
    if len(pixels) < MASK_PIXELS:
        raise ValueError('HUD mask too sparse: %s (%d pixels)' % (name, len(pixels)))
    return [i + c for i in pixels for c in range(3)]


def masked(a, b, keep):
    return sum(abs(a[i] - b[i]) for i in keep) / len(keep)


def load(path):
    """The reviewed manifest's HUD references and response regions; ValueError when it is
    unreviewed or incomplete. None when there is no manifest (strict mode then withholds
    input, as before)."""
    path = Path(path)
    if not path.is_file():
        return None
    manifest = json.loads(path.read_text(encoding='utf-8'))
    if manifest.get('reviewed') is not True:
        raise ValueError('combat checkpoints require explicit visual review')
    hud = {}
    for name, check in manifest.get('hud', {}).items():
        limit = float(check['limit'])
        if not 0 < limit <= 8:
            raise ValueError('HUD limit must be 0 < limit <= 8: %s' % name)
        held = region(play_png.decode(path.parent / check['file']), check['region'])
        hud[name] = (check['region'], held, limit, glyphs(held, check.get('mask'), name))
    if not hud:
        raise ValueError('at least one reviewed HUD checkpoint is required')
    responses = manifest.get('responses', {})
    for name in REQUIRED:
        if name not in responses:
            raise ValueError('response region missing: %s' % name)
    for name, spec in responses.items():
        if spec.get('type') == 'hpbar':  # fractions of the bar, not pixel distances
            missing = [key for key in HPBAR_KEYS if key not in spec]
            if missing or not (0 < float(spec['min_drop']) <= 1 and
                               0 < float(spec['margin']) <= 1):
                raise ValueError('invalid HP bar check %s: %s' % (name, missing or 'limits'))
            continue
        if not float(spec['min_change']) > 8:
            raise ValueError('%s min_change must exceed 8 (twice a HUD limit)' % name)
        if not float(spec.get('margin', 0)) > 0:
            raise ValueError('%s needs a calibrated margin over its no-input baseline' % name)
        if spec.get('type') == 'minimap':
            if len(spec['centre']) != 2 or not 0 < float(spec['radius']) <= 400:
                raise ValueError('invalid minimap circle: %s' % name)
            continue
        left, top, width, height = spec['region']
        if not (0 <= left < left + width <= 1 and 0 <= top < top + height <= 1):
            raise ValueError('invalid response region: %s' % name)
    return dict(hud=hud, responses=responses)


def sample(image, spec):
    """What a response compares: minimap dots' centroid, the HP bar's fraction, or region
    samples."""
    if spec.get('type') == 'minimap':
        return play_minimap.centroid(image, spec['centre'], spec['radius'])
    if spec.get('type') == 'hpbar':
        return play_hpbar.fraction(image, spec)
    return region(image, spec['region'])


def bar(kind, base, before, after, spec, found):
    """C2 attack (lead): a hit is the locked bar's drop over the attack beating the drop over
    the no-input interval by `margin`; a lock-on is proved by the bar appearing. A bar that
    is gone after the attack is reported (`gone`), for the cycle's defeat check."""
    found.update(min_change=float(spec['min_drop']), margin=float(spec['margin']),
                 before_fraction=before, after_fraction=after)
    if kind == 'lock_on':
        return dict(found, change=after, passed=after is not None)
    if before is None or after is None or base is None:
        return dict(found, gone=before is not None and after is None,
                    why='the locked bar is not on screen in every frame')
    change, baseline = round(before - after, 3), round(base - before, 3)
    return dict(found, change=change, baseline=baseline,
                passed=change >= found['min_change'] and change >= baseline + found['margin'])


class Combat:
    """The observer for strict combat: states and responses, from captures."""

    def __init__(self, checkpoints):
        self.hud, self.responses = checkpoints['hud'], checkpoints['responses']
        self.seen = {}  # capture path -> {response name: region samples}

    def observe(self, image, capture, overlay_gone):
        hud = {name: masked(region(image, box), held, keep) <= limit
               for name, (box, held, limit, keep) in self.hud.items()}
        self.seen[str(capture)] = {name: sample(image, spec)
                                   for name, spec in self.responses.items()}
        play = overlay_gone and all(hud.values())
        return dict(state='play' if play else 'unknown', overlay_gone=overlay_gone, hud=hud,
                    reason='overlay gone and every reviewed HUD checkpoint matches' if play
                    else 'overlay or HUD checkpoint not matched')

    def ready(self, kind, row):
        return row.get('state') == 'play' and KINDS.get(kind) in self.responses \
            and str(row.get('capture')) in self.seen

    def change(self, name, first, second):
        a, b = self.seen[str(first['capture'])][name], self.seen[str(second['capture'])][name]
        if self.responses[name].get('type') == 'minimap':
            return play_minimap.shift(a, b)  # None: no enemy dots to measure against
        return distance(a, b)

    def measure(self, kind, base, before, after):
        """The response for `kind` against its no-input baseline: the region's change over the
        action (before → after) must reach `min_change` and exceed the change over a matched
        no-input interval just before it (base → before) by the calibrated `margin`; the fight
        animates by itself. None for an undeclared optional kind."""
        name = KINDS.get(kind)
        if name not in self.responses:
            return None
        spec = self.responses[name]
        found = dict(kind=kind, region=name, min_change=float(spec.get('min_change', 0)),
                     margin=float(spec['margin']), change=None, baseline=None, passed=False)
        rows = (base, before, after)
        if not all(row.get('state') == 'play' and str(row.get('capture')) in self.seen
                   for row in rows):
            return found
        if spec.get('type') == 'hpbar':
            base, before, after = (self.seen[str(row['capture'])][name] for row in rows)
            found = bar(kind, base, before, after, spec, found)
            if found.get('gone'):  # defeat signal: the minimap lost enemy dots too
                found['defeated'] = self.fewer_dots(before_row=rows[1], after_row=rows[2],
                                                    least=int(spec.get('defeat_dots', 1)))
            return found
        change, baseline = self.change(name, before, after), self.change(name, base, before)
        if change is None or baseline is None:
            return dict(found, why='nothing to measure (no minimap dots)')
        found.update(change=round(change, 2), baseline=round(baseline, 2))
        found['passed'] = (found['change'] >= found['min_change'] and
                           found['change'] >= found['baseline'] + found['margin'])
        return found

    def dots(self, row):
        """The minimap sample of an observed row (`play_minimap.centroid`), or None."""
        moves = [n for n, spec in self.responses.items() if spec.get('type') == 'minimap']
        seen = self.seen.get(str(row.get('capture')), {})
        return seen.get(moves[0]) if moves else None

    def fewer_dots(self, before_row, after_row, least):
        """The minimap shows at least `least` fewer enemy-dot samples after than before."""
        moves = [n for n, spec in self.responses.items() if spec.get('type') == 'minimap']
        if not moves:
            return False
        a, b = (self.seen[str(row['capture'])][moves[0]] for row in (before_row, after_row))
        return a is not None and (b is None or a[2] - b[2] >= least)

    def response(self, kind, before, after):
        """Not without a baseline: strict combat measures through `measure`."""
        raise ValueError('combat responses need a no-input baseline (Combat.measure)')
