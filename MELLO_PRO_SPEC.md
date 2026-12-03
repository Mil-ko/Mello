# Mello & Mello Pro — Authoritative AI Product, Architecture & Monetization Spec

**Status:** Active Specification  
**Audience:** Every AI coding agent and developer working on Mello  
**Repository Root:** `/home/miko/Projects/projects/Nook` (`poc/` application)

> **CRITICAL FOR ALL AI AGENTS:**  
> Read this entire document before modifying any UI, window geometry, backend service, or Pro feature in `poc/`.  
> This spec reflects the **actual current product direction** (Top-Center Floating Desktop Control Center) and **supersedes** older corner-panel (`260×362` top-right / `44×44` icon) or React/Tailwind assumptions in `PROJECT_ARCHITECTURE.md` when working in `poc/`.

---

## 1. Non-Negotiable Product Identity & Invariants

Mello is a **tiny floating desktop control center** positioned at the **top-center** of the user's desktop.

1. **One Window Only:** Use ONE borderless, transparent, always-on-top, skip-taskbar Tauri 2 window (`main`). Never spawn separate windows for individual modules, settings, or upgrade prompts.
2. **Two Primary Visual Shapes (Both Rounded Rectangles):**
   - **Collapsed State (`176×30` logical px, `border-radius: 10px`):**
     - A sleek dark charcoal-black rounded rectangle floating at top-center (`edge_offset.y = 8px`).
     - Displays the purple equalizer/wave mark and the brand label **`Mello`** (or `Mello · MM:SS` only when the Focus timer is running).
     - **NEVER** display external browser/tab titles (e.g., YouTube video titles like `"Numa..."`) inside the collapsed bar. It must remain **Mello** when collapsed.
   - **Expanded Control Center (`500×240` logical px, `border-radius: 16px`, configurable & resolution-adaptive):**
     - Floats cleanly at top-center above the user's wallpaper and windows.
     - **NEVER** create a fullscreen window, background dim, or screen overlay.
3. **Technology Stack (Preserve in `poc/`):**
   - **Runtime & Backend:** Tauri 2 + Rust (`poc/src-tauri/src/`).
   - **Frontend:** Plain HTML, CSS, and JavaScript (`poc/src/index.html`, `poc/src/styles.css`, `poc/src/app.js`). Do **not** introduce React, Next.js, Tailwind, or heavy frontend build chains unless explicitly instructed by the user.
   - **Target Desktop:** Hyprland / Wayland on Omarchy Linux (with fallback to Tauri window APIs elsewhere).
4. **Window Lifecycle:**
   - Top-right `×` or `Escape` **collapses** back to the `176×30` **Mello** bar and returns keyboard focus to the previous app.
   - Power button (`Hide to Tray`) **hides** the window (`window.hide()`) without terminating the process; reopen reliably via the System Tray icon/menu or IPC CLI flags (`--show`, `--panel`, `--toggle`).

---

## 2. Current Implemented Baseline (Free Core)

Any AI agent must preserve these working parts before building Pro features on top:

- **Top Bar:** `Apps` pill, active module pill (`Home`, `Music`, etc.), `Search` icon, grouped status cluster (green shield + live battery `%` from `/sys/class/power_supply/BAT*`), quick `Volume` icon, and `×` collapse button.
- **Home View (3-Card Row):**
  1. **Time & Date:** Live local clock (`12h`/`24h` toggle) + formatted date + clock button.
  2. **System:** Live `CPU %` (green bar from `/proc/stat`) and `RAM %` (purple bar from `/proc/meminfo`).
  3. **Weather:** Live/cached weather icon, temperature, and city (`Bole, ET` default, configurable).
- **Bottom Icon Dock:** Compact horizontal scrollable bar of rounded-rectangle icon buttons with hover tooltips and glowing blue (`#0a84ff`) active state. Switching icons swaps `#tab-host` from `<template>` inside the single window.
- **Core Modules Included Today:**
  - `Home`, `Music` (MPRIS via `busctl --user`), `Volume` (PipeWire/PulseAudio via `pactl`), `Clipboard` (`wl-paste` / `wl-copy` + history), `Calculator` (safe recursive-descent parser + tape + keyboard support), `Revenue` (honest local JSON reader), `Focus`, `Tasks`, `Notes`, `Calendar`, `Apps`, `Search`, and `Settings`.

---

## 3. Mello Pro — What to Build Next

All Pro features must fit cleanly inside the compact `500×240` Control Center without breaking its minimal visual density or bloating idle CPU/RAM.

### Pillar A: Desktop & Hyprland Superpowers
- **Global Command Palette (`Super+M` / `Ctrl+K`):** Launch `.desktop` apps, switch open Hyprland windows/workspaces, evaluate quick math, and paste clipboard items directly from Search.
- **Hardware Quick-Toggle Strip:** Brightness slider (`brightnessctl`), Night Light / blue-light slider (`hyprsunset`), Wi-Fi & Bluetooth toggles (`nmcli` / `bluetoothctl`), Do-Not-Disturb (`mako`/`swaync`), and power profile selector (`powerprofilesctl`).
- **Smart Fullscreen & Pin Rules:** Auto-suppress unwanted popups during exclusive fullscreen games/presentations, plus 1-click pin across all workspaces.

### Pillar B: Real Background Engine (Rust + SQLite)
- **SQLite Persistence:** Migrate tasks, notes, focus logs, and clipboard history from WebView `localStorage` to a Rust-owned SQLite database with schema migrations.
- **True Wayland Clipboard Daemon:** Lightweight `wl-paste --watch` service capturing text, links, code snippets, and image thumbnails, with password-manager exclusion (`x-kde-passwordManagerHint`), deduplication, and 1-click **Paste to Active Window**.
- **MPRIS Pro:** Progress bar scrubbing, album art preview, and multi-player selector (Spotify vs. MPV vs. Browser).

### Pillar C: Pro Modules for `500×240`
- **Live Revenue Connectors:** Authenticated local pollers (Stripe, Gumroad, GitHub Sponsors, Lemon Squeezy, Plausible) with tokens stored in the OS keyring (`libsecret`), rendering real MRR, today's revenue, and sparklines.
- **Real Calendar & Meeting Alerts:** Read-only `.ics` / CalDAV / Google Calendar sync in Rust with subtle upcoming-meeting status and 1-click **Join Call**.
- **Focus Automation:** Auto-enable Do-Not-Disturb during Focus sessions, log completed Focus blocks to SQLite, show daily/weekly stats, and optionally mix ambient soundscapes through PipeWire.
- **Power-User Micro-Tools:**
  - Screen Snip -> Clipboard (`grim` + `slurp`)
  - Color Picker -> Hex/RGB (`hyprpicker`)
  - Unit & currency conversions directly inside Calculator.

### Pillar D: Customization & Native Packaging
- **Custom Script / JSON Widgets:** Let users drop JSON/script manifests (`~/.config/com.mello.poc/widgets/*.json`) to add custom Home/module cards (Docker status, server ping, Git PRs, etc.).
- **Dock & Theme Studio:** Reorder/pin dock icons + live **Omarchy Theme Sync** (reading `~/.config/omarchy/current/theme/`).
- **Packaging:** Arch `PKGBUILD` + `systemd --user` service + optional Hyprland keybind setup helper.

---

## 4. Free vs. Pro Feature Matrix

**Rule:** Never cripple or paywall basic local OS controls. Users must love the Free version on day one.

| Area | Free (Core — Forever) | Mello Pro |
| --- | --- | --- |
| **Window & Shell** | Top-center `Mello` collapsed rectangle + `500×240` Control Center, tray, IPC | Global Command Palette, Omarchy Theme Sync, Dock customization |
| **Home** | Clock/Date, CPU/RAM/Battery, Weather | Custom script/JSON Home widgets, multi-location weather |
| **Volume & Media** | Output device, Master/Mic/App sliders, MPRIS play/pause/next/prev | Hardware quick toggles (Brightness, Wi-Fi, BT, Night Light), MPRIS scrubbing & album art |
| **Clipboard** | Manual capture + bounded local history | Background `wl-paste --watch` daemon, unlimited SQLite search, image clips, direct paste |
| **Revenue & Calendar** | Local JSON revenue file, local schedule view | Live API connectors (Stripe/Gumroad/GitHub) + CalDAV/Google `.ics` sync |
| **Productivity** | Calculator, Tasks, Notes, Focus Timer | Unit/currency converter, Focus DND automation, SQLite analytics, Screen Snip & Color Picker |

---

## 5. Pro Licensing & Payment Architecture

### 5.1 Unified Single Binary + Rust Enforcement
- Ship **one unified binary** containing both Free and Pro codepaths. Do not maintain separate Free/Pro repositories or builds.
- Add a Rust `license.rs` module exposing `get_license_status`, `start_pro_trial`, `activate_license_key`, and `deactivate_license`.
- **Rust enforces Pro gates** on Pro backend commands (`save_connector_token`, `sync_calendar`, `run_custom_widget`, etc.); the frontend reads `LicenseState` (`Free`, `Trial { days_left }`, `Pro { tier, key_id }`) to render UI badges accurately.

### 5.2 Offline-First Ed25519 Signed License Keys
- **No phone-home DRM:** When a user purchases Pro, the checkout webhook signs a compact payload (`{ email, tier, issued_at, key_id }`) with your **Ed25519 private key** (kept strictly on your checkout/licensing backend, NEVER in this repo).
- The Mello Rust binary embeds **only the Ed25519 public key** and verifies the signature **100% offline** in microseconds.
- Persist the verified license key locally at `~/.config/com.mello.poc/license.key`.
- *(Optional)*: If enforcing a multi-device cap (e.g., 3 devices), perform a single online activation call during key activation only—never block already-activated offline users.

### 5.3 Pricing & Trial Strategy
- **Primary Offer:** **One-time purchase** (e.g., `$19` personal / `$35` multi-device) with perpetual fallback for the purchased major version + 1 year of updates. Avoid mandatory monthly subscriptions for purely local features.
- **14-Day Frictionless Trial:** Users can start a 14-day local Pro trial in 1 click without entering an email or credit card.

### 5.4 Payment Stack & Checkout Flow
- Use a **Merchant of Record (MoR)** so global VAT/sales tax, invoices, receipts, and chargebacks are handled externally:
  - Recommended options: **Polar.sh**, **Lemon Squeezy**, **Paddle**, or **Gumroad** (verify payout support for the project owner's region before selecting).
- **Checkout Flow (Never inside the `500×240` panel):**
  1. Clicking **Upgrade to Pro** opens the hosted browser checkout URL (`https://mello.app/pro` -> MoR checkout) using the system browser.
  2. Post-checkout shows the License Key and a deep-link button (`mello://activate?key=...`).
  3. Register a `mello://` XDG URI scheme handler so clicking **Activate in Mello** forwards the key over the existing Unix socket (`$XDG_RUNTIME_DIR/mello-poc.sock`) and unlocks Pro immediately—plus keep a manual paste field in **Settings -> License**.

---

## 6. How Mello Asks Users for Payment (UX & Ethics Rules)

Because Mello floats above the user's workspace all day, **nagging destroys trust**. Every AI implementing monetization UI must obey these rules:

1. **Zero-Nag Resting & Home Screen:**
   - **NEVER** render upgrade banners, lock icons, countdown timers, or promotional badges on the collapsed `Mello` rectangle or on the Home cards (`Time & Date`, `System`, `Weather`).
2. **Pull-Based Contextual Prompts Only:**
   - Mark Pro features cleanly with a subtle `PRO` pill inside `Apps`, `Settings`, or the specific Pro module tab.
   - Clicking a locked Pro feature opens a compact, clean card inside the `500×240` panel containing:
     - 1-sentence explanation + 3 bullet points of what Pro unlocks
     - `[Start 14-Day Free Trial]` (when trial is unused)
     - `[Buy Pro · $19 once]` (opens system browser)
     - `[Enter Key]` (inline paste input)
3. **Optional Single Milestone Note:**
   - Only after meaningful usage (e.g., 25 completed Focus sessions or 100 clipboard captures), allow at most one gentle, permanently dismissible footer line inside `Settings` or `Apps`.
4. **Explicit User Trust Promise:**
   - Display clearly in the Upgrade view: *"One-time payment · Works offline · No account required · No telemetry."*
   - **NEVER** collect telemetry, clipboard contents, or personal data without explicit opt-in.

---

## 7. Verification Checklist for Any AI Making Changes

After any change to `poc/`:
1. Run Rust unit tests:
   ```bash
   cd /home/miko/Projects/projects/Nook/poc/src-tauri && cargo test --offline
   ```
2. Verify JavaScript syntax:
   ```bash
   node --check /home/miko/Projects/projects/Nook/poc/src/app.js
   ```
3. Build the release binary (the binary used to run the app):
   ```bash
   cd /home/miko/Projects/projects/Nook/poc/src-tauri && cargo build --release --offline
   ```
4. Verify live Hyprland behavior (when running under Hyprland):
   - Collapsed state maps as floating rounded rectangle `176×30` at top-center (`y=8`) showing **`Mello`** (not browser/YouTube titles).
   - `--panel` expands to `500×240` at top-center (`y=8`).
   - `--hide` hides the window without killing the process, and `--panel` / `--toggle` reopens it cleanly.
