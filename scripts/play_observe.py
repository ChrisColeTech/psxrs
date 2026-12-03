"""Region checkpoints for Neptunia. No arbitrary whole-frame change is an input response."""
import json
import struct
import zlib
from pathlib import Path
import play_png

HEADER = (0.21, 0.168, 0.58, 0.13)
FOOTER = (0.45, 0.75, 0.49, 0.12)
PAGE = (0.48, 0.755, 0.04, 0.04)  # Tight 1/5 label; a broad footer can hide a changed digit.
TUTORIAL_REGIONS = (HEADER, FOOTER, PAGE)


def region(image, box):
    width, height, channels, rows = image
    if (width, height) != (1920, 1080):
        raise ValueError('expected presented frame')
    left, top, w, h = box
    if not (0 <= left < left+w <= 1 and 0 <= top < top+h <= 1):
        raise ValueError('invalid checkpoint region')
    return [rows[int((top+(y+.5)*h/24)*height)][
        int((left+(x+.5)*w/48)*width)*channels+c]
        for y in range(24) for x in range(48) for c in range(3)]


def distance(a, b):
    return sum(abs(x-y) for x, y in zip(a, b))/len(a)


class Neptunia:
    def __init__(self, spec):
        reference = play_png.decode(spec['tutorial_reference'])
        if not reference:
            raise ValueError('missing readable tutorial reference')
        self.tutorial = [region(reference, box) for box in TUTORIAL_REGIONS]
        self.checks = {}
        path = Path(spec['response_references'])
        if path.is_file():
            manifest = json.loads(path.read_text(encoding='utf-8'))
            if manifest.get('reviewed') is not True:
                raise ValueError('response references require explicit visual review')
            for name, check in manifest['checks'].items():
                pixels = play_png.decode(path.parent / check['file'])
                limit = float(check['limit'])
                if not 0 < limit <= 8:
                    raise ValueError('checkpoint limit must be 0 < limit <= 8')
                self.checks[name] = (check['region'], region(pixels, check['region']), limit)
            for name in ('move_left', 'move_right', 'camera', 'attack', 'enemy'):
                before, after = (self.checks.get(name+suffix) for suffix in ('_before', '_after'))
                if before and after and (before[0] != after[0] or distance(before[1], after[1]) <=
                                         2*max(before[2], after[2])):
                    raise ValueError('%s endpoints must be distinct in the same localized ROI' % name)

    def observe(self, path):
        try:
            image = play_png.decode(path)
            scores = [distance(region(image, box), held)
                      for box, held in zip(TUTORIAL_REGIONS, self.tutorial)]
            if all(score <= 4 for score in scores):
                return dict(state='tutorial', reason='Basic Controls header/footer/page match', scores=scores)
            gone = all(score >= 15 for score in scores)
            checks = {name: distance(region(image, box), held) <= limit
                      for name, (box, held, limit) in self.checks.items()}
            return dict(state='play' if gone and checks.get('hud') else 'unknown',
                        overlay_gone=gone, checks=checks, scores=scores,
                        reason='reviewed HUD' if gone and checks.get('hud') else
                        'overlay/HUD not established; needs reviewed post-close checkpoints')
        except (OSError, ValueError, TypeError, IndexError, struct.error, zlib.error):
            return dict(state='unknown', reason='unreadable checkpoint')

    def ready(self, kind, observation):
        return observation.get('state') == 'play' and observation.get('checks', {}).get(kind+'_before', False)

    def response(self, kind, before, after):
        return (self.ready(kind, before) and after.get('state') == 'play'
                and after.get('checks', {}).get(kind+'_after', False)
                and not after.get('checks', {}).get(kind+'_before', False))
