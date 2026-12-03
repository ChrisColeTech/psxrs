"""Bounded observations and PID-owned teardown; no launch or device use on import."""
import json
import re
import threading
import time

from play_control import pipe
from play_deadline import bounded
from host_window_capture import capture
from host_window_win32 import MAIN_CLASS, WM_CLOSE, key, metadata, post, windows

FAULT = re.compile(r'VUID-|VK_ERROR_|device (?:lost|reset)|Vulkan[^\n]*(?:failed|error)|'
                   r'psxrs-build:|fatal|unhandled exception', re.I)
ACTION_END, HARD_END, CLOSE_GRACE = 220, 235, 5


def fields(text):
    return dict(line.split(' ', 1) for line in text.splitlines() if ' ' in line)


STATUS_SUMMARY = ('frame', 'fps', 'window_shows', 'help', 'fullscreen', 'host_cap',
                  'gpu_available', 'lifecycle')


def terminal_event(event):
    """Summarize terminal output only; events.jsonl/result retain the complete evidence."""
    summary = {key: value for key, value in event.items()
               if key != 'reply' and not isinstance(value, (dict, list))}
    if event.get('command') == 'status':
        status = fields(event['reply'])
        summary['status'] = {key: status[key] for key in STATUS_SUMMARY if key in status}
        summary['reply_bytes'] = len(event['reply'].encode('utf-8'))
    elif 'reply' in event:
        summary['reply'] = event['reply']
    return summary


class Run:
    def __init__(self, process, folder, output):
        self.process, self.folder, self.output = process, folder, output
        self.started = time.monotonic()
        self.failure, self.forced, self.closing = None, False, False
        self.events, self.captures = [], []
        self.stopped, self.close_lock = threading.Event(), threading.Lock()
        self.hard = threading.Timer(HARD_END, self.kill)
        self.hard.daemon = True
        self.hard.start()
        self.watcher = threading.Thread(target=self.watch, daemon=True)
        self.watcher.start()

    def log(self, kind, **values):
        event = dict(seconds=round(time.monotonic() - self.started, 3), kind=kind, **values)
        self.events.append(event)
        with (self.folder / 'events.jsonl').open('a', encoding='utf-8') as stream:
            stream.write(json.dumps(event) + '\n')
        print(json.dumps(terminal_event(event)), flush=True)

    def watch(self):
        while not self.stopped.wait(.2) and self.process.poll() is None:
            text = self.output.read_text(encoding='utf-8', errors='replace')
            match = FAULT.search(text)
            if match:
                self.fail('runtime fault: ' + text[match.start():].splitlines()[0])
                return
            if time.monotonic() - self.started >= ACTION_END:
                self.fail('220-second action deadline')
                return

    def fail(self, reason):
        if self.failure is None:
            self.failure = reason
            self.log('stop', reason=reason)
        self.close()

    def check(self):
        if self.failure:
            raise RuntimeError(self.failure)
        if self.process.poll() is not None:
            raise RuntimeError('owned player exited: %s' % self.process.returncode)

    def wait(self, predicate, label, seconds=8):
        end = min(self.started + ACTION_END, time.monotonic() + seconds)
        while time.monotonic() < end:
            self.check()
            value = predicate()
            if value:
                return value
            time.sleep(.1)
        raise AssertionError('timed out: ' + label)

    def command(self, line):
        self.check()
        reply = pipe(self.process.pid, line, timeout=4)
        self.log('pipe', command=line, reply=reply)
        self.check()
        return reply

    def status(self):
        return fields(self.command('status'))

    def hwnd(self, name=MAIN_CLASS):
        return self.wait(lambda: windows(self.process.pid).get(name), 'window ' + name)

    def key(self, hwnd, code, repeats=0, system=False):
        self.check()
        key(hwnd, self.process.pid, code, repeats, system)
        self.log('PostMessage-key', hwnd=hwnd, code=code, repeats=repeats, system=system)

    def snap(self, name, window_class):
        hwnd = self.hwnd(window_class)
        path = self.folder / (name + '.png')
        result = bounded(lambda: capture(hwnd, self.process.pid, path), 4)
        self.captures.append(result)
        self.log('PrintWindow', **result)
        self.check()
        return result

    def mark(self, name, **evidence):
        self.check()
        self.log('verified-programmatically', name=name, **evidence)

    def kill(self):
        if self.process.poll() is None:
            self.forced = True
            self.process.kill()  # The exact launched process handle; its job owns the guest.

    def close(self):
        with self.close_lock:
            if self.closing:
                return
            self.closing = True
            self.log('normal-close-request')
            main = windows(self.process.pid).get(MAIN_CLASS)
            if main:
                post(main, self.process.pid, WM_CLOSE)
            try:
                self.process.wait(CLOSE_GRACE)
            except TimeoutError:
                self.kill()
            except Exception:
                self.kill()
            if self.process.poll() is None:
                self.process.wait(CLOSE_GRACE)

    def finish(self):
        try:
            self.close()
        finally:
            if self.process.poll() is None:
                self.kill()
                self.process.wait(CLOSE_GRACE)
            self.stopped.set()
            self.watcher.join(2)
            self.hard.cancel()
            self.hard.join(2)
        text = self.output.read_text(encoding='utf-8', errors='replace')
        faults = [line for line in text.splitlines() if FAULT.search(line)]
        return dict(exit_code=self.process.returncode, forced=self.forced,
                    seconds=time.monotonic() - self.started, failure=self.failure,
                    faults=faults, captures=self.captures, events=self.events)
