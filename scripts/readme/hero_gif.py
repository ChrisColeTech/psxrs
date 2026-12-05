"""Composes the README hero GIF (docs/images/readme/hero.gif) from the README-GIF wave's captures
(docs/waves/README-GIF.md), all real: the psxrs launcher's own frames (`psxrs.exe --record`,
1024x631) and the retained frames of Tetris Forever and Neptunia (`game-shot` over their control
pipes), each with a unix time per frame. nxrs's design (its scripts/readme/hero_gif.py): beats map
output seconds onto capture times, so builds are sped up and holds are cheap; every click is
emphasised by a 1.8x magnifier that grows out of the control and shrinks back, a ring in the
launcher's accent on the control and a pointer that glides in and pulses at the exact point. Hard
cuts, no captions, one palette, loops.

    py scripts/readme/hero_gif.py <capture dir> [--out GIF] [--fps 12] [--sheet PNG]

<capture dir> is build/README-GIF: the SOURCES folders (NNNNN.png and
frames.times: "NNNNN<TAB>unix time" lines). Needs Pillow and ffmpeg (FFMPEG,
C:\\ffmpeg\\bin\\ffmpeg.exe or on PATH). Game frames are letterboxed into the launcher's shape:
the session's screen allowed no 16:9 launcher window (docs/waves/README-GIF.md).
"""
import argparse
import bisect
import math
import os
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

FF = os.environ.get('FFMPEG') or (
    r'C:\ffmpeg\bin\ffmpeg.exe' if Path(r'C:\ffmpeg\bin\ffmpeg.exe').exists() else 'ffmpeg')
SW, SH = 1024, 631         # the launcher's frames: the space every rectangle below is in
W, H = 960, 592            # output: the launcher's shape at 960 wide
K = W / SW                 # launcher pixels -> output pixels
ACCENT = (0x6F, 0xA8, 0xFF)  # the launcher's accent (Blue, dark mode)
Z = 1.8                    # magnification
LW, LH = 480, 296          # the magnifier's full size in the output
M = 0.45                   # the magnifier's grow / shrink time
B = 1796437000.0           # the captures' unix-time base (2026-12-04); keys are seconds after it
# The launcher of the first take (both builds, both Play clicks) and the games' frames of the
# takes that reached play (docs/waves/README-GIF.md: the games' first runs did not).
SOURCES = {'L': 'raw/launcher', 'T': 'raw2/tetris', 'N': 'raw3/neptunia'}

# Controls in the launcher's frames, from raw/events.jsonl (UI Automation rectangles). A card's
# primary button is Build, then Cancel build, then Play, at one place.
BUTTON_T = (214, 280, 357, 310)  # Tetris Forever's card
BUTTON_N = (14, 280, 157, 310)   # Neptunia x SENRAN KAGURA: Ninja Wars's card

# Beats: src, len (s), map [(beat s, capture s - B)] (a hold where two keys share a capture time),
# lens [(open, close, rect it centres on)], rings [(on, off, rect)], clicks [(s, rect)],
# q (capture time stepped to q frames a second: cheap holds of moving video).
BEATS = [
    # the library; Tetris Forever's Build (the card turns to Cancel build ~5 s later: cut)
    dict(src='L', len=3.8, map=[(0, 9.0), (2.5, 14.4), (2.6, 19.8), (3.8, 21.5)],
         lens=[(0.7, 3.6, BUTTON_T)], rings=[(1.1, 2.9, BUTTON_T)], clicks=[(2.45, BUTTON_T)]),
    # the build, sped up (~87x), to "Build complete"
    dict(src='L', len=3.0, map=[(0, 21.5), (2.4, 231.0), (3.0, 233.0)], q=6),
    # Play
    dict(src='L', len=3.0, map=[(0, 233.0), (2.1, 237.3), (2.2, 244.8), (3.0, 245.0)],
         lens=[(0.3, 2.9, BUTTON_T)], rings=[(0.7, 2.5, BUTTON_T)], clicks=[(1.9, BUTTON_T)]),
    # Tetris Forever: the title, the menus to Modern Marathon (sped up)
    dict(src='T', len=3.2, map=[(0, 1340.0), (0.8, 1356.0), (1.6, 1366.0), (2.4, 1380.0),
                                (3.2, 1408.0)], q=6),
    # pieces falling, shifted, rotated, dropped (2.5x)
    dict(src='T', len=5.0, map=[(0, 1416.0), (5.0, 1428.5)], q=6),
    # back in the library; Neptunia's Build
    dict(src='L', len=3.8, map=[(0, 445.5), (2.5, 447.0), (2.6, 452.0), (3.8, 454.0)],
         lens=[(0.7, 3.6, BUTTON_N)], rings=[(1.1, 2.9, BUTTON_N)], clicks=[(2.45, BUTTON_N)]),
    # the build, sped up (~60x)
    dict(src='L', len=3.0, map=[(0, 454.0), (2.4, 600.8), (3.0, 602.5)], q=6),
    # Play
    dict(src='L', len=3.0, map=[(0, 602.5), (2.1, 606.1), (2.2, 608.7), (3.0, 609.0)],
         lens=[(0.3, 2.9, BUTTON_N)], rings=[(0.7, 2.5, BUTTON_N)], clicks=[(1.9, BUTTON_N)]),
    # Neptunia: the title, the story, the transformation card, the mission (sped up)
    dict(src='N', len=3.2, map=[(0, 1830.0), (0.8, 1830.0), (0.81, 1900.0), (1.6, 1900.0),
                                (1.61, 1995.0), (2.4, 1995.0), (2.41, 2030.0), (3.2, 2030.0)],
         q=4),
    # Purple Heart in combat: slashes, a dash, a throw (1.5x)
    dict(src='N', len=5.0, map=[(0, 2043.0), (5.0, 2050.5)], q=6),
]


def mid(r):
    return ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)


def ease(x):  # cubic in-out
    x = min(1.0, max(0.0, x))
    return 4 * x ** 3 if x < 0.5 else 1 - (-2 * x + 2) ** 3 / 2


def lerp_keys(keys, t):
    """The capture time at beat time t, linear between keys, held outside them."""
    if t <= keys[0][0]:
        return keys[0][1]
    for (t0, a), (t1, b) in zip(keys, keys[1:]):
        if t <= t1:
            return a + (b - a) * ((t - t0) / (t1 - t0) if t1 > t0 else 1.0)
    return keys[-1][1]


def fit(size, box=(W, H)):
    """(x, y, w, h) of a picture of `size` fitted into `box`, centred, its shape kept."""
    (sw, sh), (bw, bh) = size, box
    scale = min(bw / sw, bh / sh)
    w, h = max(1, round(sw * scale)), max(1, round(sh * scale))
    return (bw - w) // 2, (bh - h) // 2, w, h


class Source:
    """Frames with times (frames.times); `at` gives the newest frame at or before a time."""

    def __init__(self, folder):
        pairs = []
        for line in (Path(folder) / 'frames.times').read_text().splitlines():
            if line.strip() and not line.startswith('#'):
                name, t = line.split('\t')
                pairs.append((float(t), Path(folder) / ('%s.png' % name)))
        pairs.sort()
        self.ts = [p[0] for p in pairs]
        self.files = [p[1] for p in pairs]
        self.cache = {}

    def index(self, t):
        return max(0, bisect.bisect_right(self.ts, t) - 1)

    def at(self, t):
        f = self.files[self.index(t)]
        if f not in self.cache:
            if len(self.cache) > 8:
                self.cache.clear()
            self.cache[f] = Image.open(f).convert('RGB')
        return self.cache[f]


def letterbox(im):
    """A game frame in the output's shape, black above and below."""
    x, y, w, h = fit(im.size)
    out = Image.new('RGB', (W, H))
    out.paste(im.resize((w, h), Image.LANCZOS), (x, y))
    return out


def lens_geometry(rect, g):
    """Capture region (launcher pixels) and its output rectangle at grow factor g (0 = in place,
    1 = full size)."""
    cx, cy = mid(rect)
    rw, rh = LW / (Z * K), LH / (Z * K)
    x0 = min(max(cx - rw / 2, 0), SW - rw)
    y0 = min(max(cy - rh / 2, 0), SH - rh)
    nat = (x0 * K, y0 * K, rw * K, rh * K)
    m = 10
    fx = min(max((x0 + rw / 2) * K - LW / 2, m), W - m - LW)
    fy = min(max((y0 + rh / 2) * K - LH / 2, m), H - m - LH)
    out = tuple(a + (b - a) * g for a, b in zip(nat, (fx, fy, LW, LH)))
    return (x0, y0, rw, rh), out


def cursor_poly(x, y, s):
    pts = [(0, 0), (0, 17), (4.5, 13), (7.5, 20), (10.5, 18.8), (7.6, 12.2), (13, 12.2)]
    return [(x + px * s, y + py * s) for px, py in pts]


def magnify(fr, im, t, beat, ov, S):
    """Draws the open magnifier; returns the frame and the capture -> output map inside it."""
    tf = lambda p: (p[0] * K, p[1] * K)
    for on, off, rect in beat.get('lens', []):
        g = ease(min((t - on) / M, (off - t) / M)) if on <= t <= off else 0
        if g <= 0:
            continue
        (sx, sy, sw, sh), (ox, oy, ow, oh) = lens_geometry(rect, g)
        mag = im.resize((round(ow), round(oh)), Image.LANCZOS, box=(sx, sy, sx + sw, sy + sh))
        shadow = Image.new('RGBA', ov.size, (0, 0, 0, 0))
        ImageDraw.Draw(shadow).rounded_rectangle(
            ((ox - 4) * S, (oy + 2) * S, (ox + ow + 4) * S, (oy + oh + 8) * S), radius=16,
            fill=(0, 0, 0, int(150 * g)))
        fr = Image.alpha_composite(
            fr.convert('RGBA'), shadow.filter(ImageFilter.GaussianBlur(12)).resize((W, H)))
        fr = fr.convert('RGB')
        fr.paste(mag, (round(ox), round(oy)))
        ImageDraw.Draw(ov).rounded_rectangle((ox * S, oy * S, (ox + ow) * S, (oy + oh) * S),
                                             radius=8, outline=ACCENT + (int(230 * g),), width=4)
        tf = lambda p, sx=sx, sy=sy, sw=sw, ox=ox, oy=oy, ow=ow: (
            ox + (p[0] - sx) * ow / sw, oy + (p[1] - sy) * ow / sw)
    return fr, tf


def pointer(ov, t, tc, px, py):
    """The pointer gliding in to (px, py) and pressing; the pulse after the click."""
    d = ImageDraw.Draw(ov)
    if t >= tc:  # the pulse: a flash and two expanding rings at the point
        for lag in (0.0, 0.15):
            u = (t - tc - lag) / 0.45
            if 0 <= u <= 1:
                rad = 10 + 64 * ease(u)
                d.ellipse((px - rad, py - rad, px + rad, py + rad),
                          outline=ACCENT + (int(255 * (1 - u)),), width=6)
        u = (t - tc) / 0.25
        if u <= 1:
            rad = 20 - 10 * u
            d.ellipse((px - rad, py - rad, px + rad, py + rad), fill=ACCENT + (int(210 * (1 - u)),))
    u = ease((t - (tc - 0.75)) / 0.55)
    fade = max(0.0, min(1.0, (t - (tc - 0.75)) / 0.2, (tc + 0.55 - t) / 0.2))
    cx, cy = px + 110 * (1 - u), py + 80 * (1 - u)
    s = 2.4 * (0.82 if tc <= t < tc + 0.15 else 1.0)
    al = int(255 * fade)
    sh = Image.new('RGBA', ov.size, (0, 0, 0, 0))
    ImageDraw.Draw(sh).polygon(cursor_poly(cx + 3, cy + 4, s), fill=(0, 0, 0, int(al * 0.5)))
    ov = Image.alpha_composite(ov, sh.filter(ImageFilter.GaussianBlur(3)))
    ImageDraw.Draw(ov).polygon(cursor_poly(cx, cy, s), fill=(255, 255, 255, al),
                               outline=(10, 10, 10, al), width=3)
    return ov


def render(t, beat, im):
    """One output frame: the source in the output's shape, the magnifier, ring, pointer, pulse."""
    if beat['src'] != 'L':
        return letterbox(im)
    S = 2  # overlays are drawn at 2x and scaled down (smooth edges)
    ov = Image.new('RGBA', (W * S, H * S), (0, 0, 0, 0))
    fr, tf = magnify(im.resize((W, H), Image.LANCZOS), im, t, beat, ov, S)
    tr = lambda p: tuple(v * S for v in tf(p))
    for on, off, r in beat.get('rings', []):
        a = min(ease((t - on) / 0.25), ease((off - t) / 0.25))
        if a <= 0:
            continue
        (ax, ay), (bx, by) = tr((r[0] - 4, r[1] - 4)), tr((r[2] + 4, r[3] + 4))
        glow = Image.new('RGBA', ov.size, (0, 0, 0, 0))
        ImageDraw.Draw(glow).rounded_rectangle((ax, ay, bx, by), radius=14,
                                               outline=ACCENT + (int(160 * a),), width=12)
        ov = Image.alpha_composite(ov, glow.filter(ImageFilter.GaussianBlur(7)))
        ImageDraw.Draw(ov).rounded_rectangle((ax, ay, bx, by), radius=14,
                                             outline=ACCENT + (int(255 * a),), width=6)
    for tc, r in beat.get('clicks', []):
        if tc - 0.75 <= t <= tc + 0.55:
            ov = pointer(ov, t, tc, *tr(mid(r)))
    return Image.alpha_composite(fr.convert('RGBA'), ov.resize((W, H), Image.LANCZOS)).convert('RGB')


def frames_of(beats, fps):
    """(beat, beat time, capture time) for every output frame."""
    out = []
    for b in beats:
        for j in range(round(b['len'] * fps)):
            t = j / fps
            tq = math.floor(t * b['q']) / b['q'] if 'q' in b else t
            out.append((b, t, lerp_keys(b['map'], tq) + B))
    return out


def contact_sheet(files, fps, out, step):
    picks = list(range(0, len(files), step))
    cols, tw, th = 6, 320, round(320 * H / W)
    sheet = Image.new('RGB', (cols * tw, math.ceil(len(picks) / cols) * th))
    d = ImageDraw.Draw(sheet)
    for k, i in enumerate(picks):
        x, y = (k % cols) * tw, (k // cols) * th
        sheet.paste(Image.open(files[i]).resize((tw, th), Image.LANCZOS), (x, y))
        d.rectangle((x, y, x + 40, y + 12), fill=(0, 0, 0))
        d.text((x + 3, y + 1), '%.1fs' % (i / fps), fill=(255, 255, 0))
    sheet.save(out)


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument('cap', type=Path)
    ap.add_argument('--out', type=Path)
    ap.add_argument('--fps', type=float, default=12)
    ap.add_argument('--sheet', type=Path, help='also write a contact sheet of every half second')
    ap.add_argument('--dither', default='bayer:bayer_scale=4')
    a = ap.parse_args(argv)
    src = {k: Source(a.cap / folder) for k, folder in SOURCES.items()}
    work = a.cap / 'compose'
    shutil.rmtree(work, ignore_errors=True)
    (work / 'f').mkdir(parents=True)
    files = []
    for beat, t, at in frames_of(BEATS, a.fps):
        files.append(work / 'f' / ('%05d.png' % len(files)))
        render(t, beat, src[beat['src']].at(at)).save(files[-1])
    out = a.out or a.cap / 'hero.gif'
    pal, seq = work / 'palette.png', str(work / 'f' / '%05d.png')
    subprocess.run([FF, '-loglevel', 'error', '-y', '-framerate', str(a.fps), '-i', seq, '-vf',
                    'palettegen=max_colors=256:stats_mode=full', str(pal)], check=True)
    subprocess.run([FF, '-loglevel', 'error', '-y', '-framerate', str(a.fps), '-i', seq, '-i',
                    str(pal), '-lavfi', 'paletteuse=dither=%s:diff_mode=rectangle' % a.dither,
                    '-loop', '0', str(out)], check=True)
    print('gif %s: %d frames, %.1f s, %d bytes' % (out, len(files), len(files) / a.fps,
                                                   os.path.getsize(out)))
    if a.sheet:
        contact_sheet(files, a.fps, a.sheet, int(a.fps / 2))
    return 0


if __name__ == '__main__':
    sys.exit(main())
