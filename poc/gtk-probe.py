#!/usr/bin/env python3
"""Mello Phase 0 proxy probe.

Tauri on Linux creates a GTK3 toplevel, so this measures the compositor
behaviour that Tauri will inherit: whether Hyprland honours a requested
top-edge position, whether mapping the window steals keyboard focus, and
whether a resize keeps the top edge anchored.

This is a PROXY for the Tauri probe, not a replacement for it.
"""
import json
import os
import socket
import sys
import time

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GLib, Gtk

SIG = os.environ.get("HYPRLAND_INSTANCE_SIGNATURE", "")
RT = os.environ.get("XDG_RUNTIME_DIR", "/run/user/1000")
SOCK = f"{RT}/hypr/{SIG}/.socket.sock"
TITLE = "Mello GTK Probe"
W, PEEK_H, EXPANDED_H = 360, 64, 480


def hypr(cmd, raw=False):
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
    text = buf.decode(errors="replace")
    return text if raw else json.loads(text)


def focused_class():
    try:
        return hypr("j/activewindow").get("class") or "<none>"
    except Exception:
        return "<error>"


def geometry():
    try:
        for c in hypr("j/clients"):
            if TITLE in c.get("title", ""):
                return {
                    "x": c["at"][0],
                    "y": c["at"][1],
                    "w": c["size"][0],
                    "h": c["size"][1],
                    "floating": c.get("floating"),
                    "mapped": c.get("mapped"),
                    "class": c.get("class"),
                }
    except Exception as exc:
        return {"error": str(exc)}
    return None


class Probe:
    def __init__(self):
        self.t0 = time.time()
        self.focus_before = focused_class()
        self.show_latency = None

        win = Gtk.Window(type=Gtk.WindowType.TOPLEVEL)
        win.set_title(TITLE)
        win.set_decorated(False)
        win.set_resizable(True)
        win.set_keep_above(True)
        win.set_skip_taskbar_hint(True)
        win.set_skip_pager_hint(True)
        win.set_accept_focus(False)
        win.set_focus_on_map(False)
        win.set_default_size(W, PEEK_H)

        screen = win.get_screen()
        visual = screen.get_rgba_visual()
        if visual is not None and screen.is_composited():
            win.set_visual(visual)
        win.set_app_paintable(True)
        win.connect("draw", self.on_draw)

        # Position at top-center of the monitor holding the pointer.
        try:
            mon = hypr("j/monitors")[0]
            x = mon["x"] + (mon["width"] - W) // 2
            y = mon["y"]
        except Exception:
            x, y = 780, 0
        self.asked = (x, y)
        win.move(x, y)

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        label = Gtk.Label(label="Mello Phase 0 proxy probe")
        label.set_margin_top(20)
        box.pack_start(label, True, True, 0)
        win.add(box)

        self.win = win
        self.map_ms = None
        win.connect("map-event", self.on_map)
        backend = Gdk.Display.get_default().get_name() if Gdk.Display.get_default() else "?"
        print(f"[probe] backend={backend}", flush=True)
        print(f"[probe] focus_before={self.focus_before!r} asked=({x},{y}) {W}x{PEEK_H}", flush=True)

    def on_map(self, widget, event):
        self.map_ms = (time.time() - self.t_show) * 1000
        print(f"[probe] MAP_EVENT after {self.map_ms:.1f}ms", flush=True)
        return False

    def on_draw(self, widget, cr):
        cr.set_source_rgba(0.11, 0.11, 0.12, 0.96)
        cr.set_operator(1)
        cr.paint()

    def start(self):
        self.t_show = time.time()
        self.win.show_all()
        GLib.timeout_add(600, self.after_show)

    def after_show(self):
        self.show_latency = (time.time() - self.t_show) * 1000
        g = geometry()
        after = focused_class()
        print(f"[probe] SHOW latency_ms={self.show_latency:.1f} map_to_screen_ms={self.map_ms}", flush=True)
        print(f"[probe] FOCUS {self.focus_before!r} -> {after!r} "
              f"{'NO_STEAL' if after == self.focus_before else 'FOCUS_STOLEN'}", flush=True)
        print(f"[probe] GEOM_AFTER_SHOW {g}", flush=True)
        if g and "x" in g:
            print(f"[probe] POSITION asked=({self.asked[0]},{self.asked[1]}) "
                  f"got=({g['x']},{g['y']}) dx={g['x'] - self.asked[0]} dy={g['y'] - self.asked[1]} "
                  f"{'ANCHOR_HELD' if (g['x'], g['y']) == self.asked else 'POSITION_OVERRIDDEN'}",
                  flush=True)
        self.win.resize(W, EXPANDED_H)
        GLib.timeout_add(700, self.after_resize)
        return False

    def after_resize(self):
        g = geometry()
        after = focused_class()
        print(f"[probe] GEOM_AFTER_RESIZE {g}", flush=True)
        if g and "x" in g and g.get("y") is not None:
            print(f"[probe] RESIZE asked=({self.asked[0]},{self.asked[1]}) {W}x{EXPANDED_H} "
                  f"got=({g['x']},{g['y']}) {g['w']}x{g['h']} "
                  f"dx={g['x'] - self.asked[0]} dy={g['y'] - self.asked[1]} "
                  f"dh={g['h'] - EXPANDED_H}", flush=True)
        print(f"[probe] FOCUS_AFTER_RESIZE {after!r}", flush=True)
        Gtk.main_quit()
        return False


probe = Probe()
GLib.timeout_add(100, probe.start)
Gtk.main()
print("[probe] done", flush=True)
