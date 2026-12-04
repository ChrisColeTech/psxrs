"""The player's 10-second progress lines (PSXRS_LIFT_PROGRESS=1) summed over a window of a run:
fps, the renderer's shares, W-READS' times and reads, the draw buffers, batches, batch times and
new targets, and the refusal, fault and stop lines. A line's stamp is the last "lift progress
<ms> ms" before it. Only reads.

    py scripts/play.py summary <run folder or player output> <from s> <to s>
"""
import json
import re
from pathlib import Path

OUTPUT = 'player.out.txt'
STAMP = re.compile(r'lift progress (\d+) ms')
# PS5 command buffers are counted among the submits and named in brackets (C3).
GRAPHICS = re.compile(r'graphics: (\d+) submits(?: \((?:\d+) of them PS5 command buffers\))? '
                      r'took (\d+) ms and (\d+) flips (\d+) ms in (\d+) '
                      r'ms; (\d+) frame times: .*?median ([\d.]+) ms')
# A refused draw stops the run without the survey (run 46: "lift import failed: ... not supported
# yet: ...") and is a "draw survey: not supported yet" line with it (run 47).
TROUBLE = re.compile(r'refused|not supported|import failed|not run:|lift fault|host exception|'
                     r'transfer stopped|panicked|lift guest stopped|psxrs-build:|survey|halted|'
                     r'VK_ERROR_|VkResult -|device lost|surface.*failed|trap:|error:|run: Stopped:',
                     re.I)
PREFIX = 'lift progress '
# G40's timestamped close steps (lane 1): lifecycle information reported by play_close, not
# faults. An error they name is also reported on its own line, which still counts.
CLOSE_ORDER = 'close-order '


def fault(line):
    """A refusal, fault or stop line; progress and close-order lines never are."""
    return bool(TROUBLE.search(line)) and not line.startswith((PREFIX, CLOSE_ORDER))


def add(table, key, *values):
    entry = table.setdefault(key, [0] * len(values))
    for index, value in enumerate(values):
        entry[index] += value


def body(line, name):
    """The text after "lift progress <name>", or None."""
    return line[len(PREFIX) + len(name):] if line.startswith(PREFIX + name) else None


class Window:
    def __init__(self):
        self.graphics = [0] * 6
        self.medians, self.rows = [], 0
        self.renderer, self.times, self.timers, self.reads = {}, {}, {}, {}
        self.buffers, self.ends, self.batch_times, self.targets = {}, {}, {}, {}
        self.trouble = []

    def read(self, line, stamp):
        if found := GRAPHICS.search(line):
            for index, value in enumerate(found.groups()[:6]):
                self.graphics[index] += int(value)
            self.medians.append((stamp // 1000, float(found[7])))
        elif (text := body(line, 'renderer: ')) is not None:
            self.rows += 1
            for count, kind, spent in re.findall(r'(\d+) ([a-z-]+) (\d+) ms', text):
                add(self.renderer, kind, int(count), int(spent))
        elif (text := body(line, 'measured times: ')) is not None:
            for kind, ms in re.findall(r'(submits|timers|phases|tracking|not timed) ([\d.]+) ms',
                                       text):
                add(self.times, kind, float(ms))
        elif (text := body(line, 'measured timers')) is not None:
            for count, kind, ms in re.findall(r'(\d+) ([a-zA-Z -]+?) ([\d.]+) ms',
                                              text.split(':', 1)[-1]):
                add(self.timers, kind.strip(), int(count), float(ms))
        elif (text := body(line, 'measured reads: ')) is not None:
            for count, kind, mb, ms in re.findall(r'(\d+) ([a-z]+) ([\d.]+) MB ([\d.]+) ms', text):
                add(self.reads, kind, int(count), float(mb), float(ms))
        elif (text := body(line, 'draw buffers: ')) is not None:
            for count, verb, mb, ms in re.findall(r'(\d+) (made|freed), ([\d.]+) MB, (\d+) ms',
                                                  text):
                add(self.buffers, verb, int(count), float(mb), int(ms))
        elif (text := body(line, 'batches ended by: ')) is not None:
            for count, why, draws in re.findall(r'(\d+) ([a-z ]+?) \((\d+) draws\)', text):
                add(self.ends, why.strip(), int(count), int(draws))
        elif (text := body(line, 'batch times: ')) is not None:
            for count, why, gpu, waited in re.findall(
                    r'(\d+) ([a-z ]+?), GPU (\d+) ms, waited (\d+) ms', text):
                add(self.batch_times, why.strip(), int(count), int(gpu), int(waited))
        elif (text := body(line, 'new targets: ')) is not None:
            found = re.search(r'(\d+) made, (\d+) of them in another.s place, (\d+) ms', text)
            if found:
                add(self.targets, 'new', *map(int, found.groups()))
        elif fault(line):
            self.trouble.append(line.rstrip()[:300])


def output_of(path):
    path = Path(path)
    return path / OUTPUT if path.is_dir() else path


def load(path, low, high):
    """The load the run's driver noted in the window, from steps.jsonl beside the output."""
    steps = output_of(path).parent / 'steps.jsonl'
    if not steps.is_file():
        return []
    values = [json.loads(line) for line in steps.read_text(encoding='utf-8').splitlines()]
    return [entry['load'] for entry in values if 'load' in entry and low <= entry['t'] <= high]


def collect(path, low, high):
    window, stamp, everywhere = Window(), 0, []
    with output_of(path).open(encoding='utf-8', errors='replace') as stream:
        for line in stream:
            if found := STAMP.match(line):
                stamp = int(found[1])
            if fault(line):
                everywhere.append(line)
            if low * 1000 <= stamp <= high * 1000:
                window.read(line, stamp)
    return window, everywhere


def share(ms, whole):
    return 100 * ms / whole if whole else 0.0


def summary(path, low, high):
    """The window's numbers as text, one subject a line."""
    folder = output_of(path).parent
    meta = folder / 'run.json'
    if meta.is_file() and json.loads(meta.read_text(encoding='utf-8')).get('controlled'):
        import play_activity
        measured = play_activity.progress(folder, low, high)
        return ('verified active whole rows only: %(flips)d flips in %(seconds).3f s; '
                'FPS %(fps)s; full-log faults %(faults)s; 60fps acceptance unproven' % measured)
    window, everywhere = collect(path, low, high)
    _, submits, flips, _, spent, frames = window.graphics
    loads = load(path, low, high)
    lines = ['Diagnostic only; route/watch rows are not performance eligible.',
             'window %g to %g s of %s' % (low, high, output_of(path)),
             'fps %s: %d flips in %.1f s; %d frames; submits %.1f s; load %s' % (
                 '%.2f' % (flips / (spent / 1000)) if spent else 'None',
                 flips, spent / 1000, frames,
                 submits / 1000, '%d%% mean (%d to %d%%)' % (
                     sum(loads) / len(loads), min(loads), max(loads)) if loads else 'not noted')]
    listed = sum(spent for _, spent in window.renderer.values())
    lines.append('renderer: %d rows, listed %.1f s, %.1f%% of submits not listed' % (
        window.rows, listed / 1000, share(submits - listed, submits)))
    for kind, (count, ms) in sorted(window.renderer.items(), key=lambda item: -item[1][1]):
        lines.append('  %-10s %7d times %7.1f s %5.1f%% of submits' % (
            kind, count, ms / 1000, share(ms, submits)))
    measured = window.times.get('submits', [0])[0]
    lines.append('measured: submits %.2f s, not timed %.3f s (%.2f%%)' % (
        measured / 1000, window.times.get('not timed', [0])[0] / 1000,
        share(window.times.get('not timed', [0])[0], measured)))
    for kind in ('device set-ups', 'frees', 'fences', 'draw packets', 'constant engine',
                 'watch looks', 'kept streams', 'kept copies', 'index ranges', 'stream words',
                 'texture set-ups', 'pool takes'):
        count, ms = window.timers.get(kind, [0, 0.0])
        lines.append('  timer %-15s %7d %7.2f s %5.1f%% of submits' % (
            kind, count, ms / 1000, share(ms, measured)))
    for kind, (count, mb, ms) in window.reads.items():
        lines.append('reads %-11s %7d %9.1f MB in %6.1f s' % (kind, count, mb, ms / 1000))
    for verb, (count, mb, ms) in window.buffers.items():
        lines.append('draw buffers %s %d, %.0f MB, %.2f s (%.1f%% of submits)' % (
            verb, count, mb, ms / 1000, share(ms, measured)))
    lines.append('batches ended by: ' + (', '.join('%s %d (%d draws)' % (why, count, draws)
                                                   for why, (count, draws) in window.ends.items())
                                         or 'no line'))
    lines.append('batch times: ' + (', '.join(
        '%s %d, GPU %.2f s (%.2f ms each), waited %.2f s' % (
            why, count, gpu / 1000, gpu / count if count else 0, waited / 1000)
        for why, (count, gpu, waited) in window.batch_times.items()) or 'no line'))
    made, elsewhere, ms = window.targets.get('new', [0, 0, 0])
    lines.append('new targets: %d made, %d in another\'s place, %d ms' % (made, elsewhere, ms))
    lines.append('row medians (s: ms): ' + ', '.join('%d: %.0f' % row for row in window.medians))
    lines.append('refusal, fault and stop lines: %d in the window, %d in the whole run' % (
        len(window.trouble), len(everywhere)))
    lines += ['  ' + line.rstrip()[:300] for line in everywhere[:5]]
    import play_close  # Lifecycle lines: shown, never counted as faults.
    closing = play_close.summary(folder)
    lines.append('close order: %d close-order lines; G40 closed by this quit: %s (%s)' % (
        len(closing['steps']), closing['g40']['closed'], closing['g40']['why']))
    return '\n'.join(lines)
