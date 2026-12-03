"""psxrs shell scenario harness with nxrs-compatible CLI, steps, captures and reports.

    py scripts/play.py --list
    py scripts/play.py <scenario> [--seconds N] [--env K=V] [--label text] [--faults]
    py scripts/play.py report <run folder>
    py scripts/play.py checkpoint <run folder>
    py scripts/play.py summary <run folder> <from s> <to s>

A `lift` scenario plays its title as a quiet test run (docs/waves/QUIET.md) on GPU 1 (PCI bus 04):
see play_lift.py and docs/waves/BATTLE2.md, "Battle runs". While it runs, a line `end` (or a
`press ...`) added to <run folder>/commands.txt ends the watching (or is sent with captures).
"""
import argparse
import copy
import json
import os
import subprocess
import sys
import time
import tomllib
from pathlib import Path

import play_lift
import play_native
import play_paths
import play_progress
import play_report
import play_route
import play_steps

ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = ROOT / 'scripts' / 'scenarios.toml'
RUNS = ROOT / 'build' / 'play'
expand, shot_file, Run = play_steps.expand, play_steps.shot_file, play_steps.Run


def load_scenarios():
    with SCENARIOS.open('rb') as stream:
        raw = tomllib.load(stream)
    def resolve(name, seen=()):
        if name in seen:
            raise ValueError('scenario inheritance cycle: %s' % name)
        own = copy.deepcopy(raw[name])
        parent = own.pop('extends', None)
        base = resolve(parent, (*seen, name)) if parent else {}
        base.update(own)
        return base
    return {name: play_paths.resolve_references(resolve(name)) for name in raw}


def start(arguments, scenario, name):
    source = Path(arguments.source or scenario['source'])
    if not source.is_absolute() and not arguments.source:
        source = ROOT / source
    backend = scenario['backend']
    if backend not in ('shell', 'lift', 'native'):
        raise SystemExit('unknown backend: %s' % backend)
    program = 'native-run.exe' if backend == 'native' else 'psxrs-build.exe'
    default = ROOT / 'dist' / 'psxrs' / program
    if not default.is_file():
        default = ROOT / 'target' / 'release' / program
    executable = Path(arguments.exe) if arguments.exe else default
    if not executable.is_file() or not source.exists():
        raise SystemExit('missing executable or source: %s / %s' % (executable, source))
    if arguments.option or arguments.ab_lanes:
        raise SystemExit('runtime options/A-B lanes are unavailable for backend %s'
                         % scenario['backend'])
    stamp = time.strftime('%Y%m%d-%H%M%S')
    runs = ROOT / 'target' / 'play' if backend == 'native' else RUNS
    folder = runs / ('%s-%s' % (stamp, arguments.label or name))
    if backend == 'native':
        return play_native.start(arguments, scenario, name, source, executable, folder)
    if scenario['backend'] == 'lift':
        return play_lift.start(arguments, scenario, name, source, executable, folder)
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
    if len(sys.argv) == 5 and sys.argv[1] == 'summary':
        print(play_progress.summary(Path(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])))
        return
    scenarios = load_scenarios()
    if len(sys.argv) > 2 and sys.argv[1] == 'checkpoint':
        checkpoint(sys.argv[2], scenarios)
        return
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('scenario', nargs='?', choices=sorted(scenarios))
    parser.add_argument('--list', action='store_true')
    parser.add_argument('--source')
    # A relinked copy of the scenario's package has another image: name its hash here.
    parser.add_argument('--image-sha256')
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
