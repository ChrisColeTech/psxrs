"""psxrs shell scenario harness with nxrs-compatible CLI, steps, captures and reports.

    py scripts/play.py --list
    py scripts/play.py <scenario> [--seconds N] [--env K=V] [--label text] [--faults]
    py scripts/play.py report <run folder>
    py scripts/play.py checkpoint <run folder>
"""
import argparse
import json
import os
import re
import subprocess
import sys
import time
import tomllib
from pathlib import Path

import play_control
import play_report
import play_route

ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = ROOT / 'scripts' / 'scenarios.toml'
INPUTS = ROOT / 'scripts' / 'inputs'
RUNS = ROOT / 'build' / 'play'


def expand(steps):
    result = []
    for value in steps:
        match = re.fullmatch(r'\s*(.*?)\s*(?:;\s*([\d.]+))?\s*(?:\*\s*(\d+))?\s*', value)
        if not match or not match.group(1):
            raise ValueError('bad step %r' % value)
        result += [(match.group(1), float(match.group(2) or 0))] * int(match.group(3) or 1)
    return result


def shot_file(name):
    if name.startswith('window '):
        name = name[7:]
    return re.sub(r'[^A-Za-z0-9]+', '_', name).strip('_')[:40]


def load_scenarios():
    with SCENARIOS.open('rb') as stream:
        return tomllib.load(stream)


class Run:
    def __init__(self, folder, process, steps, seconds):
        self.folder, self.process, self.steps, self.limit = folder, process, steps, seconds
        self.started = time.monotonic()
        self.steps_done = 0
        self.shots = 0
        self.quit_sent = False
        self.events = (folder / 'steps.jsonl').open('a', encoding='utf-8')

    def note(self, **values):
        values['t'] = round(time.monotonic() - self.started, 2)
        self.events.write(json.dumps(values) + '\n')
        self.events.flush()

    def control(self, line, timeout=10):
        try:
            reply = play_control.pipe(self.process.pid, line, timeout).strip()
            self.note(ctl=line, reply=reply)
            return reply
        except (OSError, TimeoutError) as error:
            self.note(ctl=line, error=str(error))
            return None

    def shot(self, name):
        self.shots += 1
        path = self.folder / ('%02d-%s.png' % (self.shots, shot_file(name)))
        self.control('capture %s' % path, 20)
        if not path.is_file():
            self.note(shot=path.name, error='capture did not produce a PNG')

    def execute(self):
        self.note(started=str(self.process.args[0]), pid=self.process.pid)
        status = self.control('status')
        if status is None:
            return 'pipe unavailable'
        for index, (step, settle) in enumerate(self.steps):
            if self.process.poll() is not None or time.monotonic() - self.started > self.limit:
                break
            word, _, rest = step.partition(' ')
            self.note(step=index + 1, of=len(self.steps), action=step)
            if word == 'wait':
                settle += float(rest)
            elif word == 'shot':
                self.shot(rest)
            elif word == 'replay':
                source = INPUTS / rest
                self.note(ctl=step, error='runtime is not active in shell backend' if source.exists()
                          else 'input replay file does not exist')
            else:
                self.control(step)
                if word == 'quit':
                    self.quit_sent = True
            self.steps_done = index + 1
            if settle:
                time.sleep(settle)
        return None


def start(arguments, scenario, name):
    source = Path(arguments.source or scenario['source'])
    executable = Path(arguments.exe) if arguments.exe else ROOT / 'target' / 'release' / 'psxrs-build.exe'
    if not executable.is_file() or not source.exists():
        raise SystemExit('missing executable or source: %s / %s' % (executable, source))
    if arguments.option or arguments.ab_lanes:
        raise SystemExit('runtime options/A-B lanes are unavailable for backend shell')
    stamp = time.strftime('%Y%m%d-%H%M%S')
    folder = RUNS / ('%s-%s' % (stamp, arguments.label or name))
    folder.mkdir(parents=True)
    if arguments.faults:
        (folder / 'faults').mkdir()
    env = dict(os.environ, PSXRS_RUN_DIR=str(folder), PSXRS_METRICS=str(folder))
    env.update(dict(value.split('=', 1) for value in [*scenario.get('env', []), *arguments.env]))
    seconds = arguments.seconds or scenario['seconds']
    meta = dict(scenario=name, source=str(source), exe=str(executable), backend='shell',
                seconds=seconds, window=scenario.get('window'), fps=scenario.get('fps', 0),
                steps=scenario['steps'], checks=scenario.get('checks', {}), faults=arguments.faults,
                diag=arguments.diag, real_save=arguments.real_save, started=stamp)
    (folder / 'run.json').write_text(json.dumps(meta, indent=1), encoding='utf-8')
    print(folder, flush=True)
    process = subprocess.Popen([str(executable), 'show', str(source)], cwd=ROOT, env=env)
    run = Run(folder, process, expand(scenario['steps']), seconds)
    error = run.execute()
    if process.poll() is None and not run.quit_sent:
        run.control('quit', 5)
    try:
        code = process.wait(timeout=5)
        outcome = 'completed' if code == 0 and not error else 'exited'
    except subprocess.TimeoutExpired:
        process.kill()
        code, outcome = process.wait(), 'completed (quit ignored, killed)'
    result = dict(outcome=outcome, exit_code=code, seconds=round(time.monotonic() - run.started, 1),
                  steps_done=run.steps_done, steps=len(run.steps), step_error=error)
    (folder / 'result.json').write_text(json.dumps(result, indent=1), encoding='utf-8')
    print(play_report.write(folder))
    return folder


def checkpoint(folder, scenarios):
    folder = Path(folder)
    scenario = json.loads((folder / 'run.json').read_text(encoding='utf-8'))['scenario']
    checks = scenarios.get(scenario, {}).get('checks', {})
    stored = play_route.record(folder, scenario, checks)
    print('%s: references from %s for %s' % (scenario, folder.name, ', '.join(stored) or 'nothing'))


def main():
    if len(sys.argv) > 2 and sys.argv[1] == 'report':
        print(play_report.write(Path(sys.argv[2])))
        return
    scenarios = load_scenarios()
    if len(sys.argv) > 2 and sys.argv[1] == 'checkpoint':
        checkpoint(sys.argv[2], scenarios)
        return
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('scenario', nargs='?', choices=sorted(scenarios))
    parser.add_argument('--list', action='store_true')
    parser.add_argument('--source')
    parser.add_argument('--exe')
    parser.add_argument('--seconds', type=int)
    parser.add_argument('--stall', type=int, default=30)
    parser.add_argument('--diag', choices=['none', 'pipeline', 'render'], default='none')
    parser.add_argument('--env', action='append', default=[])
    parser.add_argument('--option', action='append', default=[])
    parser.add_argument('--real-save', action='store_true')
    parser.add_argument('--faults', action='store_true')
    parser.add_argument('--ab-lanes', action='store_true')
    parser.add_argument('--label')
    arguments = parser.parse_args()
    if arguments.list or not arguments.scenario:
        for name, scenario in sorted(scenarios.items()):
            print('%-14s %-7s %4d s  %s' %
                  (name, scenario['backend'], scenario['seconds'], scenario.get('about', '')))
        return
    start(arguments, scenarios[arguments.scenario], arguments.scenario)


if __name__ == '__main__':
    main()
