#!/usr/bin/env python3
"""Maps one undecorated toplevel and reports its real geometry for a few
seconds, so an external actor can reposition it with `hyprctl dispatch`
and we can see whether the compositor honours that.
"""
import json
import os
import socket
import time

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import GLib, Gtk

SIG = os.environ.get("HYPRLAND_INSTANCE_SIGNATURE", "")
RT = os.environ.get("XDG_RUNTIME_DIR", "/run/user/1000")
SOCK = f"{RT}/hypr/{SIG}/.socket.sock"
TITLE = "Mello Anchor Probe"
LINGER_MS = int(os.environ.get("PROBE_LINGER_MS", "7000"))


def hypr(cmd):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.settimeout(0.5)
    s.connect(SOCK)
    s.sendall(cmd.encode())
    buf = b""
    while True:
        try:
            d = s.recv(65536)
        except socket.timeout:
            break
        if not d:
            break
        buf += d
    s.close()
    return json.loads(buf.decode(errors="replace"))


def self_client():
    try:
        for c in hypr("j/clients"):
            if c.get("title") == TITLE:
                return c
    except Exception:
        return None
    return None


def report(tag):
    c = self_client()
    if not c:
        print(f"[anchor] {tag} not-found", flush=True)
        return
    print(
        f"[anchor] {tag} addr={c.get('address')} at=({c['at'][0]},{c['at'][1]}) "
        f"size={c['size'][0]}x{c['size'][1]} floating={c.get('floating')} "
        f"fullscreen={c.get('fullscreen')} focus={c.get('focusHistoryID')}",
        flush=True,
    )


win = Gtk.Window(type=Gtk.WindowType.TOPLEVEL)
win.set_title(TITLE)
win.set_decorated(False)
win.set_resizable(True)
win.set_keep_above(True)
win.set_skip_taskbar_hint(True)
win.set_accept_focus(False)
win.set_focus_on_map(False)
win.set_default_size(360, 64)
win.move(780, 0)
win.add(Gtk.Label(label="anchor probe"))
win.show_all()

GLib.timeout_add(400, lambda: (report("t+400ms asked(780,0)"), False)[1])
GLib.timeout_add(2000, lambda: (report("t+2000ms after external move"), False)[1])
GLib.timeout_add(3500, lambda: (report("t+3500ms"), False)[1])
GLib.timeout_add(LINGER_MS, lambda: (Gtk.main_quit(), False)[1])
Gtk.main()
print("[anchor] done", flush=True)
