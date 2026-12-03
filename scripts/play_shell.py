"""Metadata-shell scenario lifecycle; shares failure-safe results and input cleanup."""
import json
import os
import subprocess
import time

import play_lift
import play_preflight
import play_result
import play_steps
from play_deadline import Deadline


def start(arguments, scenario, name, source, executable, folder, root):
    references = play_preflight.references(scenario, name)
    folder.mkdir(parents=True)
    env = dict(os.environ, PSXRS_RUN_DIR=str(folder), PSXRS_METRICS=str(folder))
    env.update(dict(value.split('=', 1) for value in [*scenario.get('env', []), *arguments.env]))
    seconds = arguments.seconds if arguments.seconds is not None else scenario['seconds']
    meta = dict(scenario=name, source=str(source), exe=str(executable), backend='shell',
                seconds=seconds, window=scenario.get('window'), purpose='smoke',
                steps=scenario['steps'], checks=scenario.get('checks', {}), references=references)
    (folder / 'run.json').write_text(json.dumps(meta, indent=1), encoding='utf-8')
    process = run = deadline = None
    error, cleanup, closed = None, [], 'not started'
    started = time.monotonic()
    try:
        process = subprocess.Popen([str(executable), 'show', str(source)], cwd=root, env=env)
        deadline = Deadline(process, seconds, started)
        run = play_steps.Run(folder, process, play_steps.expand(scenario['steps']), seconds)
        run.watcher = None
        run.started, run.deadline = started, deadline
        error = run.execute()
    except (Exception, KeyboardInterrupt) as failure:
        error = '%s: %s' % (type(failure).__name__, failure)
    finally:
        for label, action in play_lift.cleanup_actions(run, process, None, deadline):
            try:
                value = action()
                if label == 'player':
                    closed = value
                    if 'ended by' in value or 'STILL RUNNING' in value:
                        cleanup.append(value)
                elif value:
                    cleanup.append('%s: %s' % (label, value))
            except Exception as failure:
                cleanup.append('%s: %s' % (label, failure))
        if deadline and deadline.forced:
            cleanup.append('independent deadline ended the shell')
    result = dict(exit_code=process.poll() if process else None,
                  seconds=round(time.monotonic()-started, 1),
                  steps_done=run.steps_done if run else 0,
                  steps=len(play_steps.expand(scenario['steps'])), step_error=error,
                  closed=closed, cleanup_errors=cleanup)
    play_result.finish(folder, result)
    return folder
