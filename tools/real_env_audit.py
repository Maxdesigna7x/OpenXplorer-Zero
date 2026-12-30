#!/usr/bin/env python3
"""Real-environment audit and exhaustive stress/integrity test for OpenXplorer Zero.

Uses strictly temporary disposable profiles and directories (via `../zero-desktop`
for Mutter headless sessions). Never modifies user data or `/home/randy/Projects/OpenXplorer`.

Usage:
    python3 tools/real_env_audit.py [--json results/real_env_audit.json]
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import stat
import struct
import subprocess as sp
import sys
import tarfile
import tempfile
import time
import urllib.parse
import zipfile
import zlib
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "target/release/openxplorer-zero"
ZERO_DESKTOP = ROOT.parent / "zero-desktop"


# ---------------------------------------------------------------------------
# Helpers for synthetic media generation (no third-party Python packages)
# ---------------------------------------------------------------------------
def make_png_bytes(width: int = 64, height: int = 64, rgb1=(220, 40, 40), rgb2=(40, 90, 220)) -> bytes:
    """Create a valid RGBA PNG in memory using only stdlib zlib + struct."""
    raw = bytearray()
    for y in range(height):
        raw.append(0)  # filter type 0
        for x in range(width):
            c = rgb1 if ((x // 8 + y // 8) % 2 == 0) else rgb2
            raw.extend((c[0], c[1], c[2], 255))

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 6))
        + chunk(b"IEND", b"")
    )


def make_ico_bytes(png_bytes: bytes, width: int = 32, height: int = 32) -> bytes:
    """Wrap a PNG inside a valid Vista+ ICO container."""
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack(
        "<BBBBHHII",
        width if width < 256 else 0,
        height if height < 256 else 0,
        0,
        0,
        1,
        32,
        len(png_bytes),
        6 + 16,
    )
    return header + entry + png_bytes


def read_proc_rss_kib(pid: int) -> int | None:
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        return None
    return None


def read_proc_fds(pid: int) -> int | None:
    try:
        return len(os.listdir(f"/proc/{pid}/fd"))
    except OSError:
        return None


def read_proc_children(pid: int) -> list[int]:
    try:
        raw = Path(f"/proc/{pid}/task/{pid}/children").read_text().strip()
        return [int(x) for x in raw.split()] if raw else []
    except OSError:
        return []


def run_cmd_capture(cmd: list[str], timeout: float = 5.0) -> tuple[int, str, str]:
    try:
        p = sp.run(cmd, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout.strip(), p.stderr.strip()
    except FileNotFoundError:
        return 127, "", "not found"
    except sp.TimeoutExpired:
        return 124, "", "timeout"


# ---------------------------------------------------------------------------
# Phase 1: Non-destructive real Linux environment audit
# ---------------------------------------------------------------------------
def audit_environment() -> dict:
    env_info: dict = {}

    # OS & session
    _, uname, _ = run_cmd_capture(["uname", "-a"])
    env_info["uname"] = uname
    env_info["session"] = {
        "DBUS_SESSION_BUS_ADDRESS": os.environ.get("DBUS_SESSION_BUS_ADDRESS", ""),
        "WAYLAND_DISPLAY": os.environ.get("WAYLAND_DISPLAY", ""),
        "DISPLAY": os.environ.get("DISPLAY", ""),
        "XDG_CURRENT_DESKTOP": os.environ.get("XDG_CURRENT_DESKTOP", ""),
    }

    # Icon themes
    sys_icons = sorted(p.name for p in Path("/usr/share/icons").iterdir()) if Path("/usr/share/icons").is_dir() else []
    local_icons_dir = Path.home() / ".local/share/icons"
    local_icons = sorted(p.name for p in local_icons_dir.iterdir()) if local_icons_dir.is_dir() else []
    rc_gs, gsettings_theme, gs_err = run_cmd_capture(["gsettings", "get", "org.gnome.desktop.interface", "icon-theme"])
    gtk3_ini = Path.home() / ".config/gtk-3.0/settings.ini"
    gtk3_text = gtk3_ini.read_text(errors="replace").strip() if gtk3_ini.is_file() else None
    env_info["icons"] = {
        "system_themes": sys_icons,
        "local_entries": local_icons,
        "gsettings_icon_theme": gsettings_theme if rc_gs == 0 else f"ERROR: {gs_err}",
        "gtk3_settings_ini": gtk3_text,
    }

    # System tools
    tools_spec = [
        ("ffmpeg", ["ffmpeg", "-version"]),
        ("rsvg-convert", ["rsvg-convert", "--version"]),
        ("tar", ["tar", "--version"]),
        ("7z", ["7z", "i"]),
        ("xdg-terminal-exec", ["xdg-terminal-exec", "--help"]),
        ("xdg-email", ["xdg-email", "--version"]),
        ("mutter", ["mutter", "--version"]),
        ("wl-copy", ["wl-copy", "--version"]),
        ("wl-paste", ["wl-paste", "--version"]),
        ("gio", ["gio", "--version"]),
        ("orca", ["orca", "--version"]),
    ]
    tools: dict = {}
    for name, cmd in tools_spec:
        path = shutil.which(name)
        if not path:
            tools[name] = {"installed": False, "path": None, "version": None}
            continue
        rc, out, err = run_cmd_capture(cmd, timeout=3.0)
        first = (out or err).splitlines()[0].strip() if (out or err) else ""
        if name == "7z":
            lines = [ln.strip() for ln in (out or err).splitlines() if ln.strip()]
            first = lines[0] if lines else ""
        tools[name] = {"installed": True, "path": path, "version": first, "rc": rc}

    # gvfsd is usually in /usr/lib/gvfsd or /usr/libexec/gvfsd
    gvfsd_path = shutil.which("gvfsd") or next(
        (str(p) for p in [Path("/usr/lib/gvfsd"), Path("/usr/lib/gvfs/gvfsd"), Path("/usr/libexec/gvfsd")] if p.is_file()),
        None,
    )
    gvfs_mounts_dir = Path("/usr/share/gvfs/mounts")
    tools["gvfsd"] = {
        "installed": gvfsd_path is not None,
        "path": gvfsd_path,
        "backends": sorted(p.name for p in gvfs_mounts_dir.iterdir()) if gvfs_mounts_dir.is_dir() else [],
    }
    env_info["tools"] = tools

    # Accessibility bus, session D-Bus, portals
    rc_a11y, a11y_addr, a11y_err = run_cmd_capture(
        ["gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus", "--method", "org.a11y.Bus.GetAddress"],
        timeout=3.0,
    )
    rc_names, names_out, _ = run_cmd_capture(
        ["gdbus", "call", "--session", "--dest", "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus", "--method", "org.freedesktop.DBus.ListNames"],
        timeout=3.0,
    )
    interesting_bus = []
    if rc_names == 0:
        for token in names_out.split("'"):
            if any(k in token.lower() for k in ("a11y", "portal", "gvfs", "filemanager", "mutter", "document")):
                interesting_bus.append(token)
    portals_dir = Path("/usr/share/xdg-desktop-portal/portals")
    env_info["dbus_and_portals"] = {
        "a11y_bus_available": rc_a11y == 0,
        "a11y_bus_address": a11y_addr if rc_a11y == 0 else a11y_err,
        "active_services": sorted(set(interesting_bus)),
        "installed_portal_files": sorted(p.name for p in portals_dir.iterdir()) if portals_dir.is_dir() else [],
    }

    # Real mounts/drives (read-only)
    rc_m, m_out, m_err = run_cmd_capture(["gio", "mount", "-l"], timeout=5.0)
    env_info["gio_mount_list"] = {
        "rc": rc_m,
        "output": m_out if rc_m == 0 else m_err,
    }
    return env_info


# ---------------------------------------------------------------------------
# Phase 2: GTK-free dependency verification
# ---------------------------------------------------------------------------
def audit_dependencies() -> dict:
    assert EXE.is_file(), f"Binary not found: {EXE}"
    rc_ldd, ldd_out, ldd_err = run_cmd_capture(["ldd", str(EXE)], timeout=10.0)
    rc_tree, tree_out, tree_err = run_cmd_capture(
        ["cargo", "tree", "--offline", "--locked", "--prefix", "none", "-e", "normal,build"],
        timeout=20.0,
    )
    rc_core, core_out, core_err = run_cmd_capture(
        ["cargo", "tree", "--offline", "--locked", "-p", "ox-core", "--prefix", "none", "-e", "normal,build"],
        timeout=20.0,
    )

    forbidden_ldd = [
        ln.strip()
        for ln in ldd_out.splitlines()
        if any(bad in ln.lower() for bad in ("libgtk", "libgdk", "libadwaita", "libwebkit", "not found"))
    ]
    forbidden_crates = [
        ln.strip()
        for ln in tree_out.splitlines()
        if any(ln.lower().startswith(bad) for bad in ("gtk", "gdk", "libadwaita", "webkit"))
    ]
    forbidden_core = [
        ln.strip()
        for ln in core_out.splitlines()
        if any(
            ln.lower().startswith(bad)
            for bad in ("gtk", "gdk", "libadwaita", "webkit", "wayland", "x11", "ox-app", "randy-wayland", "openxplorer-zero", "winit")
        )
    ]

    ok = (
        rc_ldd == 0
        and rc_tree == 0
        and rc_core == 0
        and not forbidden_ldd
        and not forbidden_crates
        and not forbidden_core
    )
    return {
        "ok": ok,
        "binary_size_bytes": EXE.stat().st_size,
        "ldd_libs_count": len(ldd_out.splitlines()),
        "forbidden_ldd": forbidden_ldd,
        "forbidden_crates": forbidden_crates,
        "forbidden_core": forbidden_core,
        "errors": [e for e in (ldd_err, tree_err, core_err) if e and "warning" not in e.lower()],
    }


# ---------------------------------------------------------------------------
# Phase 3 (inside zero-desktop): Real-world stress & integrity scenarios
# ---------------------------------------------------------------------------
def run_inside_desktop(result_path: Path) -> None:
    from gi.repository import Gio, GLib

    assert os.environ.get("WAYLAND_DISPLAY", "").startswith("zero-pair-"), "Must run inside zero-desktop"
    assert os.environ.get("HOME") == os.environ.get("XDG_RUNTIME_DIR"), "Expected isolated HOME == XDG_RUNTIME_DIR"

    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    rd_name = "org.gnome.Mutter.RemoteDesktop"
    rd_path = "/org/gnome/Mutter/RemoteDesktop"

    def rd_call(path, iface, method, args=None):
        return bus.call_sync(rd_name, path, iface, method, args, None, Gio.DBusCallFlags.NONE, 4000, None).unpack()

    (session,) = rd_call(rd_path, rd_name, "CreateSession")
    rd_call(session, rd_name + ".Session", "Start")

    def send(keys: list[int], delay: float = 0.08):
        for down, seq in [(True, keys), (False, keys[::-1])]:
            for code in seq:
                rd_call(session, rd_name + ".Session", "NotifyKeyboardKeycode", GLib.Variant("(ub)", (code, down)))
        time.sleep(delay)

    def paste_text(text: str):
        sp.run(["wl-copy", "--type", "text/plain;charset=utf-8"], input=text, text=True, check=True, timeout=4)
        time.sleep(0.08)
        send([29, 47], delay=0.12)  # Ctrl+V

    # Attach virtual keyboard before opening any client
    send([42], delay=0.1)

    home = Path(os.environ["HOME"])
    trace_file = home / "ox_audit_trace.log"

    @contextmanager
    def launch(*args, extra_env: dict | None = None, use_gvfs: bool = False):
        env = dict(os.environ, OX_TRACE="1")
        if not use_gvfs:
            env["GIO_USE_VFS"] = "local"
        if extra_env:
            env.update(extra_env)
        with trace_file.open("w") as out, sp.Popen([str(EXE), *[str(a) for a in args]], env=env, stderr=out) as proc:
            def expect(substr: str, timeout_s: float = 8.0, match_any: bool = False):
                deadline = time.monotonic() + timeout_s
                while time.monotonic() < deadline:
                    if proc.poll() is not None:
                        raise AssertionError(f"Process exited early ({proc.returncode}) waiting for {substr!r}:\n{trace_file.read_text()[-800:]}")
                    text = trace_file.read_text()
                    if match_any:
                        if substr in text:
                            return text
                    else:
                        lines = [ln for ln in text.splitlines() if ln.startswith(("tabs=", "panel=", "tab="))]
                        if lines and substr in " ".join(lines[-2:]):
                            return lines[-1]
                    time.sleep(0.04)
                raise AssertionError(f"Timeout waiting for {substr!r}. Tail:\n{trace_file.read_text()[-900:]}")

            def wait_cond(cond, label: str, timeout_s: float = 6.0):
                deadline = time.monotonic() + timeout_s
                while time.monotonic() < deadline:
                    if proc.poll() is not None:
                        raise AssertionError(f"Process exited early ({proc.returncode}) waiting for {label}")
                    if cond():
                        return
                    time.sleep(0.04)
                raise AssertionError(f"Timeout waiting for condition: {label}. Tail:\n{trace_file.read_text()[-600:]}")

            try:
                time.sleep(0.25)
                yield proc, expect, wait_cond
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=4)
                    except sp.TimeoutExpired:
                        proc.kill()
                        proc.wait()

    results: dict = {"scenarios": {}}

    def run_scenario(name: str, fn):
        t0 = time.monotonic()
        try:
            detail = fn()
            results["scenarios"][name] = {
                "status": "PASS",
                "elapsed_s": round(time.monotonic() - t0, 3),
                "detail": detail,
            }
            print(f"[PASS] {name} ({results['scenarios'][name]['elapsed_s']}s)", flush=True)
        except Exception as exc:
            results["scenarios"][name] = {
                "status": "FAIL",
                "elapsed_s": round(time.monotonic() - t0, 3),
                "error": repr(exc),
            }
            print(f"[FAIL] {name}: {exc!r}", flush=True)

    # ------------------------------------------------------------------
    # Scenario A: Complex Unicode, emojis, leading/trailing spaces, quotes, #, %, ?
    # ------------------------------------------------------------------
    def scenario_unicode():
        d = home / "unicode_🧪_#%_?"
        d.mkdir()
        tricky_names = [
            'café_ñ_漢_🚀 #1 %20 ?q "doble" \'simple\'.txt',
            "  espacio inicio.txt",
            "espacio final.txt  ",
            "кириллица_العربية_日本語.md",
        ]
        for nm in tricky_names:
            (d / nm).write_text(f"payload:{nm}", encoding="utf-8")
        (d / "carpeta_Ω_🔥_#%?").mkdir()

        target = d / tricky_names[0]
        with launch("--select", target) as (proc, expect, wait_cond):
            expect("rows=5 selected=1")
            # Copy URI and verify percent-encoding of #, %, ?, spaces, UTF-8
            send([29, 46], delay=0.15)  # Ctrl+C
            uri_list = sp.check_output(["wl-paste", "--type", "text/uri-list"], text=True, timeout=4).strip()
            first_uri = uri_list.splitlines()[0].strip()
            assert first_uri.startswith("file:///"), f"Expected file:// URI, got {first_uri!r}"
            decoded_path = urllib.parse.unquote(urllib.parse.urlparse(first_uri).path)
            assert decoded_path == str(target), f"Decoded URI path mismatch: {decoded_path!r} != {str(target)!r}"
            assert "%23" in first_uri and "%25" in first_uri and "%3F" in first_uri, f"Special chars not percent-encoded: {first_uri!r}"

            # Rename tricky file via F2 + paste
            renamed_name = "renombrado_🎉_#2_%25_?.txt"
            renamed_path = d / renamed_name
            send([60], delay=0.12)  # F2
            paste_text(renamed_name)
            send([28], delay=0.15)  # Enter
            wait_cond(lambda: renamed_path.is_file() and not target.exists(), "unicode rename")

            # Undo (Ctrl+Z) + confirm
            send([29, 44], delay=0.12)
            send([28], delay=0.15)
            wait_cond(lambda: target.is_file() and not renamed_path.exists(), "unicode undo rename")

            # Redo (Ctrl+Y) + confirm
            send([29, 21], delay=0.12)
            send([28], delay=0.15)
            wait_cond(lambda: renamed_path.is_file() and not target.exists(), "unicode redo rename")
            assert renamed_path.read_text(encoding="utf-8") == f"payload:{tricky_names[0]}"

        return {
            "files_created": len(tricky_names) + 1,
            "uri_encoded_ok": True,
            "sample_uri": first_uri,
            "rename_undo_redo_ok": True,
        }

    # ------------------------------------------------------------------
    # Scenario B: Large folder (5,000 files) + recursive search with facets
    # ------------------------------------------------------------------
    def scenario_large_folder_and_facets():
        root = home / "large_5000"
        root.mkdir()
        old_ts = time.time() - 10 * 86400  # 10 days ago
        now_ts = time.time()

        # 4,900 small old .bin files directly in root (tests flat large listing!)
        for i in range(4900):
            p = root / f"item_{i:04d}.bin"
            p.write_bytes(b"0123456789")  # 10 bytes
            os.utime(p, (old_ts, old_ts))

        # 10 subdirectories with 10 files each = 100 files in subdirs (total 5,000 files):
        # - 30 old docs (>50 bytes): .txt / .md
        # - 15 today docs (>50 bytes): .txt
        # - 5 today .bin (>50 bytes)
        # - 50 old small .bin (10 bytes)
        # Expected facet counts across all 5,000 files:
        #   kind:docs                -> 45
        #   size:>50                 -> 50
        #   modified:today           -> 20
        #   kind:docs modified:today -> 15
        for sub_idx in range(10):
            sub = root / f"sub_{sub_idx:02d}"
            sub.mkdir()
            for j in range(10):
                idx = sub_idx * 10 + j
                if idx < 30:
                    p = sub / f"doc_old_{idx:02d}.md"
                    p.write_bytes(b"D" * 200)
                    os.utime(p, (old_ts, old_ts))
                elif idx < 45:
                    p = sub / f"doc_today_{idx:02d}.txt"
                    p.write_bytes(b"T" * 200)
                    os.utime(p, (now_ts, now_ts))
                elif idx < 50:
                    p = sub / f"big_today_{idx:02d}.bin"
                    p.write_bytes(b"B" * 200)
                    os.utime(p, (now_ts, now_ts))
                else:
                    p = sub / f"small_old_{idx:02d}.bin"
                    p.write_bytes(b"0123456789")
                    os.utime(p, (old_ts, old_ts))
            os.utime(sub, (old_ts, old_ts))

        t_open = time.monotonic()
        with launch(root) as (proc, expect, _):
            expect("rows=4910", timeout_s=15.0)
            list_time_ms = round((time.monotonic() - t_open) * 1000, 1)
            rss_after_list = read_proc_rss_kib(proc.pid)

            facet_results = {}
            for query, expected_rows in [
                ("kind:docs", 45),
                ("size:>50", 50),
                ("modified:today", 20),
                ("kind:docs modified:today", 15),
            ]:
                t_q = time.monotonic()
                send([29, 33], delay=0.12)  # Ctrl+F
                paste_text(query)
                send([28], delay=0.15)  # Enter
                expect(f"rows={expected_rows}", timeout_s=12.0)
                facet_results[query] = {
                    "expected": expected_rows,
                    "elapsed_ms": round((time.monotonic() - t_q) * 1000, 1),
                }
                send([1], delay=0.12)  # Esc back to folder
                expect("rows=4910", timeout_s=10.0)

            rss_after_search = read_proc_rss_kib(proc.pid)

        return {
            "total_files": 5000,
            "root_entries": 4910,
            "initial_list_ms": list_time_ms,
            "rss_after_list_kib": rss_after_list,
            "rss_after_search_kib": rss_after_search,
            "facets": facet_results,
        }

    # ------------------------------------------------------------------
    # Scenario C: Thumbnails (PNG, JPEG, ICO, SVG, ffmpeg video, custom-icon, folder preview)
    # ------------------------------------------------------------------
    def scenario_thumbnails():
        tdir = home / "thumbs_test"
        tdir.mkdir()

        png_bytes = make_png_bytes(96, 96, (220, 40, 40), (40, 140, 230))
        (tdir / "photo.png").write_bytes(png_bytes)

        # JPEG via ffmpeg
        sp.run(
            ["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=128x96:duration=0.1", "-frames:v", "1", str(tdir / "photo.jpg")],
            check=True,
            timeout=10,
        )

        # ICO with embedded PNG
        ico_png = make_png_bytes(32, 32, (30, 200, 90), (240, 200, 30))
        (tdir / "app.ico").write_bytes(make_ico_bytes(ico_png, 32, 32))

        # SVG
        (tdir / "vector.svg").write_text(
            '<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96">'
            '<rect width="96" height="96" rx="16" fill="#2563eb"/>'
            '<circle cx="48" cy="48" r="28" fill="#facc15"/></svg>',
            encoding="utf-8",
        )

        # Video via ffmpeg
        sp.run(
            ["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "color=red:size=320x240:duration=2", "-c:v", "mpeg4", str(tdir / "clip.mp4")],
            check=True,
            timeout=15,
        )

        # Folder with 2 images for folder preview composition
        f_prev = tdir / "folder_preview"
        f_prev.mkdir()
        (f_prev / "a.png").write_bytes(make_png_bytes(64, 64, (240, 80, 30), (255, 220, 60)))
        (f_prev / "b.png").write_bytes(make_png_bytes(64, 64, (40, 200, 140), (30, 90, 220)))

        # Folder with .directory Icon=
        f_dotdir = tdir / "folder_dotdir_icon"
        f_dotdir.mkdir()
        icon_file = home / "custom_folder_icon.png"
        icon_file.write_bytes(make_png_bytes(64, 64, (180, 40, 220), (255, 160, 20)))
        (f_dotdir / ".directory").write_text(f"[Desktop Entry]\nIcon={icon_file}\n", encoding="utf-8")

        # Folder with GVfs metadata::custom-icon (via gio set)
        f_gvfs = tdir / "folder_custom_gio"
        f_gvfs.mkdir()
        icon_uri = Gio.File.new_for_path(str(icon_file)).get_uri()
        rc_set, _, err_set = run_cmd_capture(["gio", "set", "-t", "string", str(f_gvfs), "metadata::custom-icon", icon_uri], timeout=4.0)
        rc_info, info_out, _ = run_cmd_capture(["gio", "info", "-a", "metadata::custom-icon", str(f_gvfs)], timeout=4.0)
        gvfs_custom_icon_persisted = rc_set == 0 and rc_info == 0 and "metadata::custom-icon" in info_out

        # Open in Grid view so all thumbnails (PNG, JPG, ICO, SVG, MP4, folder previews, custom icons) are decoded & painted
        snap_ppm = home / "thumbs_grid.ppm"
        # First open without ZERO_SNAPSHOT to switch to Grid view and wait for async thumbnails
        # Set view.json to Grid directly or press Ctrl+Shift+1 (keycode 2)
        with launch(tdir, use_gvfs=True) as (proc, expect, _):
            expect("rows=8")
            send([29, 42, 2], delay=0.2)  # Ctrl+Shift+1 -> View::Grid
            time.sleep(2.5)  # allow async ffmpeg, rsvg-convert, image, folder preview workers to finish
            assert proc.poll() is None, "Process crashed while decoding thumbnails"
            children = read_proc_children(proc.pid)
            rss_kib = read_proc_rss_kib(proc.pid)

        # Also capture a snapshot in Grid view (persisted in view.json)
        with launch(tdir, use_gvfs=True, extra_env={"ZERO_SNAPSHOT": str(snap_ppm)}) as (proc, expect, _):
            proc.wait(timeout=10)
            assert proc.returncode == 0, f"Snapshot run failed: {proc.returncode}"
        assert snap_ppm.is_file() and snap_ppm.stat().st_size > 100_000, "Snapshot PPM missing or too small"

        return {
            "items_tested": 8,
            "gvfs_custom_icon_set_rc": rc_set,
            "gvfs_custom_icon_err": err_set if rc_set != 0 else None,
            "gvfs_custom_icon_persisted": gvfs_custom_icon_persisted,
            "lingering_children": children,
            "rss_kib": rss_kib,
            "snapshot_bytes": snap_ppm.stat().st_size,
        }

    # ------------------------------------------------------------------
    # Scenario D: Integrity operations (create, rename, duplicate, mixed conflict,
    #             undo/redo, trash+restore, symlink, permissions, ZIP, TAR)
    # ------------------------------------------------------------------
    def scenario_integrity_ops():
        w = home / "integrity_ops"
        w.mkdir()
        alpha = w / "alpha.txt"
        alpha.write_text("contenido-alfa-123", encoding="utf-8")

        # 1. Create folder, rename, undo, redo, duplicate
        with launch("--select", alpha) as (proc, expect, wait_cond):
            expect("rows=1 selected=1")

            # Duplicate (Ctrl+D -> keycode 32)
            send([29, 32], delay=0.2)
            wait_cond(lambda: len(list(w.glob("alpha*.txt"))) == 2, "duplicate alpha.txt")
            dup_file = next(p for p in w.glob("alpha*.txt") if p != alpha)
            assert dup_file.read_text(encoding="utf-8") == "contenido-alfa-123"

            # Create folder (Ctrl+Shift+N -> [29, 42, 49])
            send([29, 42, 49], delay=0.12)
            paste_text("carpeta_nueva")
            send([28], delay=0.15)
            new_dir = w / "carpeta_nueva"
            wait_cond(lambda: new_dir.is_dir(), "create folder")

            # Rename alpha.txt -> beta.txt, Undo, Redo
            # Re-select alpha.txt by restarting or navigating; let's just rename via fresh launch below for determinism
        with launch("--select", alpha) as (proc, expect, wait_cond):
            expect("selected=1")
            send([60], delay=0.12)  # F2
            paste_text("beta.txt")
            send([28], delay=0.15)
            beta = w / "beta.txt"
            wait_cond(lambda: beta.is_file() and not alpha.exists(), "rename to beta.txt")
            send([29, 44], delay=0.12); send([28], delay=0.15)  # Undo
            wait_cond(lambda: alpha.is_file() and not beta.exists(), "undo rename")
            send([29, 21], delay=0.12); send([28], delay=0.15)  # Redo
            wait_cond(lambda: beta.is_file() and not alpha.exists(), "redo rename")

        # 2. Mixed conflict (KeepBoth, Skip, Replace with confirmation)
        c_src = home / "conflict_src"
        c_dst = home / "conflict_dst"
        c_src.mkdir()
        c_dst.mkdir()
        for nm in ("a.txt", "b.txt", "c.txt", "d.txt"):
            (c_src / nm).write_text("nuevo")
            if nm != "d.txt":
                (c_dst / nm).write_text("viejo")
        with launch("--select", c_src / "a.txt", c_dst / "a.txt") as (proc, expect, wait_cond):
            expect("tabs=2 panes=1 rows=4 selected=1")
            send([29, 30], delay=0.1)  # Ctrl+A
            expect("rows=4 selected=4")
            send([29, 46], delay=0.12)  # Ctrl+C
            send([29, 15], delay=0.12)  # Ctrl+Tab -> c_dst
            expect("rows=3 selected=1")
            send([29, 47], delay=0.15)  # Ctrl+V
            expect("panel=Ya existen elementos")
            for _ in range(3):
                send([108], delay=0.08)  # Down to "Comparar archivos"
            send([28], delay=0.12)
            expect("panel=Comparar archivos · 1 de 3")
            send([28], delay=0.12)  # 1: Skip (a.txt stays viejo)
            expect("panel=Comparar archivos · 2 de 3")
            send([108], delay=0.08); send([28], delay=0.12)  # 2: KeepBoth (b.txt + b (2).txt)
            expect("panel=Comparar archivos · 3 de 3")
            send([108], delay=0.08); send([108], delay=0.08); send([28], delay=0.12)  # 3: Replace (c.txt)
            expect("panel=Confirmar transferencia")
            send([108], delay=0.08); send([28], delay=0.15)  # Confirm replace
            wait_cond(lambda: len(list(c_dst.iterdir())) == 5, "mixed conflict resolution")
            got = {p.name: p.read_text() for p in c_dst.iterdir()}
            assert got == {"a.txt": "viejo", "b.txt": "viejo", "b (2).txt": "nuevo", "c.txt": "nuevo", "d.txt": "nuevo"}, got

        # 3. Symlink (--panel new-link)
        with launch("--panel", "new-link", "--select", beta) as (proc, expect, wait_cond):
            expect("selected=1")
            send([28], delay=0.15)
            link_path = w / "Enlace a beta.txt"
            wait_cond(lambda: link_path.is_symlink() and link_path.resolve() == beta.resolve(), "symlink creation")

        # 4. Permissions (--panel permissions -> 0600)
        with launch("--panel", "permissions", "--select", beta) as (proc, expect, wait_cond):
            expect("panel=Permisos")
            send([28], delay=0.1)
            send([7], delay=0.08); send([11], delay=0.08); send([11], delay=0.08)  # 6, 0, 0
            send([28], delay=0.15)
            wait_cond(lambda: stat.S_IMODE(beta.stat().st_mode) == 0o600, "chmod 0600")

        # 5. ZIP compression + extraction
        with launch("--select", beta) as (proc, expect, wait_cond):
            expect("selected=1")
            send([29, 42, 44], delay=0.15)  # Ctrl+Shift+Z -> Edit::Compress
            paste_text("paquete_prueba.zip")
            send([28], delay=0.2)
            zip_out = w / "paquete_prueba.zip"
            wait_cond(lambda: zip_out.is_file(), "ZIP creation")
            with zipfile.ZipFile(zip_out) as zf:
                assert zf.read("beta.txt") == b"contenido-alfa-123"

        with launch("--select", zip_out) as (proc, expect, wait_cond):
            expect("selected=1")
            send([29, 42, 18], delay=0.15)  # Ctrl+Shift+E -> Edit::Extract
            paste_text("extraido_zip")
            send([28], delay=0.2)
            ext_file = w / "extraido_zip" / "beta.txt"
            wait_cond(lambda: ext_file.is_file() and ext_file.read_text() == "contenido-alfa-123", "ZIP extraction")

        # 6. TAR compression (.tar.gz via Ctrl+Shift+Z) + verification
        with launch("--select", beta) as (proc, expect, wait_cond):
            expect("selected=1")
            send([29, 42, 44], delay=0.15)  # Ctrl+Shift+Z
            paste_text("paquete_prueba.tar.gz")
            send([28], delay=0.2)
            tar_out = w / "paquete_prueba.tar.gz"
            wait_cond(lambda: tar_out.is_file(), "TAR.GZ creation")
            with tarfile.open(tar_out, "r:gz") as tf:
                names = tf.getnames()
                assert any(n.endswith("beta.txt") for n in names), names
                member = next(m for m in tf.getmembers() if m.name.endswith("beta.txt"))
                assert tf.extractfile(member).read() == b"contenido-alfa-123"

        # 7. Trash + Restore via GVfs (filter by name in case earlier conflict-replace trashed a file)
        trash_target = w / "para_papelera.txt"
        trash_target.write_text("restaurame", encoding="utf-8")
        with launch("--select", trash_target, use_gvfs=True) as (proc, expect, wait_cond):
            expect("selected=1")
            send([111], delay=0.15)  # Delete
            send([28], delay=0.2)  # Confirm trash
            wait_cond(lambda: not trash_target.exists(), "move to trash")

        with launch("trash:///", use_gvfs=True) as (proc, expect, wait_cond):
            expect('locations=Some(("trash:///",', timeout_s=8.0)
            send([29, 33], delay=0.12)  # Ctrl+F inside trash:///
            paste_text("para_papelera")
            send([28], delay=0.15)
            expect('locations=Some(("trash:///", 1,', timeout_s=8.0)
            send([28], delay=0.15)  # Open restore prompt
            send([28], delay=0.2)   # Confirm restore
            wait_cond(lambda: trash_target.is_file() and trash_target.read_text() == "restaurame", "restore from trash")

        return {
            "duplicate_ok": True,
            "create_folder_ok": True,
            "rename_undo_redo_ok": True,
            "mixed_conflict_ok": True,
            "symlink_ok": True,
            "permissions_0600_ok": True,
            "zip_compress_extract_ok": True,
            "tar_gz_compress_ok": True,
            "trash_restore_ok": True,
        }

    try:
        run_scenario("unicode_and_special_chars", scenario_unicode)
        run_scenario("large_5000_and_search_facets", scenario_large_folder_and_facets)
        run_scenario("thumbnails_and_folder_previews", scenario_thumbnails)
        run_scenario("integrity_operations", scenario_integrity_ops)
    finally:
        rd_call(session, rd_name + ".Session", "Stop")

    result_path.write_text(json.dumps(results, indent=2, ensure_ascii=False), encoding="utf-8")


# ---------------------------------------------------------------------------
# Phase 4: 5 consecutive open/close cycles inside zero-desktop with GVFS_DISABLE_FUSE=1
# ---------------------------------------------------------------------------
def run_cycles_inside_desktop(result_path: Path) -> None:
    assert os.environ.get("WAYLAND_DISPLAY", "").startswith("zero-pair-")
    home = Path(os.environ["HOME"])
    work = home / "cycles_dir"
    work.mkdir()
    for i in range(40):
        (work / f"file_{i:02d}.txt").write_text(f"cycle test {i}\n")

    cycles = []
    trace_file = home / "cycle_trace.log"

    # Record pre-existing PIDs (e.g. user's own openxplorer-zero on the real desktop)
    def matching_pids() -> set[int]:
        rc_ps, ps_out, _ = run_cmd_capture(["pgrep", "-f", "openxplorer-zero|rsvg-convert"], timeout=3.0)
        if rc_ps != 0:
            return set()
        pids = set()
        for ln in ps_out.splitlines():
            try:
                pid = int(ln.strip())
                cmd = Path(f"/proc/{pid}/cmdline").read_bytes().decode(errors="replace")
                if "real_env_audit" not in cmd and "pgrep" not in cmd:
                    pids.add(pid)
            except (ValueError, OSError):
                pass
        return pids

    baseline_pids = matching_pids()

    for i in range(1, 6):
        env = dict(os.environ, OX_TRACE="1", GVFS_DISABLE_FUSE="1")
        t0 = time.monotonic()
        with trace_file.open("w") as out, sp.Popen([str(EXE), str(work)], env=env, stderr=out) as proc:
            deadline = time.monotonic() + 8.0
            listed = False
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    break
                if "rows=40" in trace_file.read_text():
                    listed = True
                    break
                time.sleep(0.03)
            elapsed_ms = round((time.monotonic() - t0) * 1000, 1)
            rss_kib = read_proc_rss_kib(proc.pid)
            fds = read_proc_fds(proc.pid)
            children_during = read_proc_children(proc.pid)
            maps = Path(f"/proc/{proc.pid}/maps").read_text() if proc.poll() is None else ""
            gtk_in_maps = [lib for lib in ("libgtk", "libgdk-", "libadwaita", "libwebkit") if lib in maps]
            proc.terminate()
            try:
                rc = proc.wait(timeout=4)
            except sp.TimeoutExpired:
                proc.kill()
                rc = proc.wait()

        time.sleep(0.15)
        lingering = sorted(matching_pids() - baseline_pids)
        cycles.append({
            "cycle": i,
            "listed_ok": listed,
            "elapsed_ms": elapsed_ms,
            "rss_kib": rss_kib,
            "open_fds": fds,
            "children_during": children_during,
            "gtk_in_maps": gtk_in_maps,
            "exit_code": rc,
            "lingering_procs": lingering,
        })
        print(f"[CYCLE {i}/5] listed={listed} {elapsed_ms}ms rss={rss_kib}KiB fds={fds} gtk={gtk_in_maps} lingering={len(lingering)}", flush=True)

    rss_values = [c["rss_kib"] for c in cycles if c["rss_kib"] is not None]
    summary = {
        "ok": all(c["listed_ok"] and not c["gtk_in_maps"] and not c["lingering_procs"] for c in cycles),
        "cycles": cycles,
        "rss_min_kib": min(rss_values) if rss_values else None,
        "rss_max_kib": max(rss_values) if rss_values else None,
        "rss_delta_kib": (rss_values[-1] - rss_values[0]) if len(rss_values) >= 2 else 0,
    }
    result_path.write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8")


# ---------------------------------------------------------------------------
# Top-level entrypoint
# ---------------------------------------------------------------------------
def main() -> int:
    parser = argparse.ArgumentParser(description="Real-environment audit for OpenXplorer Zero")
    parser.add_argument("--inside-desktop", type=Path, default=None, help=argparse.SUPPRESS)
    parser.add_argument("--inside-cycles", type=Path, default=None, help=argparse.SUPPRESS)
    parser.add_argument("--json", type=Path, default=None, help="Optional path to write JSON report")
    args = parser.parse_args()

    if args.inside_desktop is not None:
        run_inside_desktop(args.inside_desktop)
        return 0
    if args.inside_cycles is not None:
        run_cycles_inside_desktop(args.inside_cycles)
        return 0

    if not EXE.is_file():
        print(f"ERROR: Release binary not found at {EXE}", file=sys.stderr)
        return 2
    if not ZERO_DESKTOP.is_file():
        print(f"ERROR: zero-desktop harness not found at {ZERO_DESKTOP}", file=sys.stderr)
        return 2

    report: dict = {"timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z")}

    print("=== Phase 1: Real Linux Environment Audit ===", flush=True)
    report["environment"] = audit_environment()
    print(f"  Icon theme (gsettings): {report['environment']['icons']['gsettings_icon_theme']}", flush=True)
    print(f"  A11y bus: {report['environment']['dbus_and_portals']['a11y_bus_available']}", flush=True)

    print("=== Phase 2: GTK-Free Dependency Verification ===", flush=True)
    report["dependencies"] = audit_dependencies()
    print(f"  GTK-free OK: {report['dependencies']['ok']} (ldd={report['dependencies']['ldd_libs_count']} libs)", flush=True)

    with tempfile.TemporaryDirectory(prefix="ox-real-audit-") as tmpdir:
        tmp = Path(tmpdir)
        desktop_json = tmp / "desktop_results.json"
        cycles_json = tmp / "cycles_results.json"

        print("=== Phase 3: Real-World Scenarios in zero-desktop ===", flush=True)
        # IMPORTANT: Do NOT wrap zero-desktop in flock; zero-desktop acquires .bench.lock internally.
        p1 = sp.run([str(ZERO_DESKTOP), sys.executable, str(Path(__file__).resolve()), "--inside-desktop", str(desktop_json)], timeout=180)
        if desktop_json.is_file():
            report["desktop_scenarios"] = json.loads(desktop_json.read_text(encoding="utf-8"))
        else:
            report["desktop_scenarios"] = {"error": f"zero-desktop exited with {p1.returncode} without writing results"}

        print("=== Phase 4: 5 Consecutive Open/Close Cycles (GVFS_DISABLE_FUSE=1) ===", flush=True)
        p2 = sp.run([str(ZERO_DESKTOP), sys.executable, str(Path(__file__).resolve()), "--inside-cycles", str(cycles_json)], timeout=120)
        if cycles_json.is_file():
            report["stability_cycles"] = json.loads(cycles_json.read_text(encoding="utf-8"))
        else:
            report["stability_cycles"] = {"error": f"zero-desktop cycles exited with {p2.returncode} without writing results"}

    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")

    # Determine overall pass/fail
    scenarios = report.get("desktop_scenarios", {}).get("scenarios", {})
    all_scenarios_ok = bool(scenarios) and all(v.get("status") == "PASS" for v in scenarios.values())
    all_ok = bool(
        report["dependencies"].get("ok")
        and all_scenarios_ok
        and report.get("stability_cycles", {}).get("ok")
    )
    print("\n=== SUMMARY ===", flush=True)
    print(f"  Dependencies GTK-free: {'PASS' if report['dependencies'].get('ok') else 'FAIL'}", flush=True)
    for k, v in scenarios.items():
        print(f"  Scenario {k}: {v.get('status')} ({v.get('elapsed_s')}s)", flush=True)
    print(f"  5-Cycle Stability: {'PASS' if report.get('stability_cycles', {}).get('ok') else 'FAIL'}", flush=True)
    print(f"  OVERALL: {'PASS' if all_ok else 'FAIL'}", flush=True)
    return 0 if all_ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
