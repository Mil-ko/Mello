# Mello --- Project Architecture

**Document type:** Project architecture and implementation guide\
**Product:** Mello\
**Status:** Initial implementation baseline\
**Primary platforms:** Windows, macOS, Linux\
**Primary goal:** Give an AI coding agent one consistent source of truth
for building Mello without inventing features, changing the architecture,
or creating conflicting implementations.

------------------------------------------------------------------------

## 1. Product definition

Mello is a lightweight desktop productivity companion that lives at a
configurable anchor on the top edge of the screen. It stays out of the
user's way and becomes available when the user moves the pointer to its
activation anchor, uses a global shortcut, or deliberately opens it from
the system tray.

Mello is not a conventional full-screen task manager and is not a bundle
of unrelated mini-apps. Its defining experience is the combination of:

1.  Fast access through a screen-edge anchor interaction.
2.  One universal capture field that accepts unstructured input.
3.  Connected productivity tools that share data and context.
4.  A small, unobtrusive interface that does not interrupt the user's
    current work.

**Product promise:** "Capture anything, start working, never leave the
app you're in."

### 1.1 Product principles

-   **Anchor-first:** The anchor interaction is the primary entry point,
    not an optional shortcut to a conventional dashboard.
-   **Local-first:** Core features must work without an account or
    internet connection.
-   **Connected, not bundled:** Tasks, notes, focus sessions, and
    clipboard items should work together.
-   **Fast and unobtrusive:** Avoid unnecessary animations, blocking
    dialogs, notifications, and background work.
-   **Privacy-conscious:** Clipboard collection must be transparent,
    controllable, and easy to pause or exclude.
-   **Cross-platform:** Maintain one shared product experience while
    using native operating-system integrations where required.
-   **Honest functionality:** Do not present mock, simulated, or
    nonfunctional controls as completed features.

------------------------------------------------------------------------

## 2. Target platforms and technology decisions

### 2.1 Initial platforms

The initial product targets desktop operating systems:

-   Windows
-   macOS
-   Linux

Mobile and web applications are not part of the initial release. Do not
build mobile or web versions unless the product owner explicitly changes
the scope.

### 2.2 Technology stack

Use this stack unless a documented technical blocker is discovered and
approved:

  -----------------------------------------------------------------------
  Area                    Technology              Responsibility
  ----------------------- ----------------------- -----------------------
  Desktop runtime         Tauri 2                 Native desktop
                                                  application shell,
                                                  windows, packaging,
                                                  permissions and IPC

  Native/backend layer    Rust                    OS integration,
                                                  application services,
                                                  secure local operations
                                                  and commands

  Frontend                React with JavaScript   User interface and
                                                  interaction

  Frontend language       JavaScript (`.jsx`)     Do not introduce
                                                  TypeScript unless
                                                  explicitly approved

  Styling                 Tailwind CSS            Shared visual system
                                                  and responsive layouts

  UI state                Zustand                 Frontend interaction
                                                  and application state

  Local database          SQLite                  Persistent local
                                                  application data

  Database access         Rust-side SQLite layer  Database ownership,
                                                  queries, migrations and
                                                  transactions

  Serialization           JSON over Tauri         Frontend/backend
                          commands/events         communication
  -----------------------------------------------------------------------

Do not add a remote backend, cloud database, authentication provider,
analytics service, or AI provider to the MVP.

### 2.3 Architecture choice

Use a **Tauri desktop application with a React frontend and Rust native
layer**.

The React frontend must not directly implement operating-system-specific
behavior. The Rust layer owns native desktop integration and exposes a
stable application interface to React.

Some OS capabilities differ. Do not assume that one implementation works
identically on Windows, macOS, and Linux. Put platform-specific behavior
behind interfaces and implement/test each platform separately.

### 2.4 Required technical validation

Before committing to the complete MVP, build a small technical proof of
concept that verifies these capabilities on each target OS:

1.  Create a transparent or appropriately styled borderless window.
2.  Keep the Mello window above normal application windows.
3.  Position the window relative to the selected monitor and activation
    anchor.
4.  Detect pointer proximity to the activation area without requiring
    Mello to be focused.
5.  Show and hide the window without stealing focus unnecessarily.
6.  Register and unregister a global keyboard shortcut.
7.  Create a system tray icon and menu.
8.  Read clipboard changes using a platform-appropriate mechanism.
9.  Behave sensibly with multiple monitors, display scaling, fullscreen
    applications, and different desktop environments.

If a capability cannot be implemented reliably on a platform, document
the limitation and propose a fallback. Do not silently claim full
support.

------------------------------------------------------------------------

## 3. Scope

### 3.1 MVP features

The MVP consists only of the following product capabilities.

#### A. Anchor activation and floating panel

-   User chooses an activation anchor: top-left, top-center, or
    top-right. The default is top-center.
-   The application detects pointer entry into the activation area
    around that anchor.
-   A configurable dwell delay prevents accidental activation.
-   Mello opens a compact floating strip in the Peek state.
-   The strip expands into the compact panel on deliberate interaction.
-   The panel can be pinned open.
-   The panel closes or returns to its compact state when the pointer
    leaves, according to the interaction rules.
-   A global shortcut and system tray command provide alternative ways
    to open Mello.
-   The user can disable anchor activation.
-   Fullscreen and presentation behavior must be considered so Mello
    does not unexpectedly interrupt the user.

#### B. Universal capture

One input field is the default entry point for capturing information.

Examples:

-   `Call Sara tomorrow at 5pm` --- candidate reminder or task with a
    due date.
-   `Finish report #work !high` --- task with project/category and
    priority metadata.
-   `Remember the deployment command` --- note.
-   Plain text --- saved as an inbox item or note when intent is
    unclear.

Rules:

-   The user must not need to choose a tool before typing.
-   Parsing must never silently discard the original text.
-   If intent is ambiguous, save the content safely as an inbox item and
    let the user classify it.
-   Natural-language date parsing may be added incrementally. Do not
    invent unsupported parsing behavior.
-   AI-based parsing is not required for the MVP. Deterministic local
    parsing is acceptable for clearly supported patterns.

#### C. Tasks

-   Create, edit, complete, reopen, and delete tasks.
-   Support a title, optional description, status, priority, due date,
    and creation/update timestamps.
-   Support basic lists or categories.
-   Universal Capture can create tasks.
-   A focus session can be associated with a task.
-   No recurring tasks, subtasks, complex project management, or team
    collaboration in the MVP.

#### D. Focus timer

-   Start, pause, resume, and stop a focus session.
-   Support work sessions and user-started breaks with configurable
    durations (Decision D9).
-   Allow a session to be linked to a task.
-   Store completed sessions locally.
-   Provide a simple daily focus summary.
-   Timer state must be managed reliably if the UI is hidden or the app
    is temporarily inactive. Do not rely only on a React component being
    mounted.

#### E. Clipboard history

-   Capture clipboard text changes while clipboard monitoring is
    enabled.
-   Display recent captured text items.
-   Copy a saved item back to the clipboard.
-   Convert a clipboard item into a task or note.
-   Provide pause, clear-history, and retention controls.
-   Start with a bounded history (for example, the most recent 50
    items).
-   Do not collect clipboard content when monitoring is disabled.
-   Do not intentionally capture passwords or secrets. Provide a clear
    way to pause monitoring and exclude applications where the OS allows
    reliable detection.
-   Do not promise perfect password-manager detection across all
    platforms.

### 3.2 Explicitly out of scope for MVP

Do not implement these in the initial MVP:

-   Cloud sync or user accounts.
-   Paid subscriptions, license validation, or payment processing.
-   AI assistant, AI planner, or paid AI usage.
-   Calendar integrations or event creation.
-   Website or application blocking.
-   Advanced insights and productivity scoring.
-   Habit tracking, streaks, or gamification.
-   Voice capture or transcription.
-   OCR and screenshot understanding.
-   Markdown knowledge base or advanced note linking.
-   Integrations with GitHub, Linear, Notion, Slack, Todoist, Google
    Calendar, or Outlook.
-   Plugin marketplace or public extension API.
-   Team features or shared workspaces.
-   Per-application context profiles.
-   Freelancer invoicing and timesheets.
-   Developer utility collection such as JSON formatter, regex tester,
    or UUID generator.

These may be considered after the core experience is proven. Do not add
them because they appear in brainstorming notes.

------------------------------------------------------------------------

## 4. User experience and interaction rules

### 4.1 Window states

Mello uses exactly one native window (Decision D4). That window has
clearly defined states:

1.  **Hidden:** Mello is running but the window is not visible. No
    rendering, polling, or timer work runs in the frontend while hidden.
2.  **Peek:** A strip approximately 64px high, attached to the top edge
    at the configured activation anchor. It contains the universal
    capture field and, when a session is active, the focus timer status.
    Nothing else. Peek is the default result of anchor activation.
3.  **Expanded:** The same window, resized to a compact card of
    approximately 360x480. It contains the capture field, tasks, focus
    controls, and recent clipboard items as scrollable sections. It
    remains a compact panel, not a dashboard.
4.  **Pinned:** The window stays expanded and visible until the user
    unpins or closes it.
5.  **Settings:** A view rendered inside the same window. Mello does not
    open a second window for settings.

Do not create additional states without a clear product requirement.

### 4.2 Activation behavior

Mello supports three activation anchors on the top edge of the selected
monitor: **top-left**, **top-center**, and **top-right**. The default is
**top-center**. The anchor is chosen in settings.

-   Pointer entry into the activation area around the configured anchor
    starts a dwell timer.
-   The panel must not appear immediately on every accidental pointer
    pass.
-   If the pointer leaves before the dwell delay expires, cancel
    activation.
-   Once the delay expires, show the **Peek** state. Peek always comes
    first; hover activation never jumps directly to Expanded.
-   Typing in the capture field, clicking the strip, or using the global
    shortcut expands the window to Expanded.
-   Pinning prevents automatic dismissal.
-   A presentation/fullscreen suppression setting is required rather
    than optional: the top edge is where fullscreen applications place
    their own controls.
-   The activation area and dwell delay should be configurable.
-   Resizing between Peek and Expanded preserves the configured anchor:
    the window stays attached to the top edge of its monitor and keeps
    its horizontal alignment, so it grows downward and never drifts.

### 4.3 Focus and dismissal

-   Avoid stealing keyboard focus when showing a passive peek.
-   When the user clicks the capture field or another interactive
    control, focus it normally.
-   Do not dismiss the panel while the user is interacting with it.
-   Do not dismiss a pinned panel because the pointer leaves.
-   Escape may dismiss an unpinned panel, but must not discard unsaved
    input.
-   Preserve in-progress capture text if the panel closes unexpectedly.

### 4.4 Interface structure

The primary panel should prioritize:

1.  Universal capture input.
2.  Current or next priority tasks.
3.  Focus timer and linked task.
4.  Recent clipboard items.
5.  Inline task and note detail; no full views and no router.
6.  Settings access.

The panel must remain compact. Do not turn the anchor panel into a
large dashboard.

------------------------------------------------------------------------

## 5. High-level architecture

Use a layered architecture with strict ownership boundaries.

``` text
┌──────────────────────────────────────────────────────┐
│                    Desktop OS                        │
│ Windows / macOS / Linux                              │
└──────────────────────────┬───────────────────────────┘
                           │
┌──────────────────────────▼───────────────────────────┐
│                  Tauri Desktop Shell                 │
│ Window lifecycle · Tray · Permissions · Packaging    │
└──────────────────────────┬───────────────────────────┘
                           │
┌──────────────────────────▼───────────────────────────┐
│                    Rust Application                  │
│                                                      │
│  ┌───────────────┐  ┌─────────────────────────────┐  │
│  │ OS Adapters   │  │ Application Services       │  │
│  │ Anchor input  │  │ Capture · Tasks · Focus    │  │
│  │ Window control│  │ Clipboard · Settings       │  │
│  │ Hotkeys       │  │ Validation · Coordination  │  │
│  │ Clipboard     │  └──────────────┬──────────────┘  │
│  └───────────────┘                 │                 │
│                          ┌─────────▼──────────────┐  │
│                          │ Repository / Data      │  │
│                          │ SQLite · Migrations    │  │
│                          └────────────────────────┘  │
└──────────────────────────┬───────────────────────────┘
                           │ Tauri commands / events
┌──────────────────────────▼───────────────────────────┐
│                  React Frontend                      │
│                                                      │
│  Views · Components · Zustand Stores · UI Services   │
│                                                      │
│  Capture · Tasks · Focus · Clipboard · Settings     │
└──────────────────────────────────────────────────────┘
```

### 5.1 Frontend responsibilities

React owns:

-   Rendering and view switching inside the single Mello window.
-   Input validation for immediate user feedback.
-   UI-only state such as open menus, active tabs, and temporary form
    values.
-   Displaying data returned by Rust.
-   Calling documented Tauri commands.
-   Subscribing to documented application events.
-   Accessibility and keyboard interaction within the UI.

React does not own:

-   Persistent database access.
-   OS-level pointer monitoring.
-   Global shortcuts.
-   Native window lifecycle decisions.
-   Background clipboard monitoring.
-   The authoritative focus timer clock.
-   Platform-specific permissions.
-   Window geometry or visibility decisions. React may request a state
    change through a documented command; `WindowController` performs it.

While the window is Hidden, React must suspend non-essential work: no
timer ticks, no polling loops, no animation frames. Values shown in the
timer are recomputed from authoritative backend state when the window
becomes visible again (Decision D4).

### 5.2 Rust responsibilities

Rust owns:

-   Application startup and shutdown.
-   Native window creation, positioning, visibility, resizing, and
    always-on-top behavior. `WindowController` is the only owner of
    window geometry and lifecycle.
-   Anchor activation and pointer proximity monitoring where supported.
-   Global shortcuts.
-   System tray integration.
-   Clipboard monitoring and clipboard writes.
-   Focus timer lifecycle and time calculations.
-   SQLite access and migrations.
-   Business rules and data validation.
-   OS-specific adapters.
-   Events sent to the frontend.

### 5.3 Database ownership

Only the Rust backend may read or write the SQLite database.

The React frontend must never open the SQLite file directly or contain
SQL queries. All persistent operations go through application commands
and Rust services.

------------------------------------------------------------------------

## 6. Suggested project structure

Use a simple structure. Do not create folders for hypothetical future
features.

``` text
mello/
├── src/
│   ├── app/
│   │   ├── App.jsx
│   │   └── providers.jsx
│   ├── components/
│   │   ├── layout/
│   │   ├── capture/
│   │   ├── tasks/
│   │   ├── focus/
│   │   ├── clipboard/
│   │   └── ui/
│   ├── features/
│   │   ├── capture/
│   │   ├── tasks/
│   │   ├── focus/
│   │   ├── clipboard/
│   │   └── settings/
│   ├── stores/
│   │   ├── appStore.js
│   │   ├── taskStore.js
│   │   └── focusStore.js
│   ├── services/
│   │   └── desktopApi.js
│   ├── styles/
│   │   └── index.css
│   └── main.jsx
│
├── src-tauri/
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   ├── commands/
│   │   ├── services/
│   │   ├── repositories/
│   │   ├── models/
│   │   ├── platform/
│   │   │   ├── mod.rs
│   │   │   ├── windows/
│   │   │   ├── macos/
│   │   │   └── linux/
│   │   ├── window/
│   │   ├── events/
│   │   └── database/
│   │       └── migrations/
│   ├── capabilities/
│   ├── icons/
│   └── tauri.conf.json
│
├── docs/
│   ├── PROJECT_ARCHITECTURE.md
│   └── decisions/
│
├── tests/
├── package.json
└── README.md
```

This is a starting structure, not a reason to create empty files for
every listed path immediately. Add a module when its responsibility is
being implemented.

------------------------------------------------------------------------

## 7. Core domain model

Use stable IDs and timestamps. Store timestamps in UTC in the database
and convert to the user's local timezone for display.

### 7.1 Task

Fields:

-   `id`: unique identifier.
-   `title`: required text.
-   `description`: optional text.
-   `status`: `open` or `completed`.
-   `priority`: `low`, `normal`, or `high`.
-   `list_id`: optional list/category reference.
-   `due_at`: optional UTC timestamp.
-   `created_at`: UTC timestamp.
-   `updated_at`: UTC timestamp.
-   `completed_at`: optional UTC timestamp.

### 7.2 Note

Fields:

-   `id`: unique identifier.
-   `title`: optional text.
-   `content`: required text.
-   `created_at`: UTC timestamp.
-   `updated_at`: UTC timestamp.

### 7.3 Capture item

Fields:

-   `id`: unique identifier.
-   `raw_text`: original user input; never discard it during parsing.
-   `detected_type`: `task`, `note`, or `inbox`. The MVP never creates
    reminders (Decision D7).
-   `status`: `unprocessed` or `processed`.
-   `created_at`: UTC timestamp.
-   `converted_entity_id`: optional ID of the created task or note.

If parsing is uncertain, retain the capture as an inbox item. Do not
silently guess.

### 7.4 Focus session

Fields:

-   `id`: unique identifier.
-   `task_id`: optional task reference.
-   `kind`: `work` or `break`.
-   `status`: `running`, `paused`, `completed`, or `cancelled`.
-   `started_at`: UTC timestamp.
-   `segment_started_at`: UTC timestamp of the current running segment;
    null while paused.
-   `ended_at`: optional UTC timestamp.
-   `planned_duration_seconds`: integer.
-   `elapsed_seconds`: integer.
-   `created_at`: UTC timestamp.

The backend is authoritative for timer state. Persist enough information
to recover correctly after the window is hidden or the application
restarts.

### 7.5 Clipboard item

Fields:

-   `id`: unique identifier.
-   `content`: captured text.
-   `content_hash`: used to avoid duplicate consecutive entries.
-   `captured_at`: UTC timestamp.
-   `source_app`: optional application identifier when reliably
    available.
-   `is_pinned`: boolean, reserved for a later version unless needed by
    the MVP.

Apply a bounded retention policy. Do not store clipboard images or files
in the MVP.

### 7.6 Settings

Store user preferences locally, including:

-   Activation enabled/disabled.
-   Activation anchor: `top_left`, `top_center`, or `top_right`
    (default `top_center`).
-   Dwell delay.
-   Global shortcut.
-   Theme.
-   Clipboard monitoring enabled/disabled.
-   Clipboard history limit.
-   Presentation/fullscreen suppression preference where supported.
-   Focus and break durations.

Use migrations for schema changes. Do not modify an existing database
schema without a migration.

------------------------------------------------------------------------

## 8. Frontend/backend communication

Create one frontend API module (`desktopApi.js`) that wraps all Tauri
command calls and event subscriptions.

Do not scatter raw `invoke()` calls throughout components.

Use clear command names, such as:

-   `get_app_settings`
-   `update_app_settings`
-   `create_task`
-   `list_tasks`
-   `update_task`
-   `complete_task`
-   `delete_task`
-   `create_note`
-   `list_notes`
-   `process_capture`
-   `start_focus_session`
-   `pause_focus_session`
-   `resume_focus_session`
-   `stop_focus_session`
-   `get_focus_state`
-   `list_clipboard_items`
-   `copy_clipboard_item`
-   `clear_clipboard_history`

Use events for backend-originated changes, such as:

-   `window-state-changed`
-   `focus-state-changed`
-   `clipboard-item-captured`
-   `settings-changed`

Rules:

-   Commands perform explicit operations and return structured success
    data or errors.
-   Events communicate changes that happen independently of a frontend
    request.
-   Do not use events as a replacement for database queries.
-   Validate command input in Rust even if React also validates it.
-   Return useful error messages without exposing secrets or internal
    stack traces to the UI.
-   Keep the command contract documented and stable.

------------------------------------------------------------------------

## 9. Important behavior flows

### 9.1 Universal capture flow

1.  User opens Mello.
2.  User enters text in the universal capture field.
3.  React sends the original text to the Rust capture service.
4.  Rust validates the input and applies supported deterministic
    parsing.
5.  If confidently recognized, Rust creates the corresponding task or
    note.
6.  If ambiguous, Rust saves an inbox capture without losing the
    original text.
7.  Rust returns the result type and created record.
8.  React displays a concise confirmation and updates the relevant view.

### 9.2 Focus session linked to a task

1.  User selects a task.
2.  User starts a focus session.
3.  React calls `start_focus_session` with the task ID and selected
    duration.
4.  Rust validates the task and creates the session.
5.  Rust owns the timer lifecycle and calculates elapsed time.
6.  The frontend displays the current state using backend updates.
7.  On completion or stop, Rust persists the final session state.
8.  The task remains unchanged unless the user explicitly completes it.

### 9.3 Clipboard capture flow

1.  Clipboard monitoring is enabled in settings.
2.  The platform adapter detects a clipboard change.
3.  Rust checks whether monitoring is still enabled and applies
    deduplication and retention rules.
4.  Rust stores eligible text content.
5.  Rust emits `clipboard-item-captured`.
6.  React updates the visible history.
7.  The user can copy the item or convert it into a task or note.

### 9.4 Anchor activation flow

1.  The native platform adapter monitors the pointer or receives an
    equivalent supported signal.
2.  It detects entry into the configured activation area.
3.  It starts the dwell delay.
4.  Leaving the area cancels the pending activation.
5.  Completing the delay requests the window controller to show the peek
    state.
6.  User interaction can expand or pin the panel.
7.  The window controller handles dismissal according to the current
    state.

Do not implement pointer polling in React. The operating-system
interaction belongs in the native layer.

------------------------------------------------------------------------

## 10. Cross-platform implementation rules

Create platform interfaces before implementing OS-specific behavior.

Examples of responsibilities:

-   `AnchorMonitor`: reports entry/exit from the configured activation
    area.
-   `WindowController`: shows, hides, positions, and pins the Mello
    window.
-   `ShortcutManager`: registers and unregisters global shortcuts.
-   `ClipboardMonitor`: observes supported clipboard changes.
-   `TrayController`: creates and updates the system tray menu.

The shared application services should call these interfaces rather than
contain Windows/macOS/Linux conditionals everywhere.

Platform adapters may use different APIs and may have different
limitations. Keep those differences isolated and documented.

### Linux considerations

Linux desktop environments and display servers can expose different
capabilities. Validate the actual target environments. Do not assume
global pointer monitoring, global shortcuts, or window positioning
behave identically under every Wayland compositor and X11 environment.

### macOS considerations

Some global input and accessibility-related behaviors may require
user-granted permissions. Explain permission requests clearly and
request only what is necessary.

### Windows considerations

Validate multiple monitors, display scaling, fullscreen behavior,
startup behavior, window focus, and global shortcut conflicts.

------------------------------------------------------------------------

## 11. Security and privacy requirements

-   Keep user productivity data local in the MVP.
-   Do not transmit tasks, notes, or clipboard contents to external
    services.
-   Do not add telemetry without explicit product approval and clear
    disclosure.
-   Do not log clipboard content.
-   Do not store secrets in source code or configuration committed to
    version control.
-   Restrict Tauri capabilities to the minimum required by each window.
-   Validate and sanitize all data crossing the frontend/backend
    boundary.
-   Use parameterized database queries.
-   Handle database errors without corrupting existing user data.
-   Provide a clear way to disable and clear clipboard history.
-   Do not silently enable clipboard monitoring during onboarding.

------------------------------------------------------------------------

## 12. Performance and reliability targets

These are product targets to measure, not claims to make before testing.

-   The application should use minimal CPU while idle.
-   Background polling should be avoided or carefully bounded.
-   The panel should appear quickly after activation.
-   The hidden application must not render, poll, or tick in the
    frontend. All non-essential frontend activity stops while the window
    is Hidden.
-   Clipboard monitoring should stop immediately when disabled.
-   The timer should remain accurate when the window is hidden.
-   Database writes should be short and safe.
-   Large clipboard histories must not be loaded all at once.
-   The application should recover gracefully after an unexpected
    shutdown.

Measure startup time, idle CPU, memory use, activation latency, and
timer accuracy on real hardware.

------------------------------------------------------------------------

## 13. Testing strategy

### Unit tests

Test:

-   Capture classification and fallback behavior.
-   Task validation and status changes.
-   Focus timer calculations and pause/resume behavior.
-   Clipboard deduplication and retention.
-   Settings validation.
-   Database repository operations.

### Integration tests

Test:

-   Rust commands against a temporary SQLite database.
-   Database migrations from previous schema versions.
-   Capture-to-task and capture-to-inbox flows.
-   Task-to-focus-session relationships.
-   Clipboard capture and conversion.
-   Backend event delivery.

### Desktop/platform tests

On each supported OS, test:

-   Window positioning and visibility.
-   Always-on-top behavior.
-   Anchor detection and dwell cancellation.
-   Global shortcut registration and conflicts.
-   System tray behavior.
-   Multiple monitors and display scaling.
-   Fullscreen and presentation behavior.
-   Clipboard permissions and monitoring.
-   Application restart and timer recovery.

Do not declare an OS supported merely because the project compiles on
it. The core interaction must be tested on that OS.

------------------------------------------------------------------------

## 14. Implementation sequence

Build in the following order. Complete and test each phase before
starting the next.

### Phase 0 --- Technical feasibility

Build a minimal Tauri proof of concept.

Verify:

-   Borderless floating window.
-   Always-on-top behavior.
-   Positioning on each target OS.
-   Anchor activation.
-   Global shortcut.
-   System tray.

**Exit condition:** Document which behaviors work, which require
permissions, and which need platform-specific fallbacks.

### Phase 1 --- Application foundation

-   Create the Tauri + React + JavaScript project.
-   Configure Tailwind CSS.
-   Establish Rust command registration.
-   Establish the frontend desktop API wrapper.
-   Add SQLite connection and migration system.
-   Add basic settings persistence.
-   Create the initial design system and application shell.

**Exit condition:** The app launches, stores settings locally, and
communicates reliably between React and Rust.

### Phase 2 --- Anchor experience

-   Implement the window controller.
-   Implement anchor selection and dwell delay.
-   Implement hidden, peek, expanded, and pinned states.
-   Add global shortcut and tray controls.
-   Test focus, dismissal, multiple monitors, and fullscreen behavior.

**Exit condition:** Mello can reliably appear and disappear without
disrupting normal desktop work.

### Phase 3 --- Universal capture and tasks

-   Implement capture input.
-   Implement safe capture classification.
-   Implement inbox fallback.
-   Implement task CRUD and basic lists.
-   Connect capture to task creation.
-   Add persistence and tests.

**Exit condition:** Users can capture text and manage tasks without
leaving their current application.

### Phase 4 --- Focus

-   Implement the backend-owned focus timer.
-   Link sessions to tasks.
-   Persist session state.
-   Recover timer state after hiding or restarting.
-   Add a basic daily summary.

**Exit condition:** Focus sessions remain accurate and reliably
connected to tasks.

### Phase 5 --- Clipboard

-   Implement opt-in clipboard monitoring.
-   Implement text history, deduplication, and retention.
-   Implement copy and convert-to-task/note actions.
-   Add pause and clear controls.
-   Validate platform-specific behavior and privacy protections.

**Exit condition:** Clipboard history is useful, controllable, and
predictable.

### Phase 6 --- MVP quality and release

-   Complete platform testing.
-   Improve accessibility and keyboard navigation.
-   Add onboarding and permission explanations.
-   Test installer and update behavior.
-   Test database recovery and app shutdown.
-   Measure performance.
-   Prepare release builds for Windows, macOS, and Linux.

**Exit condition:** The MVP is stable on every platform explicitly
listed as supported.

------------------------------------------------------------------------

## 15. Future roadmap --- not MVP commitments

After the MVP is validated, consider features in this order:

### Version 1.1

-   Reminders and richer capture parsing.
-   Read-only calendar.
-   Daily and weekly insights.
-   Theme customization.
-   Better notes and search.

### Pro foundation

-   Accounts and licensing.
-   Offline license validation with a grace period.
-   Encrypted cloud sync.
-   AI day planner and note summaries.
-   Integrations.
-   Automation rules.

### Later exploration

-   Per-application context profiles.
-   Drag-and-drop capture from files, links, and screenshots.
-   Voice capture.
-   OCR.
-   Developer tools.
-   Student tools.
-   Freelancer time tracking.
-   Plugin or widget ecosystem.
-   Team capabilities.

Do not begin these features until the product owner approves the scope
and the core experience is stable.

------------------------------------------------------------------------

## 16. AI coding agent operating instructions

These instructions are mandatory for any AI agent working in this
repository.

### 16.1 Source of truth

-   This document defines the product and architecture baseline.
-   Follow the approved scope and technology decisions.
-   Do not invent requirements to fill gaps.
-   If a requirement is unclear, identify the exact ambiguity and ask
    one focused question before implementing behavior that depends on
    it.
-   If a technical limitation requires a change, explain the evidence,
    impact, and proposed alternative before changing the architecture.

### 16.2 Before changing code

1.  Inspect the existing repository and understand its current state.
2.  Read this document and the relevant existing implementation.
3.  Identify the exact feature and its acceptance criteria.
4.  List the files that need to change.
5.  Check whether an existing service, component, or abstraction should
    be reused.
6.  Do not replace working code simply because a different structure is
    preferred.

### 16.3 During implementation

-   Work on one phase or clearly bounded feature at a time.
-   Do not implement future roadmap features without approval.
-   Do not create unnecessary abstractions, folders, packages, or
    dependencies.
-   Do not duplicate business logic between React and Rust.
-   Keep persistent data operations in Rust.
-   Keep native OS behavior out of React components.
-   Use the shared frontend API wrapper.
-   Add migrations for database schema changes.
-   Add tests for business rules and important behavior.
-   Handle loading, empty, error, and success states.
-   Keep UI components focused and reusable where reuse is real.
-   Do not use placeholder data in production functionality.
-   Do not leave buttons or controls that appear functional but do
    nothing.
-   Do not silently swallow errors.
-   Do not introduce TypeScript, another state library, another
    database, or another framework without approval.

### 16.4 After implementation

Report:

1.  What was implemented.
2.  Which files were created or changed.
3.  How the implementation works.
4.  Which tests were run and their actual results.
5.  Which platforms were tested.
6.  Known limitations or unfinished work.
7.  The next smallest logical step.

Do not claim a feature is complete if it has only been implemented on
one platform or has not been tested.

### 16.5 Avoiding conflicting implementations

Before creating a new module or abstraction, search the repository for
existing equivalents.

There must be one authoritative implementation for:

-   Database access.
-   Focus timer state and calculations.
-   Clipboard monitoring.
-   Window visibility and positioning.
-   Anchor activation.
-   Global shortcuts.
-   Frontend/backend command calls.
-   Application settings.

Do not create a second implementation of an existing responsibility.
Extend or refactor the existing owner instead.

------------------------------------------------------------------------

## 17. Definition of MVP completion

Mello MVP is complete only when all of the following are true:

-   The application runs on the supported desktop operating systems.
-   The anchor interaction works reliably on each OS declared
    supported.
-   The panel supports peek, expanded, and pinned states.
-   Universal Capture preserves user input and safely handles ambiguity.
-   Users can create and manage tasks.
-   Focus sessions can be linked to tasks and remain accurate when the
    panel is hidden.
-   Clipboard history is opt-in, bounded, and controllable.
-   All core data persists locally.
-   The app works without an internet connection.
-   No core screen relies on mock data.
-   Important flows have automated tests and platform-level
    verification.
-   Installation and startup are documented.
-   Known platform limitations are disclosed.

**Final direction:** Build a small, reliable, anchor-first productivity
companion. Prove the interaction and connected workflow before expanding
the feature set. Do not turn Mello into a collection of unrelated tools.

------------------------------------------------------------------------

## 18. Recorded decisions

Decisions in this section are agreed with the product owner. They
override any earlier wording in this document that conflicts with them.

### D1 --- Product name

The product is **Mello**. Earlier drafts of this document used the
working name "Nook"; every reference now reads Mello.

All product identifiers use Mello: bundle identifier, window title, tray
tooltip, database file name, and autostart entry.

### D2 --- Activation anchors

Mello activates at one of three anchors on the top edge of the selected
monitor: `top_left`, `top_center`, `top_right`. The user chooses; the
default is `top_center`. "Corner" in earlier sections means "anchor".
Top-center was chosen because the screen edge is an unmissable target,
the pointer normally rests near the middle of the screen, and screen
corners are already claimed by operating-system gestures.

### D3 --- Peek always comes first

Anchor activation always produces the Peek strip. Mello never jumps
directly to Expanded from a pointer hover. Peek contains only the
capture field and the focus timer status. Expansion happens on
deliberate interaction: typing, clicking the strip, or the global
shortcut.

### D4 --- One window, two sizes

Mello uses exactly one native window and one webview for both Peek and
Expanded.

-   Peek is approximately 64px high; Expanded is approximately 360x480.
-   `WindowController` is the single owner of visibility, positioning,
    resizing, and window lifecycle. No other module changes window
    geometry.
-   The frontend keeps one state tree. There is no second panel window
    and no duplicated application state.
-   When expanding, the native window is resized **before** expanded
    content is rendered, so the user sees one motion rather than a
    reflow.
-   Resizing preserves the configured anchor and horizontal alignment.
-   While the window is Hidden, the frontend suspends non-essential
    work, including React timer updates. Displayed timer values are
    recomputed from authoritative backend state on becoming visible.

### D5 --- Which monitor supplies the anchor

Anchor activation uses the monitor **under the pointer**. Shortcut and
tray activation use the monitor holding the **focused window**, falling
back to the pointer's monitor, then the primary monitor.

-   Detecting the anchor already requires the pointer position and every
    monitor rectangle, so selecting the monitor is a lookup on data
    already fetched, not an extra capability.
-   Each platform has a first-class call for this: `GetCursorPos` plus
    `MonitorFromPoint` on Windows, `NSEvent.mouseLocation` plus
    `NSScreen.screens` on macOS, `hyprctl cursorpos` plus
    `hyprctl monitors -j` on Hyprland.
-   The anchor is armed only where the chosen monitor's top edge
    coincides with the real top of the desktop. An edge shared with
    another monitor is not armed, because the pointer crosses it
    incidentally; shortcut activation remains available there.

### D6 --- Single-surface navigation

Mello has no router, no `routes.jsx`, and no separate full views.

-   The Expanded card contains capture, tasks, focus, and clipboard as
    scrollable sections.
-   Settings replaces those sections inside the same window.
-   Task and note detail is an inline expanding row within the card, not
    a separate screen and not a third window size.
-   One `activeView` value in the store selects between the panel and
    settings. There is no navigation history.
-   If inline editing proves too cramped in use, the answer is one
    bounded extra height for the card, not a router.

### D7 --- Capture parsing rules

Parsing is deterministic, local, and never destructive.

-   Every capture is stored as a `CaptureItem` first, with `raw_text`
    exactly as typed. Parsing never edits or discards the original.
-   Tokens are stripped only when they match the closed grammar below.
    Anything unrecognized stays as literal text.
-   `#name` sets the list. Names are lowercased, limited to 32
    characters, and created on first use.
-   `!low`, `!normal`, `!high` set priority, matching the values in 7.1.
-   A date phrase from this closed list sets `due_at`: `today`,
    `tomorrow`, `tonight`, `next week`, a weekday name, `next <weekday>`,
    or `YYYY-MM-DD`, each optionally followed by `at H(:MM)?(am|pm)?`.
    Nothing else is parsed. Phrases such as "in three days" or "end of
    month" are out of scope and must never be guessed at.
-   A date without a time means the end of that local day, so "due
    today" stays today in the user's timezone after conversion to UTC.
-   A capture creates a linked `Task` only when a task signal is present:
    at least one recognized token, or a recognized date phrase. The
    remaining text becomes the title.
-   Otherwise the item waits in the inbox with `detected_type = inbox`,
    and the user classifies it later as a task or a note.
-   `reminder` is not a capture type in the MVP. A date phrase sets a
    task's due date; nothing schedules a notification.
-   If stripping every token would leave an empty title, the tokens stay
    as text and the item stays in the inbox.

Rationale: a parser that guesses creates tasks the user did not ask for.
A closed grammar can be documented completely, tested exhaustively, and
extended later without reinterpreting existing text.

### D8 --- Task model and lists

Task fields are those in 7.1, with these rules:

-   `status` is `open` or `completed`. Completion sets `completed_at`;
    reopening clears it. There is no archive and no soft delete in the
    MVP; delete means delete.
-   `title` is 1 to 200 characters. `description` is optional plain text
    up to 4000 characters.
-   `due_at` is an instant in UTC, derived as described in D7.
-   IDs are UUIDv7, stored as TEXT: sortable by creation, no integer
    sequence to coordinate between migrations and the UI.
-   A task is never modified implicitly. Completing a linked focus
    session, converting a capture, or editing a list never changes a
    task's status.

`List` gains the definition the model was missing:

-   `id`: UUIDv7 TEXT.
-   `name`: 1 to 32 characters, unique after lowercasing.
-   `created_at`: UTC timestamp.

Lists are flat: no nesting, no colors, no ordering field in the MVP.
Deleting a list sets `list_id` to null on its tasks rather than deleting
them.

Indexes: `(status, due_at)`, `list_id`, `updated_at`.

### D9 --- Focus session semantics

-   `kind` is `work` or `break`, a new field in 7.4.
-   `segment_started_at` is a new field in 7.4: the start of the current
    running segment, null while paused. Together with `elapsed_seconds`
    it makes remaining time computable without a frontend clock.
-   `elapsed_seconds` is authoritative active time. It excludes pauses,
    is written on pause, stop, and completion, and is the number the UI
    displays.
-   One session may be active at a time. Starting while another runs is
    rejected with a typed error; Mello never silently replaces a running
    session.
-   Stopping before the planned duration marks the session `cancelled`
    and keeps its elapsed time in history.
-   Reaching the planned duration marks it `completed` exactly once and
    emits one event. Consumers must tolerate a duplicate event.
-   Work defaults to 25 minutes and break to 5; both are configurable
    from 1 to 180 minutes.
-   Breaks are user-initiated. Work completion raises a notification
    offering a break; Mello does not auto-advance into one, because a
    timer that starts itself in a hidden window interrupts the user it
    promised not to interrupt.
-   While the window is Hidden no frontend timer runs. Remaining time is
    computed from `elapsed_seconds`, `segment_started_at`, and the
    session status each time the UI becomes visible.
-   Completion notifies only while the window is Hidden. When the card is
    visible it shows the result instead.
-   Today's total appears as one line of completed work minutes in the
    Expanded card. No charts, no history screen.

### D10 --- Clipboard privacy policy

-   Monitoring is off until the user enables it. No clipboard read
    happens before that, including on first run.
-   Text only. Images, files, and rich formats are ignored in the MVP.
-   Everything stays in the local SQLite file. There is no network code
    path for clipboard content at any point.
-   Each entry stores `content` and `content_hash` (SHA-256 of the
    content). An entry identical to the current clipboard is skipped.
-   Retention defaults to 100 entries, configurable from 10 to 1000,
    trimmed oldest first. There is no pinning in the MVP.
-   Disabling monitoring stops capture immediately and performs no
    further clipboard reads.
-   On macOS, entries the system marks concealed or transient are
    discarded. On Windows and Linux an application exclusion list is the
    mechanism; on Hyprland the foreground window class supplies
    `source_app`.
-   Mello does not claim reliable password-manager detection and must
    never suggest that history is encrypted. The database is a plain
    SQLite file readable by any process running as the user; the UI says
    so next to the clipboard toggle.
-   Clear history is immediate and irreversible. Clipboard content is
    never written to logs.

### D11 --- Autostart

Autostart ships in the MVP, off by default, implemented per platform:
a Run value under HKCU on Windows, a LaunchAgent on macOS, and an XDG
autostart desktop entry on Linux. An autostarted Mello begins Hidden,
never Peek, and never takes focus.

### D12 --- Linux support matrix (provisional)

-   Hyprland and X11 desktops: the full feature set, including anchor
    activation.
-   Other Wayland compositors: global shortcut through the XDG Desktop
    Portal `GlobalShortcuts` interface, plus the tray when StatusNotifier
    is available.
-   Where a compositor exposes no pointer position to unprivileged
    clients, the settings screen reports anchor activation as unavailable
    instead of offering a toggle that does nothing.
-   This matrix is provisional until Phase 0 finishes, and is then
    rewritten from measurements rather than assumptions.

### D13 --- Notes

-   A note is a capture the user classified as a note, or an inbox item
    converted to one. There is no separate note-creation screen.
-   Notes are plain text: no Markdown rendering, attachments, folders, or
    linking.
-   A note is edited inline in the Expanded card, the same way a task is.
-   Notes sit in the same scrollable capture section as inbox items.
    There is no Notes view and no search in the MVP.

### Still open

These remain undecided and must not be invented during implementation.

-   Theme direction: whether the MVP ships light and dark, and which
    applies by default.
-   App identity: icon and the final bundle identifier string.
-   Data export or backup, if any, before version 1.
-   Localisation: whether any language beyond English ships in the MVP.
