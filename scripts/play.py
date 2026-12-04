"""psxrs shell scenario harness with nxrs-compatible CLI, steps, captures and reports.

    py scripts/play.py --list
    py scripts/play.py <scenario> [--seconds N] [--env K=V] [--label text] [--faults] [--bus 02]
    py scripts/play.py report <run folder>
    py scripts/play.py checkpoint <run folder>
    py scripts/play.py summary <run folder> <from s> <to s>
    py scripts/play.py frames <run folder> <from s> <to s>
    py scripts/play.py stalls <run folder> <from s> <to s>

A `lift` scenario plays its title as a quiet test run (docs/waves/QUIET.md) on the granted card
(`--bus`, PCI bus 04 unless given):
see play_lift.py and docs/waves/BATTLE2.md, "Battle runs". While it runs, a line `end` (or a
`press ...`) added to <run folder>/commands.txt ends the watching (or is sent with captures).
"""
import argparse
import copy
import json
import sys
import time
import tomllib
from pathlib import Path

import play_frames
import play_gpu
import play_lift
import play_native
import play_paths
import play_progress
import play_report
import play_route
import play_steps
import play_preflight
import play_result
import play_shell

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
    why = play_preflight.unsupported(arguments, scenario)
    if why:
        raise SystemExit('%s: nothing was started' % why)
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
    return play_shell.start(arguments, scenario, name, source, executable, folder, ROOT)


def checkpoint(folder, scenarios, reviewed=False):
    folder = Path(folder)
    meta = json.loads((folder / 'run.json').read_text(encoding='utf-8'))
    scenario = meta['scenario']
    checks = meta.get('checks', scenarios.get(scenario, {}).get('checks', {}))
    stored = play_route.record(folder, scenario, checks, reviewed=reviewed)
    print('%s: references from %s for %s' %
          (scenario, folder.name, ', '.join(stored) or 'nothing'))


def main():
    if len(sys.argv) > 2 and sys.argv[1] == 'report':
        folder = Path(sys.argv[2])
        result = json.loads((folder / 'result.json').read_text(encoding='utf-8'))
        return 0 if play_result.finish(folder, result) else 1
    if len(sys.argv) == 5 and sys.argv[1] == 'summary':
        print(play_progress.summary(Path(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])))
        return
    if len(sys.argv) == 5 and sys.argv[1] == 'frames':
        print(play_frames.summary(Path(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])))
        return
    if len(sys.argv) == 5 and sys.argv[1] == 'stalls':
        import play_stalls
        window = [[float(sys.argv[3]), float(sys.argv[4])]]
        print('\n'.join(play_stalls.markdown(play_stalls.table(Path(sys.argv[2]), window))))
        return
    scenarios = load_scenarios()
    if len(sys.argv) > 2 and sys.argv[1] == 'checkpoint':
        checkpoint(sys.argv[2], scenarios, reviewed=sys.argv[3:] == ['--reviewed'])
        return
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('scenario', nargs='?', choices=sorted(scenarios))
    parser.add_argument('--list', action='store_true')
    parser.add_argument('--source')
    # A relinked copy of the scenario's package has another image: name its hash here.
    parser.add_argument('--image-sha256')
    parser.add_argument('--exe')
    parser.add_argument('--seconds', type=int)
    parser.add_argument('--stall', type=int, default=None)
    parser.add_argument('--diag', choices=['none', 'pipeline', 'render'], default='none')
    parser.add_argument('--env', action='append', default=[])
    parser.add_argument('--option', action='append', default=[])
    parser.add_argument('--real-save', action='store_true')
    parser.add_argument('--faults', action='store_true')
    parser.add_argument('--ab-lanes', action='store_true')
    parser.add_argument('--label')
    # The granted card by PCI bus: the harness watches only it and the game is told to use it.
    parser.add_argument('--bus', default='04')
    arguments = parser.parse_args()
    arguments.env.append(play_gpu.use(arguments.bus))
    if arguments.list or not arguments.scenario:
        for name, scenario in sorted(scenarios.items()):
            print('%-14s %-7s %4d s  %s' %
                  (name, scenario['backend'], scenario['seconds'], scenario.get('about', '')))
        return
    folder = start(arguments, scenarios[arguments.scenario], arguments.scenario)
    return play_result.exit_code(folder)


if __name__ == '__main__':
    sys.exit(main())
