"""Live tests for smart spacing and mouse shake, in a real browser window.

Usage: python shake_and_space.py <test copy's lanty.exe> [test names...]
Needs the same test build as run.py, and restarts that copy with its own
settings. It takes over the keyboard and mouse for about a minute.
"""
import json
import os
import pathlib
import subprocess
import sys
import time
import urllib.parse

EXE = sys.argv[1]
ONLY = sys.argv[2:]
sys.argv = [sys.argv[0], EXE]
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import run  # noqa: E402

u = run.u
SETTINGS = pathlib.Path(EXE).parent / "Data" / "settings_store.json"
assert "Program Files" not in EXE, "give the test copy, not the installed Lanty"
OFF = dict(
    shake_after_paste="none",
    shake_anytime="none",
    shake_after_paste_shortcut="",
    shake_anytime_shortcut="",
    shake_strength="normal",
    smart_spacing=True,
)
app = None


def stop():
    global app
    if app:
        app.kill()
        app.wait()
        app = None


def restart(transcript, **settings):
    """Starts the test copy so that every dictation "hears" `transcript`."""
    global app
    stop()
    time.sleep(0.5)
    store = json.loads(SETTINGS.read_text("utf8"))
    store["settings"].update({**OFF, **settings})
    SETTINGS.write_text(json.dumps(store), "utf8")
    at = run.logpos()
    app = subprocess.Popen(
        [EXE], cwd=str(pathlib.Path(EXE).parent),
        env={**os.environ, "LANTY_TEST_TRANSCRIPT": transcript},
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    run.wait(lambda: "Registered handy-keys shortcut" in run.logsince(at), 15)
    time.sleep(1.5)


def page(box, text="", cursor=None):
    query = {"text": text, "at": len(text) if cursor is None else cursor}
    return run.page(box, box + "&" + urllib.parse.urlencode(query))


def shown(h, box):
    return run.field(h, box + "v").replace("_", " ")


def still_in_front(h):
    """The tests press Backspace and paste: never into someone's own window."""
    if u.GetForegroundWindow() != h:
        stop()
        print("STOPPED: another window came to the front")
        raise SystemExit(2)


def dictate(h):
    still_in_front(h)
    run.dictate(before_stop=lambda: still_in_front(h))


def dictated_into(box, text, cursor=None):
    h = page(box, text, cursor)
    try:
        dictate(h)
        time.sleep(0.5)
        return shown(h, box)
    finally:
        run.close(h)


def shake(h, swings=14, width=440):
    for i in range(swings):
        still_in_front(h)
        u.SetCursorPos(600 + (width // 2 if i % 2 else -width // 2), 500)
        time.sleep(0.035)
    u.SetCursorPos(5, 5)
    time.sleep(0.9)


def same(pairs):
    return all(got == want for got, want in pairs), pairs


def t_spacing():
    restart("How are you?")
    return same([
        (dictated_into("a", "Hello."), "Hello. How are you?"),
        (dictated_into("a", "Hello. "), "Hello. How are you?"),
        (dictated_into("a", "I wonder"), "I wonder how are you?"),
        (dictated_into("a", ""), "How are you?"),
        (dictated_into("c", "Hello."), "Hello. How are you?"),
    ])


def t_spacing_mid_sentence():
    restart("This is it.")
    return same([
        (dictated_into("a", "I think and go", 7), "I think this is it and go"),
        (dictated_into("a", "Done.Then go", 5), "Done. This is it. Then go"),
    ])


def t_spacing_off():
    restart("How are you?", smart_spacing=False)
    return same([(dictated_into("a", "Hello."), "Hello.How are you?")])


def t_shake_slots():
    """Right after a paste one action, afterwards the other."""
    restart("Hi there.", shake_after_paste="undo", shake_anytime="paste_last")
    h = page("a")
    try:
        dictate(h)
        time.sleep(0.5)
        pasted = shown(h, "a")
        shake(h)
        undone = shown(h, "a")
        shake(h)
        time.sleep(0.5)
        return same([(pasted, "Hi there."), (undone, ""), (shown(h, "a"), "Hi there.")])
    finally:
        run.close(h)


def t_shake_shortcut():
    restart("x", shake_anytime="shortcut", shake_anytime_shortcut="ctrl+alt+k")
    h = page("a")
    try:
        shake(h)
        return same([(run.field(h, "keys"), "ctrl+alt+k")])
    finally:
        run.close(h)


def t_shake_backspace():
    """One long shake counts once; dragging and small moves don't count."""
    restart("x", shake_anytime="backspace")
    h = page("a", "abcdef")
    try:
        shake(h, swings=50)
        once = shown(h, "a")
        shake(h, width=60)
        small = shown(h, "a")
        run.u.SetCursorPos(600, 500)
        u.mouse_event(2, 0, 0, 0, 0)
        shake(h)
        u.mouse_event(4, 0, 0, 0, 0)
        return same([(once, "abcde"), (small, "abcde"), (shown(h, "a"), "abcde")])
    finally:
        u.mouse_event(4, 0, 0, 0, 0)
        run.close(h)


def t_shake_paste_and_delete():
    restart("x", shake_anytime="paste")
    h = page("a", "ab", 2)
    try:
        run.clip_set("CLIP")
        shake(h)
        pasted = shown(h, "a")
    finally:
        run.close(h)
    restart("x", shake_anytime="delete")
    h = page("a", "abc", 1)
    try:
        shake(h)
        return same([(pasted, "abCLIP"), (shown(h, "a"), "ac")])
    finally:
        run.close(h)


if __name__ == "__main__":
    # Don't fight someone who is using the computer.
    if not run.wait(lambda: run.idle() > 15, 50):
        sys.exit("someone is using this computer; try again later")
    ok = True
    clipboard = run.clip_get()
    window = u.GetForegroundWindow()
    try:
        # Let Edge get its first-run popups out of the way.
        h = run.page("a", "a")
        time.sleep(4)
        run.close(h)
        for name, test in list(globals().items()):
            if not name.startswith("t_") or ONLY and name[2:] not in ONLY:
                continue
            try:
                passed, info = test()
            except Exception as e:
                passed, info = False, repr(e)
            ok &= passed
            print("PASS" if passed else "FAIL", name[2:], info, flush=True)
    finally:
        stop()
        if clipboard is not None:
            run.clip_set(clipboard)
        run.front(window)
        for p in run.procs:
            try:
                p.wait(3)
            except Exception:
                p.kill()
        run.shutil.rmtree(run.profile, ignore_errors=True)
    sys.exit(not ok)
