# Pomy

A native Rust Pomodoro timer, Kanban board, and private desktop activity journal.
Inspired by [PomodoroLogger](https://github.com/zxch3n/PomodoroLogger), rebuilt with
egui/eframe and SQLite. No account, server, telemetry, or network service is required.

## Run

Install Rust with rustup; the repository pins Rust 1.96.0. Then:

```sh
cargo run -p pomy --locked
```

On Ubuntu 24.04, install the development libraries first:

```sh
sudo apt-get install build-essential pkg-config libx11-dev libxrandr-dev libxi-dev libxcursor-dev libxkbcommon-dev libwayland-dev libasound2-dev libudev-dev libegl1-mesa-dev
```

Windows builds use the MSVC Rust toolchain and Visual Studio C++ Build Tools.
macOS builds use Xcode Command Line Tools. OpenGL/EGL rendering is used on Linux;
the application supports both X11 and Wayland windows.

```sh
cargo run -p pomy -- --data-dir /path/to/private-records
cargo run -p pomy -- --diagnostics
```

Diagnostics print capability states with activity capture off. A data directory has
one active writer. If a second instance reports that the directory is in use, open
the running instance from its tray menu.

## Local installation (Linux)

With the build dependencies above, GNU Make, and Python 3 installed, run:

```sh
make install
~/.local/bin/pomy
```

This builds the locked release version and installs it for the current user, without
`sudo`. Pomy also appears in the application menu. The default installation contains:

- Executable: `~/.local/bin/pomy`
- Desktop launcher: `~/.local/share/applications/org.pomy.Pomy.desktop`
- Icons: `~/.local/share/icons/hicolor/<size>/apps/org.pomy.Pomy.png`
- License: `~/.local/share/doc/pomy/LICENSE`

If `~/.local/bin` is in your `PATH`, you can launch it with `pomy`. The application-menu
launcher uses the absolute installed path, so it does not depend on your shell's `PATH`.
Run `make install` again to update the installed files. Executables are replaced
atomically, without stopping or modifying a running process.

Use an absolute `PREFIX` to change the installation location, or `DESTDIR` to stage
the installation for inspection. Staging does not change the launcher's final path:

```sh
make install PREFIX="$HOME/apps/pomy"
make install DESTDIR=/tmp/pomy-stage PREFIX=/usr/local
```

To uninstall, use the same prefix used for installation:

```sh
make uninstall                              # default: ~/.local
make uninstall PREFIX="$HOME/apps/pomy"     # custom installation
```

Uninstall removes only the executable, desktop launcher, icons, and installed license.
Your session database, preferences, and exported backups remain. If launch at login is
enabled, turn it off in Pomy's Settings before uninstalling.

Custom prefixes place desktop files under `PREFIX/share`; that directory must be in
your desktop's data search path for application-menu discovery. The default `~/.local`
prefix uses the standard per-user location.

| Command | Action |
|---|---|
| `make` / `make help` | List targets and overrides |
| `make build` | Build `target/release-build/release/pomy` |
| `make run` | Build and launch the release GUI |
| `make install` / `make uninstall` | Install or remove local application files |
| `make fmt` | Format Rust sources |
| `make check` | Check formatting and run Clippy with warnings denied |
| `make test` | Run workspace and local installation tests |
| `make test-install` | Test installation in disposable staging directories |

Override `BUILD_DIR` to change the release build directory and `BUILD_JOBS` to change
Cargo's parallelism (default: 2). Windows and macOS use the native packages described below.
Maintainers can build release packages locally with the native build scripts; see the
[local release build instructions](docs/RELEASING.md#build-release-packages-locally).

## Workflows

- **Navigation:** use the sidebar's edge chevron to switch between labeled navigation
  and a compact icon rail. Icons show tooltips; all controls work with Tab and Enter.
  The blue **New board** shortcut opens and focuses the board-name field. The footer
  switches between Light and Dark and saves your choice; choose System in Settings
  to follow your desktop's theme again.
- **Timer:** 25-minute focus, 5-minute short break, 15-minute long break after four
  completed focus sessions. Customize durations and automatic transitions in Settings.
  Pause/resume, extend by 5 or 10 minutes, save partial work, discard, or change modes.
  Choose a task directly in the timer's searchable picker; results show their board
  and exclude completed or archived tasks. Selecting a task moves it to In Progress;
  **No task** keeps focus unassigned.
  **Focus now** starts the chosen task even when a break is selected. During an active
  or paused break, **Finish break & focus** saves the break and starts focus.
  Switching tasks during focus preserves each task's recorded time.
- **Boards:** switch between projects using the board tabs. **Create a board** opens
  a focused name field and previews the starting Todo, In Progress, and Done columns.
  Enter or **Create board** saves and selects the new board; blank names show an
  inline explanation. **Cancel**, **×**, and **Escape** discard an unsubmitted draft;
  clicking outside keeps it open. Failed writes keep the name and offer **Retry board
  save**; closing that error view leaves the pending board available for retry.
  Each column has **Add task**
  for adding work directly to that stage, with Enter for quick entry and Escape to
  cancel. Columns share the available width and scroll horizontally in narrow windows.
  Edit Markdown task descriptions and minute estimates,
  search tasks, add/reorder columns, move cards by dragging or menu/buttons, and archive
  or restore tasks and boards. One task receives focus time. Changing tasks splits the
  recorded interval; completing or archiving the selected task continues unassigned.
  Search results identify their board and column; clearing search returns to the
  selected board. **Board options** holds Rename, Add column, and Archive actions;
  each column's **…** menu offers Add task, Rename, Move left/right, and Remove.
  Naming actions open focused dialogs: **Enter** saves, **Escape** cancels, and failed
  writes keep the name available with **Retry name save**. Default columns cannot be
  removed; custom columns must have no tasks, including archived tasks. Disabled
  actions explain their limits. Task options stay in each card's **…** menu, and
  **Archived** holds restoration controls. Drag a card by its grip, title, or body to move it.
  A floating preview follows the pointer, and a blue line shows placement before
  or after another card. Drop in an empty column or its open space to append.
  Changes save on release; press **Esc** or drop outside the columns to cancel.
  Focus, Edit, Complete, and the task menu remain clickable.
  **Edit** opens a centered task editor with full-width fields, **Write / Preview**
  controls for Markdown, and a minute estimate (0 means no estimate). The title is
  focused on opening and cannot be blank. **Save task** or **Ctrl+Enter**
  (**⌘+Enter** on macOS) saves your edits; **Cancel**, **×**, or **Esc** discards
  an unsubmitted draft. Clicking outside keeps the editor open. If saving fails,
  the draft stays visible with **Retry save**; closing that error view leaves the
  pending changes in memory for a later retry.
  **Add time** on a task card or in its **…** menu records work you did without the
  timer. Choose a local date, start time, and duration of 1–1440 minutes, then
  **Save time** or press **Ctrl+Enter** (**⌘+Enter** on macOS). The default is the
  last 25 minutes; Today, Yesterday, and duration shortcuts speed up entry.
  Entries must end in the past. Time can be added to completed tasks too.
  Manual entries count toward task totals and analytics and are included in backups
  and CSV exports. History labels them **Manual entry**. They do not change the
  running timer, completed Pomodoro count, or application activity records.
  Failed writes keep the entry available with **Retry save**, without duplicating it.
- **History / analytics:** summary cards for recorded focus, session count, focus ratio,
  and tracking coverage. The focus chart shows hourly bars for a day and daily bars
  for a week or month; hover for values or read the open **Chart data** section. An activity
  donut separates non-distracting, distracting, idle, and unknown time. Ranked
  application bars show where time went; select a bar to filter the dashboard.
  Date, board, task, and app filters apply to the focus charts and CSV export.
  **Clear filters** resets the filters. Calendar, task estimates, session timelines,
  and breaks appear in cards below the charts, with every section and session
  expanded by default. Select a calendar
  day to view its activity; task bars compare focus in the selected range with the
  task's total estimate. Sections can still be collapsed. Breaks follow the date range
  only. Dates use local time, and pauses are excluded. Cards adapt to narrow windows
  and support both themes.
  Session cards separate app names, window titles, time ranges, and recorded durations.
  Consecutive matching records form one activity block; pauses and task switches stay
  separate. **Show individual records** reveals the original time spans. Long titles
  are shortened with their full text on hover, and grouping leaves saved history and
  CSV exports unchanged.
- **Activity:** foreground application tracking has its own sidebar page. View usage
  charts, time attached to tasks versus unassigned time, and the latest observation,
  including time outside focus sessions. Choose **Classify** beside an application
  to assign a shared class and comma-separated tags; changes apply to its past and
  future usage. Clear both fields to remove its labels. Choose a day, week, or month,
  filter by board, task, application, class, tag, assignment, or search, and use
  **Export application usage CSV** for that view; the export includes class and tags.
  Activity and History remember their own date ranges and filters independently.
  The page shows whether tracking is on or off. **Tracking settings** opens the
  **Activity** section in Settings: switch **Enable activity tracking** on or off,
  then select **Save changes**. Turning it off preserves your history and leaves
  the timer running.
- **Settings:** edit controls directly in a single scrolling form. **Save changes**
  applies preference and timer edits together; **Discard changes** restores the saved
  values. Enable **Reduce motion** under General to show changes instantly instead
  of animating. The save bar stays visible while you scroll. Timer controls are locked
  during active or paused sessions. **Desktop status** opens a separate diagnostics
  window, and deleting data still requires confirmation.
- **Logger:** keep a Markdown journal with one entry per day. It opens on today's
  local date; use **Previous day**, **Next day**, **Today**, or enter `YYYY-MM-DD`
  and choose **Open date**. The **Calendar** has month arrows, a **Today** shortcut,
  and clickable dates from adjacent months. The selected date is blue, today has
  an outline, and a dot marks dates with entries. Browse months without closing
  the picker; select a date to open its log, or press **Esc** to keep your current day.
  Text saves automatically on this device, including when you switch pages or
  put Pomy in the background. The saved indicator confirms a durable write;
  a storage error preserves your draft and exposes **Retry saving**.
  Use **Write / Preview** for headings, lists, emphasis, code, and links.
  **Copy log** copies the selected day's full Markdown to the clipboard in either
  view, including the latest unsaved edits and task links.
  Type `@` or choose **Mention task** to search tasks by task or board name,
  including completed and archived work. Selecting a result inserts a Markdown
  task link; click it in Preview to edit that task. Links follow task renames;
  missing tasks show as unavailable. Clear all text to remove an entry.
- **Quick notes:** choose **Notes → Quick note**, or **Quick note** in the tray menu,
  to open a focused text editor. Notes are a separate collection from daily logs;
  write plain text or Markdown and find them later in **Notes**. Text saves
  automatically on this device, including when Pomy runs in the background.
  **Done**, **×**, and **Esc** close the editor while keeping your note.
  Opening Quick note from the tray again returns to the current note if its
  editor is still open. Search any part of a note, select its first-line title
  to edit, or use **Delete** with confirmation. Failed saves keep your latest
  text and offer **Retry note save**.
  Use **Copy** on a note card or **Copy note** in the editor to copy its full text
  to the clipboard. A brief **Copied** message confirms the action.
- **Desktop:** tray menu, completion notification and sound, opt-in launch at login,
  and an optional global start/pause shortcut. Click the tray icon to toggle the
  window between visible and background; the timer keeps running. Right-click opens
  the tray menu, where **Show Pomy** and **Settings** always show the window.
  Active sessions show a filled progress pie without numbers: the colored slice
  shows time remaining and the muted slice shows elapsed time. Focus is blue,
  short breaks green, and long breaks purple. Pausing freezes the pie and turns it
  amber. Ready and finished timers show the Pomy icon. Hover for the exact time and mode.
  The icon continues updating once per second while the window is closed.
  Closing the window keeps Pomy running
  in the background by default, including on Wayland and desktops without a tray.
  Your timer keeps counting. Launch Pomy again with the same data directory, or use
  the tray menu, to reopen the existing session. **Settings → Quit Pomy**, the tray's
  **Quit**, or **Ctrl+Q** (**Cmd+Q** on macOS) pauses, saves, and exits.
  To exit when closing instead, turn off **Keep running when closing the window**
  in Settings and save the change.
- **Data:** JSON backup and validated transactional restore, separate CSV exports for
  focus history and application usage, history deletion, and full reset. JSON backups
  include application usage along with sessions, boards, tasks, daily logs, quick notes,
  and preferences. Restore creates a separate backup of the previous data. Deleting
  history removes both sessions and application usage while keeping logs and notes;
  deleting all data clears them. Finish or discard the active timer before restore or deletion.

### Automatic backups

In **Settings → Data and backups**, enable **Automatic backups**, choose a
**Backup folder**, and set **Back up every** to an interval in minutes, hours, or
days. Select **Save changes** to apply it. You can type a full folder path or use
**Browse backup folder**; a missing destination folder is created when backing up.

The first backup runs after enabling, then repeats at the selected interval.
Pomy must be running, including in the background. If a backup becomes due while
Pomy is closed or the computer is asleep, it makes one catch-up backup when it
can run again. Settings shows the last backup, the next scheduled backup, and
any folder errors. Failed backups retry automatically without pausing your timer.

Each timestamped JSON file contains sessions, boards, tasks, daily logs, quick notes, and
preferences, and can be opened with **Restore JSON backup**. Earlier backups
are kept. Disabling automatic backups stops future scheduled exports and keeps
files already written.

## Privacy and accounting

Application capture is off by default and can be enabled in Settings' **Activity**
section. When enabled, Pomy samples the foreground
application about once per second while Pomy is running, including when its window is
hidden and when no timer is running. Only observations during a running Focus task are
attached to that task; observations during breaks, without a selected task, or outside
Focus are unassigned. Window-title capture requires its own opt-in. Excluded application
names are matched without case sensitivity and their metadata is removed before
persistence. Idle and unknown observations remain separately classified, and a screen
lock pauses focus and suppresses collection. Capture uses documented OS metadata APIs
and compositor IPC. It does not read another process's memory, capture screenshots,
record keystrokes, or infer projects from titles.

Application usage has its own **Activity** page and CSV export. Its date, board, task, and
application filters are independent of focus accounting: the existing focus summaries,
focus ratio, and coverage continue to describe focus sessions. Existing session activity
is not backfilled into application usage records.

Distraction rules are case-insensitive regular expressions, scoped globally or to a
board. When both an app and a title pattern are present, both must match. Current rules
are applied to historical observations. A needed but unavailable title stays unknown.

**Focus ratio** is non-distracting time divided by classifiable active time. Detected
idle time and unknown observations are shown separately. **Coverage** is the share of
focus time with an observation, including detected idle time. Missing capture never
becomes productive time. Idle detection begins at the configured threshold and does
not retroactively rewrite earlier intervals.

Detected screen lock, sleep, and session deactivation pause the timer. Delayed timer
updates do not pause focus: paired awake and suspend-inclusive monotonic clocks can detect
missed sleep, while wall-clock corrections do not pause work. After a delay, stale app
observations remain unknown until a fresh sample arrives. Resume after an interruption
is manual. After a crash/restart, an active checkpoint opens paused; up to five seconds
since the last successful checkpoint can be lost. Storage errors pause work and expose
a retry action. Dates use local time.

Data resides in `pomy.db` in the OS application-data directory (or `--data-dir`).
SQLite uses WAL and full synchronous commits. The database and exported files are
plain local data, protected by your OS account permissions, not application encryption.
Turning capture off affects future records. Deletion does not delete independently
exported backups or copies made by another program.

## Desktop support

| Desktop | Foreground capture | Idle / interruption support | Global shortcut |
|---|---|---|---|
| Windows | Native foreground application and optional window title | Native idle, session and power APIs | Native registration |
| macOS | NSWorkspace; titles need Accessibility permission | Native idle, workspace sleep/session events; lock hint is limited | Native registration |
| Linux X11 | EWMH/WM_CLASS and optional title | XScreenSaver idle; logind session and sleep reporting | X11 registration |
| Hyprland / Sway | Native compositor IPC | `ext-idle-notify` where exposed; logind reporting | Desktop-approved portal |
| Other Wayland desktops | Explicitly unavailable | Independent idle/lock/sleep probes can still work | Portal when supported |

Capability states are visible in Settings. Permission denial, missing portals, absent
tray hosts, and disconnected APIs are reported independently. Linux lock detection
depends on the locker reporting to logind. Unsupported Wayland capture never falls
back to XWayland. macOS title permission is requested only through the explicit button.
On Windows, use the installed shortcut so the notification app identifier is registered.

Linux is the locally exercised platform. Windows application types and macOS platform
adapters have been checked from Linux; native runtime validation on those systems is
still required. See [validation](docs/VALIDATION.md) for the exact boundary.

## Build and test

Performance measurements and their limits are recorded in
[the benchmark report](docs/PERFORMANCE.md). The repeatable CPU and private-desktop
benchmarks use synthetic data:

```sh
cargo build -p pomy --example ui_benchmark --release --locked --target-dir target/release-build -j 2
mkdir -p artifacts/performance
target/release-build/release/examples/ui_benchmark artifacts/performance/ui.json
target/release-build/release/examples/ui_benchmark --fixture artifacts/performance/fixture large
dbus-run-session -- python3 scripts/benchmark-native.py --binary target/release-build/release/pomy --fixture artifacts/performance/fixture --output artifacts/performance/native.json --repeats 3
```

Build the release app with `make build` first if needed. Run the two benchmarks
sequentially after compilation finishes. The fixture command refuses to overwrite
an existing database; reuse an earlier fixture or choose a new path. Native runs
need `sway`, `swaymsg`, `grim`, `wtype`, Python 3.11+, and software OpenGL support.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build -p pomy --release --locked --target-dir target/release-build
```

Tests use fake clocks/OS fixtures at system boundaries, real temporary SQLite databases,
and egui interaction tests. Native Wayland validation needs `sway`, `grim`, `wtype`, Python 3, and Mesa:

```sh
dbus-run-session -- sh scripts/test-wayland.sh
POMY_UI_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

The script starts and stops its own isolated headless compositor. It does not stop or
inspect existing applications. Screenshots are written to `artifacts/timer.png`,
`boards.png`, `history.png`, `logger.png`, and `settings.png`, plus `sidebar-light.png`,
`sidebar-collapsed-light.png`, and `sidebar-collapsed-dark.png`.

To check page transitions, sidebar resizing, dialogs, and the saved Reduce motion
setting in a disposable native session:

```sh
dbus-run-session -- sh scripts/test-motion.sh
```

Captures are written to `artifacts/motion-demo-<timestamp>/`. Interaction tests also
check intermediate animation frames, stable page layout, and immediate changes
with reduced motion enabled.

To inspect populated boards, including long task titles, in both themes and at the
minimum 760×560 window size:

```sh
POMY_UI_SMOKE=1 POMY_BOARD_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This uses disposable sample projects and writes `artifacts/boards.png`,
`boards-light.png`, and `boards-narrow.png`. The fixture example refuses to overwrite
an existing database.

To inspect the board creation dialog in both themes and at 760×560:

```sh
POMY_UI_SMOKE=1 POMY_BOARD_COMPOSER_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This captures `artifacts/board-composer-dark.png`, `board-composer-light.png`, and
`board-composer-narrow.png`, creates a board with the keyboard, and verifies its
three default columns after exiting. Existing fixture boards and tasks stay intact.

To inspect board and column menus in both themes and at 760×560:

```sh
POMY_UI_SMOKE=1 POMY_BOARD_OPTIONS_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This captures `artifacts/options-board-{dark,light,narrow}.png` and
`options-column-{dark,light,narrow}.png` using the disposable board fixture.

To check actual pointer dragging between columns and reordering within a column:

```sh
POMY_UI_SMOKE=1 POMY_BOARD_DRAG_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This creates a virtual pointer connected only to the private test compositor,
drags a task between columns and then to the top of its new column, and verifies
the saved order after exiting. It captures `artifacts/board-drag-before.png`,
`board-dragging.png`, `board-drag-moved.png`, `board-reordering.png`, and
`board-drag-after.png` using disposable data.

To inspect the task editor in both themes and at 760×560, including Markdown
preview and a saved title, description, and estimate:

```sh
POMY_UI_SMOKE=1 POMY_EDITOR_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This uses the same private compositor and disposable boards, captures
`artifacts/editor-dark.png`, `editor-preview.png`, `editor-light.png`, and
`editor-narrow.png`, and checks the saved task through the application engine.

To check daily Markdown logging with disposable entries and task mentions:

```sh
POMY_UI_SMOKE=1 POMY_LOGGER_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This captures `artifacts/logger-dark.png`, `logger-today-edited.png`,
`logger-previous-write.png`, `logger-markdown-preview-dark.png`,
`logger-markdown-preview-light.png`, and `logger-narrow.png`. It checks that today's
edited text and the previous day's entry and task mention survive quitting.
The same run captures `calendar-dark.png`, `calendar-light.png`,
`calendar-six-weeks.png`, `calendar-navigation.png`, and `calendar-narrow.png`
while browsing months and selecting a logged day.

To inspect populated analytics with disposable sample sessions:

```sh
POMY_UI_SMOKE=1 POMY_ANALYTICS_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This writes `artifacts/analytics-dark.png`, `analytics-light.png`, `analytics-week.png`,
`analytics-month.png`, `analytics-stacked.png`, and `analytics-narrow.png`, plus
`analytics-details-dark.png`, `analytics-details-light.png`, and
`analytics-details-narrow.png` showing the expanded
sections. It uses an unused temporary database with sample focus and break sessions
and its own desktop session.

To inspect the timer's task picker and start focus from a selected break:

```sh
POMY_UI_SMOKE=1 POMY_TIMER_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This uses disposable tasks, captures `artifacts/timer-dark.png`, `timer-light.png`,
`timer-picker-narrow.png`, `timer-search.png`, `timer-selected.png`, and
`timer-focusing.png`, and verifies that keyboard selection started recorded focus
on the chosen task.

To inspect automatic backup settings and restore a generated backup using only
disposable sample data:

```sh
POMY_UI_SMOKE=1 POMY_AUTO_BACKUP_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This writes `artifacts/settings-auto-backup-dark.png`,
`settings-auto-backup-light.png`, and `settings-auto-backup-narrow.png` and checks
that the generated JSON restores its project, task, preferences, and daily log.

To inspect Settings in both themes, at the minimum window size, and with unsaved edits:

```sh
POMY_UI_SMOKE=1 POMY_SETTINGS_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This writes `artifacts/settings-dark.png`, `settings-light.png`, `settings-narrow.png`,
and `settings-unsaved.png` using a fresh temporary data directory.

To verify closing into the background and reopening from the launcher without a tray:

```sh
POMY_UI_SMOKE=1 POMY_BACKGROUND_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This starts focus in a disposable database, closes the window, checks that the same
session keeps counting, reopens it twice without another instance, and exits using
**Quit Pomy**. It verifies the saved timer is paused and captures
`artifacts/background-reopened.png` and `background-settings.png`.

To verify tray activation, countdown animation, and menu actions, also install Waybar,
`gdbus`, and Python's GObject bindings (`gi`) and Pillow (`PIL`), then run:

```sh
POMY_UI_SMOKE=1 POMY_TRAY_SMOKE=1 POMY_BINARY=target/release-build/release/pomy dbus-run-session -- sh scripts/test-wayland.sh
```

This runs a private tray host and uses the native tray protocol to hide/show Pomy
repeatedly, check that focus keeps counting, compose and reopen a quick note,
open Settings, and quit from the background. It verifies the note's persisted
text using disposable records and writes `artifacts/tray-settings.png`,
`tray-quick-note.png`, `tray-quick-note-narrow.png`, `tray-notes-list.png`, and
`tray-quick-note-light.png`.
It also verifies that the countdown icon changes while hidden, freezes on Pause,
advances again after Resume, and returns to the Pomy icon after Finish.
Tray pixmaps and Waybar captures are saved as `artifacts/tray-running*.png`,
`tray-paused*.png`, `tray-resumed*.png`, and `tray-completed*.png`.

## Packages

Download packages from the [latest release](https://github.com/shuvrojit/pomy/releases/latest).
For Linux, install a DEB with `sudo apt install ./pomy-1.0.0-linux-x86_64.deb`, or an
RPM with `sudo dnf install ./pomy-1.0.0-linux-x86_64.rpm`. For the tarball, run
`tar -xzf pomy-1.0.0-linux-x86_64.tar.gz` and launch the extracted
`pomy-1.0.0-linux-x86_64/bin/pomy`. For the AppImage, run
`chmod +x pomy-1.0.0-linux-x86_64.AppImage` then launch it. Windows users can run the
setup EXE or extract the portable ZIP and start `pomy.exe`. On macOS, open the matching
DMG and drag Pomy to Applications.

See the [1.0.0 release notes](docs/releases/1.0.0.md) for all asset names and platform
requirements. Linux binaries use Ubuntu 24.04 (glibc 2.39) as their build baseline.
Windows installers are unsigned. macOS apps are ad-hoc signed and not notarized, so the
first launch may require confirmation in system settings. Native interactive smoke
validation has not been performed on Windows or macOS.

Release artifacts include `SHA256SUMS`. Verify an artifact from its directory with
`sha256sum -c SHA256SUMS` (or `shasum -a 256 -c SHA256SUMS` on macOS).
Pomy has no updater; check the release page for updates. For maintainers, see
[release process](docs/RELEASING.md).

Legacy Electron data import, cloud sync, screenshots, project inference, word clouds,
and desktop-shell extensions are outside this version.

## License

Pomy and its original clock icon are licensed under the
[GNU General Public License, version 3 only (GPL-3.0-only)](LICENSE).
Release packages include the license; the source archive includes vendored Rust
dependencies and their licenses.

See [the implementation record](docs/IMPLEMENTATION.md) for the plan, module boundaries,
and red/green evidence.
