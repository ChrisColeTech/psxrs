"""Normal host key matrix. No gameplay keys are sent outside the asserted modal shield."""
import configparser
import struct
from pathlib import Path
from host_window_help import check as check_help, contained

from host_window_win32 import (HELP_CLASS, RESULT_CLASS, MAIN_CLASS, REPEAT, WM_CLOSE,
                               WM_KEYDOWN, metadata, post, windows)

F1, F3, F4, F5, F6, F7, F8, F11 = 0x70, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x7a
ESCAPE, BACKSPACE, ENTER = 0x1b, 0x08, 0x0d


def settings(path):
    parser = configparser.ConfigParser()
    parser.read(path, encoding='utf-8')
    return dict(fps_limit=parser.getint('window', 'fps_limit', fallback=60),
                fullscreen=parser.getboolean('window', 'fullscreen', fallback=False))


def active(run):
    status = run.status()
    return status if status.get('window_shows') == 'frames' and int(status['frame']) > 2 else None


def help_cycle(run, main, dismiss, name, inspect=False):
    before = run.status()
    before_window = metadata(main, run.process.pid)
    run.key(main, F1, repeats=4)
    help_hwnd = run.hwnd(HELP_CLASS)
    run.wait(lambda: run.status().get('help') == 'true', 'help open')
    assert metadata(help_hwnd, run.process.pid)['owner'] == main
    info = metadata(help_hwnd, run.process.pid)
    assert contained(info['rect'], info['work_area']), info
    assert not metadata(main, run.process.pid)['enabled']
    post(help_hwnd, run.process.pid, WM_KEYDOWN, F1, 1 | REPEAT)
    if inspect:
        check_help(run, help_hwnd, name)
        for hwnd in (main, help_hwnd):
            run.key(hwnd, ord('W'), repeats=3)
            run.key(hwnd, ord('X'), repeats=3)
        assert run.command('press Cross').startswith('error: input shielded')
        during = run.status()
        assert 'buttons: {}' in during['effective_input'], during
        assert 'left: (128, 128), right: (128, 128)' in during['effective_input'], during
        frame = int(during['frame'])
        run.wait(lambda: int(run.status()['frame']) > frame + 2, 'frames advance beneath help')
        reply = run.command('capture captures/%s-game.png' % name)
        assert not reply.startswith('error:'), reply
    if dismiss == WM_CLOSE:
        post(help_hwnd, run.process.pid, WM_CLOSE)
    else:
        run.key(help_hwnd, dismiss)
    run.wait(lambda: HELP_CLASS not in windows(run.process.pid), 'help dismissed')
    after = run.wait(lambda: (status if (status := run.status()).get('help') == 'false'
                              else None), 'parent restored after dismissal')
    after_window = metadata(main, run.process.pid)
    run.log('help-restoration-observed', before=before, after=after,
            before_window=before_window, after_window=after_window)
    assert after['help'] == 'false' and after_window['enabled']
    assert after['fullscreen'] == before['fullscreen'], (before, after)
    assert after_window['rect'] == before_window['rect'], (before_window, after_window)
    assert after['input_focused'] == after['focused'], after
    assert bool(int(after['focused'])) == after_window['native_focus'], (after, after_window)
    if before_window['native_focus']:
        assert after_window['native_focus'], (before_window, after_window)
    run.mark(name + '-dismiss', dismissal=dismiss, before=before, after=after)


def generated(run, main, code, prefix, name):
    directory = run.folder / 'captures'
    pattern = prefix + ('*.txt' if code == F5 else '*.png')
    before = set(directory.glob(pattern))
    run.key(main, code, repeats=4)
    path = run.wait(lambda: next(iter(set(directory.glob(pattern)) - before), None), name)
    run.wait(lambda: str(path) in run.status().get('last_action', ''), name + ' feedback')
    assert len(set(directory.glob(pattern)) - before) == 1, 'repeat generated extra files'
    result = feedback(run, main)
    if path.suffix == '.png':
        data = path.read_bytes()
        assert data[:8] == b'\x89PNG\r\n\x1a\n'
        dimensions = struct.unpack('>II', data[16:24])
        run.mark(name, path=str(path), dimensions=dimensions, result=result)
    else:
        text = path.read_text(encoding='utf-8')
        assert 'thread ' in text and 'in_flight=' in text and 'accepted_presents ' in text
        run.mark(name, path=str(path), bytes=len(text), result=result)
    return path


def feedback(run, main):
    status = run.status()
    title = metadata(main, run.process.pid)['title']
    assert status['last_action'] in title
    assert RESULT_CLASS not in windows(run.process.pid), 'action popup must not cover gameplay'
    return dict(title=title, action=status['last_action'])


def matrix(run, ini):
    main = run.hwnd()
    run.wait(lambda: active(run), 'real presented frames', seconds=150)
    original = settings(ini)
    run.log('original-effective-settings', values=original, window=metadata(main, run.process.pid))
    reply = run.command('capture captures/before-help-game.png')
    assert not reply.startswith('error:'), reply
    for dismiss, name in [(ESCAPE, '01-help-escape'), (F1, '02-help-f1'),
                          (BACKSPACE, '03-help-backspace'), (WM_CLOSE, '04-help-x')]:
        help_cycle(run, main, dismiss, name, inspect=dismiss == ESCAPE)
    old_cap = original['fps_limit']
    wanted = 0 if old_cap else 60
    run.key(main, F4, repeats=5)
    run.wait(lambda: run.status().get('host_cap') == str(wanted), 'F4 effective toggle')
    assert settings(ini)['fps_limit'] == wanted
    assert 'cap %d' % wanted in metadata(main, run.process.pid)['title']
    feedback(run, main)
    run.key(main, F4, repeats=5)
    run.wait(lambda: run.status().get('host_cap') == str(old_cap), 'F4 restore')
    run.mark('F4-repeat-and-persistence', original=old_cap, toggled=wanted,
             restored=settings(ini))
    generated(run, main, F3, 'screenshot-', '06-f3-game')
    generated(run, main, F8, 'fullres-', '07-f8-game')
    generated(run, main, F5, 'diagnostics-', '08-f5-diagnostics')
    for code, label in [(F6, '09-f6'), (F7, '10-f7')]:
        run.key(main, code, repeats=5)
        expected = 'F6 cheats unavailable' if code == F6 else 'F7 recording unavailable'
        run.wait(lambda: expected in run.status().get('last_action', ''), label)
        feedback(run, main)
        run.mark(label, result=run.status()['last_action'])
    reply = run.command('shot window captures/11-parent-window.png')
    assert not reply.startswith('error:'), reply
    # No resize/minimize stress; one round trip each through the existing fullscreen routes.
    before = metadata(main, run.process.pid)
    fullscreen = int(run.status()['fullscreen'])
    run.key(main, F11, repeats=5)
    run.wait(lambda: run.status()['fullscreen'] == str(1 - fullscreen), 'F11 once')
    help_cycle(run, main, ESCAPE, '12-fullscreen-help', inspect=True)
    run.key(main, F11, repeats=5)
    run.wait(lambda: run.status()['fullscreen'] == str(fullscreen), 'F11 restore')
    assert metadata(main, run.process.pid)['rect'] == before['rect']
    run.key(main, ENTER, repeats=5, system=True)
    run.wait(lambda: run.status()['fullscreen'] == str(1 - fullscreen), 'Alt+Enter once')
    run.key(main, ENTER, repeats=5, system=True)
    run.wait(lambda: run.status()['fullscreen'] == str(fullscreen), 'Alt+Enter restore')
    run.mark('fullscreen-repeat-and-restoration', before=before,
             after=metadata(main, run.process.pid), settings=settings(ini))
    assert settings(ini) == original
