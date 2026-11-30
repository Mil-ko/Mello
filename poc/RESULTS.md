# Phase 0 findings — Hyprland / Wayland

Status: **partial**. Measured 2026-11-29 on the primary development
machine. The Rust/Tauri build could not be completed (see Blockers), so
items 1–3 were measured with a GTK3 proxy. **Tauri was never run.**

## Environment

| Component | Value |
| --- | --- |
| Compositor | Hyprland 0.56.2, session `wayland`, `wayland-1` |
| Monitors | `eDP-1` 1920x1080 at (0,0) focused; `HDMI-A-1` 1920x1080 at (1200,0) |
| GTK | 3.24.52 (Tauri's Linux window backend) |
| webkit2gtk | 2.54.1 present |
| Rust | not installed at probe time; rustup install still running |
| `gtk-layer-shell` | **absent**, and `sudo` requires a password |

## Method

Tauri on Linux creates a GTK3 toplevel, so `poc/gtk-probe.py` measures the
compositor behaviour Tauri will inherit. Requested state: 360x64,
top-centre of the focused monitor at `(780,0)`, undecorated, always on
top, skip-taskbar, `set_accept_focus(False)`, `set_focus_on_map(False)`.
A second script, `poc/anchor-move.py`, kept a window mapped so an external
actor could try to reposition it.

Focus was read from `hyprctl activewindow -j`; geometry was read from
`hyprctl clients -j`, i.e. what the compositor actually applied.

## Results

| # | Capability | Expected | Measured | Verdict |
| --- | --- | --- | --- | --- |
| 1 | Window maps, undecorated | appears | mapped in ~27 ms | **PASS** |
| 2 | Position at top-centre | `(780,0)` | `(216,108)` Wayland, `(240,132)` XWayland, `(264,156)` third run | measured on a GTK3 proxy (Hyprland overrides the requested top-edge position and size) |
| 3 | Show without stealing focus | no focus steal | `chromium` -> `gtk-probe.py` on both backends; `focusHistoryID=0` | measured on a GTK3 proxy (mapping still stole focus on both backends) |
| 4 | Resize keeping the top edge | 360x480 at `(780,0)` | unmeasured — probe relied on `set_resizable`, and size negotiation overrode it | **UNMEASURED** |
| 5 | Global shortcut | fires without focus | not attempted | **UNTESTED** |
| 6 | Pointer poll cost | low | `j/cursorpos` round trip ~14 ms including Python startup; not isolated | **PARTIAL** |

Requested window size was also overridden: `768x459` measured where
`360x64` was asked, in three separate runs and on both backends.

## Conclusions

1. **A plain toplevel cannot satisfy the anchor requirement on Hyprland.**
   On Wayland a client cannot position a toplevel at all (the protocol has
   no position field), and XWayland did not help. The compositor also
   overrode the requested size. This is not a Tauri limitation that a
   different API call will fix.
2. **Focus was stolen on map** even with both GTK focus hints set, on
   both backends. The doc's §4.3 and D4 promise the opposite.
3. At least one of these mechanisms is therefore **required**, and the
   choice is a decision for the product owner:
   - **`gtk-layer-shell`** — an overlay-layer surface with
     `keyboard-interactivity: none`, which is the supported way to get a
     positioned, non-focusable panel on wlroots compositors. Needs the
     system package (root) and a Rust crate.
   - **Hyprland window rules** — `float`, `move`, `size`,
     `noinitialfocus` keyed to Mello's window class. Ships as documented
     configuration rather than as code, and is per-compositor.
4. `hyprctl dispatch` on this build takes Lua syntax (`hl.dispatch(...)`),
   not the older `dispatch movewindowpixel ...` form, so a
   "reposition after map" workaround costs more than expected.

## Blockers

- **Rust toolchain download:** ~35 KB/s; 81 MB fetched, install still
  running when the session ended.
- **crates.io:** ~10 KB/s, and large crate fetches timed out entirely. A
  Tauri build pulls several hundred megabytes of crates, so the real
  Tauri probe cannot run on this network tonight.
- **`gtk-layer-shell`:** absent, and installing it needs `sudo` with a
  password, which this session does not have.
