"""Portable input references, separate from disposable captures and Cargo output."""
import os
from pathlib import Path


def references_root(environ=None):
    env = os.environ if environ is None else environ
    if env.get('PSXRS_REFERENCES_DIR'):
        return Path(env['PSXRS_REFERENCES_DIR']).expanduser().resolve()
    local = Path(env.get('LOCALAPPDATA', Path.home() / 'AppData' / 'Local'))
    return local / 'psxrs' / 'references'


def resolve_references(scenario, environ=None):
    root = references_root(environ)
    def resolved(value):
        path = Path(value).expanduser()
        return str(path if path.is_absolute() else root / path)
    if 'references' in scenario:
        scenario['references'] = resolved(scenario['references'])
    controlled = scenario.get('controlled', {})
    for key in ('tutorial_reference', 'loading_reference', 'response_references',
                'combat_references'):
        if key in controlled:
            controlled[key] = resolved(controlled[key])
    return scenario
