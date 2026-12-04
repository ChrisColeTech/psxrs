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

import play_minimap
import play_png
from play_observe import distance, region

KINDS = dict(move_left='move', move_right='move', camera='camera', attack='attack',
             enemy='enemy')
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


class Combat:
    """The observer for strict combat: states and responses, from captures."""

    def __init__(self, checkpoints):
        self.hud, self.responses = checkpoints['hud'], checkpoints['responses']
        self.seen = {}  # capture path -> {response name: region samples}

    def observe(self, image, capture, overlay_gone):
        hud = {name: masked(region(image, box), held, keep) <= limit
               for name, (box, held, limit, keep) in self.hud.items()}
        self.seen[str(capture)] = {
            name: play_minimap.centroid(image, spec['centre'], spec['radius'])
            if spec.get('type') == 'minimap' else region(image, spec['region'])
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
        found = dict(kind=kind, region=name, min_change=float(spec['min_change']),
                     margin=float(spec['margin']), change=None, baseline=None, passed=False)
        rows = (base, before, after)
        if not all(row.get('state') == 'play' and str(row.get('capture')) in self.seen
                   for row in rows):
            return found
        change, baseline = self.change(name, before, after), self.change(name, base, before)
        if change is None or baseline is None:
            return dict(found, why='nothing to measure (no minimap dots)')
        found.update(change=round(change, 2), baseline=round(baseline, 2))
        found['passed'] = (found['change'] >= found['min_change'] and
                           found['change'] >= found['baseline'] + found['margin'])
        return found

    def response(self, kind, before, after):
        """Not without a baseline: strict combat measures through `measure`."""
        raise ValueError('combat responses need a no-input baseline (Combat.measure)')
