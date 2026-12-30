#!/usr/bin/env python3
"""Capture PNG screenshots of OpenXplorer Zero for visual parity inspection."""
import os
import subprocess as sp
import time
from pathlib import Path
from gi.repository import Gio, GLib

assert os.environ.get("WAYLAND_DISPLAY", "").startswith("zero-pair-")

ROOT = Path(__file__).parent.resolve().parent
EXE = ROOT / "target/release/openxplorer-zero"
OUT = ROOT / "results/parity_shots"
OUT.mkdir(parents=True, exist_ok=True)

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
NAME = "org.gnome.Mutter.RemoteDesktop"
PATH = "/org/gnome/Mutter/RemoteDesktop"


def call(path, iface, method, args=None):
    return bus.call_sync(
        NAME, path, iface, method, args, None, Gio.DBusCallFlags.NONE, 4000, None
    ).unpack()


(session,) = call(PATH, NAME, "CreateSession")
call(session, NAME + ".Session", "Start")


def send(keys, delay=0.07):
    for down, codes in [(True, keys), (False, keys[::-1])]:
        for code in codes:
            call(
                session,
                NAME + ".Session",
                "NotifyKeyboardKeycode",
                GLib.Variant("(ub)", (code, down)),
            )
    time.sleep(delay)


def pointer(method, signature, values, delay=0.05):
    call(session, NAME + ".Session", method, GLib.Variant(signature, values))
    time.sleep(delay)


def scroll_steps(steps):
    pointer("NotifyPointerAxisDiscrete", "(ui)", (0, int(steps)), delay=0.08)


send([42])

home = Path(os.environ["HOME"])
fixture = home / "CustomIconsDemo"
fixture.mkdir(exist_ok=True)
for fname, icon_name in [
    ("audios", "multimedia-audio-player"),
    ("videos", "org.videolan.VLC"),
    ("documentos", "application-vnd.google-apps.document"),
    ("programas", "application-x-ms-dos-executable"),
    ("imagenes", "image-viewer"),
    ("comprimidos", "application-vnd.ms-cab-compressed"),
]:
    d = fixture / fname
    d.mkdir(exist_ok=True)
    (d / ".directory").write_text(f"[Desktop Entry]\nIcon={icon_name}\n")

# Force grid view + 110% text size for realistic parity shots
cfg = home / "openxplorer-zero"
cfg.mkdir(exist_ok=True)
(cfg / "options.json").write_text('{"text_size":110}')
(cfg / "view.json").write_text('{"default_view":["Grid","Name",false,false,false],"zoom":2}')


def snap(name: str, actions=None, delay_ms=1100):
    out_file = OUT / f"{name}.png"
    env = dict(
        os.environ,
        GIO_USE_VFS="local",
        GVFS_REMOTE_VOLUME_MONITOR_IGNORE="1",
        ZERO_SNAPSHOT=str(out_file),
        ZERO_SNAPSHOT_DELAY=str(delay_ms),
    )
    p = sp.Popen([EXE, str(fixture)], env=env, stdout=sp.DEVNULL, stderr=sp.DEVNULL)
    try:
        time.sleep(0.35)
        if actions:
            actions()
        p.wait(timeout=8)
    finally:
        if p.poll() is None:
            p.terminate()
            p.wait(3)
    assert out_file.exists(), f"missing {out_file}"
    print(f"CAPTURED {out_file}", flush=True)


try:
    # 1. Custom folder icons in Grid view
    snap("custom_icons_grid", delay_ms=1200)

    # 2. Settings General (cat 0)
    snap("settings_0_general", lambda: send([29, 51]), delay_ms=1000)

    # 3. Settings Appearance (cat 1)
    def open_cat(n):
        def _act():
            send([29, 51])
            for _ in range(n):
                send([108])
        return _act

    snap("settings_1_appearance", open_cat(1), delay_ms=1100)

    # 4. Settings Appearance scrolled down (verify ZERO overlap with top tab bar)
    def open_appearance_scrolled():
        send([29, 51])
        send([108])
        pointer("NotifyPointerMotionRelative", "(dd)", (-2000.0, -2000.0))
        pointer("NotifyPointerMotionRelative", "(dd)", (600.0, 350.0))
        scroll_steps(6)

    snap("settings_1_appearance_scrolled", open_appearance_scrolled, delay_ms=1400)

    # 5. Settings Files & folders (cat 2)
    snap("settings_2_files", open_cat(2), delay_ms=1100)

    # 6. Settings Confirmations (cat 4)
    snap("settings_4_confirmations", open_cat(4), delay_ms=1100)

    # 7. Settings Search (cat 5)
    snap("settings_5_search", open_cat(5), delay_ms=1200)

    # 8. Settings Default apps (cat 6)
    snap("settings_6_defaults", open_cat(6), delay_ms=1200)
finally:
    call(session, NAME + ".Session", "Stop")
