# Validation record

Local verification on 2026-09-06, Linux x86_64, Rust 1.96.0, glibc 2.44.
Board, analytics, settings, and timer UI validation refreshed on 2026-09-07 on the same host.
Background operation, explicit Quit, and tray activation validated on 2026-09-08.
Board dragging and drop placement validated on 2026-09-08.
Task editor layout, keyboard controls, and save recovery validated on 2026-09-08.
Daily Markdown logging, task mentions, date selection, and save recovery validated
on 2026-09-27 on the same host.
Interval automatic backup scheduling and Settings controls validated on 2026-09-27.
Logger calendar navigation, date selection, and compact layout validated on 2026-09-27.
Separate quick-note storage, autosave, and tray access validated on 2026-09-27.
Board creation layout, name validation, and save recovery validated on 2026-09-27.
Note and daily-log clipboard controls validated on 2026-09-27.
Board and column option menus and naming dialogs validated on 2026-09-27.
Tray progress-pie rendering and timer-state transitions validated on 2026-09-28.
Continuous application usage, task attribution, and usage exports validated on 2026-09-28.
Session timeline cards, grouped activity, and compact layouts validated on 2026-09-28.
Separate Activity navigation, filters, and compact sidebar layout validated on 2026-09-28.
Activity recording controls and the Settings shortcut validated on 2026-09-28.
Cross-compilation checks below verify Rust types; they do not execute another OS.

## Automated checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed |
| Workspace Clippy, all targets, warnings denied | Passed |
| Workspace tests | 175 passed; one native compositor test intentionally ignored in the ordinary suite |
| Session timeline, analytics, and Activity interaction tests | 16 passed, including separate destinations, independent dates/filters, recording status, and the Settings shortcut |
| Activity settings in private Sway (debug build) | Tracking settings opens the Activity section with its on/off switch visible; dark/light and 760×560 layouts inspected; clean exit passed |
| Session timeline in private Sway (debug build) | Repeated terminal activity becomes five blocks from 22 records; app titles, task context, time ranges, and durations inspected in dark/light, narrow, and 760×560 layouts; Ctrl+Q exits cleanly |
| Native Wayland idle test in private headless Sway | Passed separately with capture disabled |
| Release app rendered in private Sway | Timer, Boards, History, Activity, Logger, Notes, and Settings inspected; keyboard navigation and clean exit passed |
| Release sidebar controls in private Sway | Expanded and collapsed light/dark layouts inspected; keyboard theme switching and collapse passed |
| Populated board preview in private Sway (debug build) | Dark, light, and 760×560 layouts inspected with six sample tasks; keyboard navigation, theme switching, and clean exit passed |
| Board creation dialog in private Sway (debug build) | Dark/light and 760×560 layouts inspected; initial focus and Enter create one board with Todo, In Progress, and Done; existing fixture boards and tasks remain intact |
| Board and column menus in private Sway (debug build) | Both popups inspected in dark/light and 760×560 layouts; full-width actions, section spacing, protected-column explanation, and disabled states remain visible; clean keyboard exit passed |
| Board dragging in private Sway (debug build) | Native virtual-pointer drags move a task between columns and reorder it; preview, source fade, destination highlight, and insertion line inspected; saved order and task count verified after exit |
| Task editor in private Sway (debug build) | Dark/light editors, rendered Markdown preview, and 760×560 layout inspected; initial title focus, keyboard editing and save, and durable title/description/estimate verified with disposable data |
| Daily logger in private Sway (debug build) | Today edited and persisted after Quit; previous-day Markdown and task mention preserved; dark/light previews and populated 760×560 editor inspected |
| Logger calendar in private Sway (debug build) | Dark/light and 760×560 popups inspected; month arrows stay open, six-week grid fits, and selecting a logged day displays its existing Markdown |
| Quick notes in private Sway with Waybar (debug build) | Tray action opens the composer from the background; repeated activation accepts further typing into the same note; hide/reopen preserves text and the running focus session; Notes list and dark/light/760×560 composers inspected |
| Automatic backups in private Sway (debug build) | Enabled six-hour schedule generated a JSON backup; restore recovered project/task/preferences/daily log and its mention; folder, interval, last/next status, dark/light themes, and 760×560 layout inspected |
| Populated analytics preview in private Sway (debug build) | Day/week/month charts, dark/light themes, stacked panels, and 760×560 layout inspected; keyboard range switching and clean exit passed |
| Continuous application usage in private Sway (debug build) | With the timer Ready, title-free unassigned Zenity usage keeps increasing after Pomy's window closes; relaunch restores the same instance, Activity renders usage in dark/light and 760×560 layouts, and Ctrl+Q saves and exits |
| Settings preview in private Sway (debug build) | Dark/light forms and 760×560 layout inspected; keyboard toggling exposes unsaved edits with visible save/discard actions; clean exit passed |
| Timer preview in private Sway (debug build) | Dark/light timer and narrow task picker inspected; keyboard search, selection, and starting focus from a selected break verified against persisted application state |
| Background operation in private Sway without a tray | Closing removes the window while the original process and focus session keep running; launching twice reopens a single window; Settings Quit pauses, saves, and exits; minimum-size Settings and reopened timer inspected |
| Tray activation in private Sway with Waybar (debug and release builds) | Native StatusNotifier activation hides/shows repeatedly without pausing focus; clicking after a normal close reopens the window; tray Show and Settings show the window; Quit from the background saves and exits |
| Tray progress pie in private Sway with Waybar (release build) | Native IconPixmap advances while hidden, freezes when paused, advances again after resume, and returns to the Pomy icon on completion; starting the next break and quitting from the background preserves a paused session |
| Windows complete application Clippy/type check | Passed using `x86_64-pc-windows-gnu` |
| Apple Silicon macOS platform Clippy/type check | Passed using `aarch64-apple-darwin` |
| Intel macOS platform type check | Passed using `x86_64-apple-darwin` |
| Optimized Linux release build | Passed with the locked dependency set |
| Initial Linux DEB | Archive inspected; packaged executable hash matches the release binary; executable mode, desktop entry, icons, license, and docs present |
| Initial Linux AppImage | Code and read-only data match the release executable; private Sway idle, four-screen keyboard navigation, and clean exit passed |

Local packages and their SHA-256 checksums are in `artifacts/packages/`. These files
are build outputs and are intentionally not committed. The local glibc 2.44 build is
for this machine; use the native CI packaging workflow for an Ubuntu 24.04 baseline.
The AppImage packager adds a relative library search path to its executable, so its
whole-file executable hash differs from the unmodified DEB binary; code/data sections
were compared directly after extraction.

Those packages predate the UI refreshes. Rebuild packages or use `make install`
to include the current interface and background behavior. Windows application type
checking was repeated for the current changes; its Clippy check and the macOS
checks refer to the initial build. Native runtime checks were performed on Linux.

The Windows check uses the installed SQLite pkg-config metadata to avoid needing a
Windows C linker for `cargo check`/Clippy. It does not produce a Windows executable:

```sh
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 PKG_CONFIG_ALLOW_CROSS=1 cargo clippy -p pomy --target x86_64-pc-windows-gnu --locked -- -D warnings
cargo clippy -p pomy-platform --target aarch64-apple-darwin --locked -- -D warnings
cargo check -p pomy-platform --target x86_64-apple-darwin --locked
```

Tests cover countdown and interruption ordering, recovery, task switches and pauses,
break cycles, extensions at expiry, imported counter overflow, privacy redaction,
unknown observations, focus ratio/coverage, interval filtering, and board invariants.
Real SQLite fixtures cover reopen, idempotence, write failure rollback/retry, backup
replacement, malformed input rejection, and deletion. GUI interaction tests cover
the primary user workflows, sidebar collapse and navigation, persistent theme changes,
board creation in both sidebar sizes at the 760×560 minimum window size, and preservation
of unsaved settings when changing themes. The four sidebar tests were observed
failing before their implementations and passing afterward. Native desktop integrations
have both policy tests and OS-specific compilation checks; the policy tests do not prove
a desktop service exists.

The logger adds seven Engine/storage checks for dated Markdown persistence,
independent updates and clearing, canonical date validation, backup/restore,
legacy payload compatibility, deletion semantics, and storage retry. Nine public
GUI/Engine interaction checks cover date switching and reopening, Unicode task
mentions, calendar selection and invalid dates at 760×560, draft recovery,
renamed/archived task links, literal `@` text after cancellation, delayed saves
followed by undo, saving without rendering another frame, and rejected saves after
an unrelated storage error. The delayed-save and rejected-save cases were observed
failing before their fixes. Saves are acknowledged only after a successful commit;
the desktop host continues saving in the background and drains drafts before Quit.

The calendar refresh adds three GUI checks through the same public UI/Engine seam.
Month browsing stays open until a date is chosen; adjacent-month dates open their
saved entries; Today, keyboard navigation, Escape, and reopening preserve the
expected date and draft. Accessibility descriptions identify days with logs.
A six-week month keeps its navigation, corner dates, and Today action visible at
760×560 in both themes, with comfortable day targets and keyboard selection.
The closing-on-navigation bug and missing Today shortcut were observed failing
before their fixes passed.

Quick notes use separate timestamped records with backward-compatible JSON defaults.
Four Engine/storage checks cover edits, reopen, timestamp ordering, receipt-after-commit,
retry, backup/restore, old payloads, and deletion scope. GUI checks cover the Notes list,
search and confirmed deletion, automatic save and reopening, repeated tray-style opens,
failure recovery, delayed acknowledgements followed by background saves, and long notes
at 760×560 in both themes. A recreated-context test reproduces the native Wayland
focus loss after repeated tray activation and verifies that typing resumes in the
same note. Another regression test keeps a covered task draft unchanged when the
quick composer receives save/close shortcuts. Quick notes never write into the
daily journal. The missing list/search controls, lost leading whitespace, native
refocus issue, and covered-editor shortcut issue were observed failing before
their fixes passed.

Clipboard controls add three GUI checks for full note bodies and the selected
day's Markdown in Write and Preview, including Unicode, whitespace, and task links.
The checks inspect egui's clipboard output at the public UI boundary. Empty editors
disable copying, failed saves still allow copying the latest draft, and controls
fit 760×560 in both themes. The missing note and log actions were observed failing
before implementation. Copying does not edit or remove the source text.

Automatic backups add two core checks for validation and old preference payloads,
four Engine/filesystem checks for restorable JSON, restart scheduling, a single
overdue catch-up, folder errors with bounded retry, interval/folder changes,
disabling, and re-enabling between ticks. Three GUI checks cover choosing and saving
a six-hour interval, folder validation and discard at 760×560, and preserving
unsaved settings when backup status changes. The initial missing controls and the
skipped first backup after re-enabling were observed failing before their fixes.
Destination writes use an independent worker; final JSON files are published
atomically with unique names. Schedule success receipts are local to the database
directory, so they survive restart without becoming imported preferences.

The board refresh adds test-first checks for keyboard board creation/cancellation,
direct column task creation with durable placement, search feedback and board context,
and vertical card stacking with three lanes fitting the desktop window. The layout
regression was caught in a populated native preview, reproduced in the GUI test, and
fixed before the final visual checks. The native fixture includes long task titles and
captures dark, light, and 760×560 layouts without opening existing records.

The board creation dialog adds four GUI checks through `UiState` and a real Engine
with temporary SQLite. They cover draft retention on outside clicks and explicit
discard; blank-name feedback, focus, and reachable controls in both themes;
preserving the name after a failed write and retrying exactly once; and delayed
creation blocked by another storage failure. The last check includes an existing
same-named board and verifies recovery through the global retry action after closing
the dialog. Missing close/validation controls, premature dismissal on failed saves,
and a stranded creation request were observed failing before their fixes passed.
Native captures are in `artifacts/board-composer-{dark,light,narrow}.png`; the fixture
reopens the engine after Quit to verify the new board and its three default columns.

Board and column options add six GUI checks at the same public UI/Engine boundary.
Rename dialogs focus the current name and reopen with its saved value; blank names
stay in the dialog with an explanation; column renaming preserves its role; adding
a column creates one custom stage. Failed board/column naming writes retain the
draft until retry succeeds. Menu actions add tasks to the selected column, reorder
columns, archive boards, and only remove empty custom columns. Archived tasks also
prevent removal. All menu actions and rename controls fit 760×560 in both themes.
Missing naming dialogs, the absent per-column Add task action/removal explanation,
and premature dismissal on failed naming writes were observed failing before fixes.
Native captures are `artifacts/options-board-{dark,light,narrow}.png` and
`options-column-{dark,light,narrow}.png`, produced with disposable fixture data.

The drag refresh adds four GUI checks using pointer events and real temporary SQLite:
dragging from the card body into an empty lane saves only on release; dropping below
a card places the task after it within or across lanes; Esc and outside drops cancel;
and dropping between cards preserves the intended order. The first two checks were
observed failing before implementation. Existing Focus, Edit, Complete, and task-menu
tests caught an input-priority regression and pass with the final drag surface.

The task editor refresh adds four GUI tests through `UiState` and the real engine
with temporary SQLite databases. They cover blank-title validation and reachable
controls at 760×560; title focus, Markdown Write/Preview, and keyboard saving of all
three fields; preserving drafts on outside clicks and discarding them with Escape;
and retaining failed writes until Retry save succeeds. Each behavior was observed
failing before its implementation passed. A SQLite trigger simulates a write failure;
reopening the engine verifies the old durable value before retry and the edited
value afterward. Existing board Edit, Focus, Complete, and menu tests still pass.
The native smoke uses short pointer clicks for Edit and Preview, a virtual keyboard
for editing and Ctrl+Enter saving, and checks the persisted task after exit. All
fields and footer actions fit the minimum window size. The pointer helper keeps
its existing drag gesture for distinct coordinates and uses a short click for
identical coordinates. Captures are in `artifacts/editor-{dark,light,narrow,preview}.png`.
The native check uses the Wayland virtual-pointer protocol through safe client APIs
in the disposable compositor, then reopens the fixture engine to verify placement.

The initial analytics refresh adds three red/green GUI tests against real temporary SQLite
history: hourly buckets split a session at midnight and exclude its pause; board and
application filtering updates the summary, donut legend, and focus chart together;
and monthly bars honor task filters, include zero days, and handle empty ranges.
Unknown observations remain unknown, and application filtering can be cleared in one
action. The native analytics fixture seeds fourteen days of disposable sessions for
day/week/month, light/dark, stacked, and minimum-size previews.

The expanded analytics refresh adds two red/green GUI tests: chart data, calendar,
task estimates, session activities, and breaks are available without opening any
disclosure control; empty task, session, and break sections explain their state at
760×560. Existing chart/filter tests read the initially expanded chart data. The
native fixture now includes breaks, and tall dark/light and narrow previews expose
every detail card for inspection.

The settings refresh adds six red/green GUI tests: saving preference and timer edits
together, keeping validation actions within the minimum window size, reporting storage
failures until a retry succeeds, preserving drafts when deletion is cancelled, and
entering excluded applications on separate lines, and keeping controls inside the
window when resizing between desktop and minimum widths. The storage-failure check uses a
temporary SQLite failure fixture; reopening the engine verifies the persisted values.
Existing consent, theme/draft, deletion, and backup-restore checks use the new form.

The timer refresh adds four red/green GUI tests: searching active tasks and preserving
per-task time when switching; starting focus from ready, running, paused, or completed
breaks without losing recorded break time; keeping long task names selectable at
760×560; and keyboard search, selection, and starting focus without returning to the
sidebar. The existing lock-event test also verifies that the new focus action cannot
resume a locked timer. The native timer fixture verifies persisted selection and
recorded focus through the engine after keyboard interaction and a clean app exit.

The background change first reproduced two failures: the desktop policy rejected
background operation without a tray, and a native Wayland close left the window
visible. Both pass after keeping the runtime and desktop controls alive independently
of the Linux window. A second launch signals the existing instance using its data
directory; it does not open another engine or recover/pause the running session.
The native regression checks the same session advances while no window exists,
then verifies two close/reopen cycles and a durable paused session after Settings
Quit. Ctrl+Q also passed a native run. A red/green GUI test verifies Quit is reachable
at 760×560, produces one explicit exit request, and does not save unrelated settings
drafts. Existing policy coverage retains the opt-out for closing to exit.

Five tray-rendering checks use the public renderer with a real Engine, fake stamps,
and temporary SQLite. They cover second-by-second countdown changes, pause/resume,
early and natural completion, distinct focus/break colors at equal remaining time,
extensions, discard, and automatic break transitions. Missing animation and mode
colors were observed failing before implementation. The filled-pie update first
failed because completion showed a check mark and the active icon had a dark
center with digits. Ready and completed timers now share the Pomy icon. Active
icons show solid remaining/elapsed sectors without text, pause bars, or a hole.
Tests check the half-pie geometry at 16, 24, and 32 pixels in running and paused
states, and equal progress with different durations produces identical icons.
Tray updates use the existing timer heartbeat while visible or hidden; there is
no independent animation clock. Ready, paused, and completed icons stay still. The static window
icon remains independent of the tray countdown.

The native animation regression first failed against the static icon while the
window was hidden. The release build passes the expanded private Sway/Waybar check
in about 50 seconds: D-Bus pixmaps change during focus, stay fixed after Pause,
change again after Resume, and return to the Pomy icon after Finish. Phase
checks wait for both persisted timer state and the published tooltip before
reading icons. Ready and completed pixmaps must match, and running, paused,
resumed, and break pie interiors must be fully opaque. The test then starts a new
break and verifies that Quit saves it paused. Existing show/hide and quick-note
checks still pass. Exported tray pixmaps
and native captures of running, paused, resumed, and completed states are in
`artifacts/tray-{running,paused,resumed,completed}*.png`; the native running, paused,
and completed appearances were inspected. The installed binary's SHA-256 matches
the tested release build.

The tray-toggle regression first failed because activating the icon only showed
the window. The native check now passes through StatusNotifier activation and
DBusMenu actions with a private Waybar tray host. It starts focus from the tray,
verifies the same session advances while hidden, toggles through repeated window
recreations, checks explicit Show and Settings, reopens after a normal window close,
and quits with a saved paused session. The final check also passed on the release binary.
The Windows adapter now handles a single left-button release and keeps the context
menu on right-click; its application type check passed. Windows and macOS mouse
events still require native runtime acceptance.

Continuous usage has independent Engine, storage, and GUI coverage. Engine tests
record without starting a timer, split attribution when tasks change or focus ends,
keep paused/break time unassigned, exclude sleep gaps and locked observations,
apply consent changes between samples, and retry failed checkpoints without losing
or duplicating intervals. CSV tests verify date clipping and formula escaping.
Restore tests preserve live usage in the pre-restore safety copy and verify that
restoring or deleting history resets the recorder. The safety-copy omission,
disabled-recording leak, sleep-gap attribution, and failed-checkpoint retry were
observed failing before their fixes.

Storage tests cover idempotent interval upserts, transactional failures, JSON backup
round trips, legacy database/backup migration, malformed usage rejection, and
historical task targets after moving a task between boards. GUI tests verify
application usage outside focus, task-filtered attached/unassigned totals, title
redaction, and enabled/disabled empty states without changing focus totals.

The private usage smoke keeps the timer Ready, opens its own Zenity dialog, closes
Pomy's window normally, and verifies title-free unassigned usage continues growing.
It then reopens the same instance, captures the separate Activity page at 1280×900
in dark/light and at 760×560, and quits through Ctrl+Q. The probe waits for persisted
checkpoints instead of assuming a fixed sleep is enough. Run with
`POMY_UI_SMOKE=1 POMY_USAGE_SMOKE=1 dbus-run-session -- sh scripts/test-wayland.sh`;
set `POMY_BINARY=target/release-build/release/pomy` to check the optimized build.

The session timeline refresh adds five public UI/Engine checks for grouping
consecutive matching records without changing durable history, revealing and hiding
individual spans, preserving pauses and task switches under filtering, keeping long
titles and time columns readable at 760×560 in both themes, and explaining sessions
with no app observations while retaining their task context. Missing grouping,
overlong titles, and the missing empty state were observed failing before their
fixes. Existing analytics filters and initially expanded sections still pass.

The session fixture reproduces 18 repeated terminal records, a long browser title,
idle and unknown observations, and multiple task assignments. Use
`POMY_UI_SMOKE=1 POMY_SESSION_SMOKE=1 dbus-run-session -- sh scripts/test-wayland.sh`
for private dark/light, narrow, and minimum-size previews.

Activity has its own sidebar destination, usage-only application picker, date range,
and filters. Public UI/Engine checks verify navigation in both sidebar sizes,
preserved Activity selections after changing History's date, separate application
lists, task-filtered totals, empty states, and export availability. The missing
Activity route and overflowing sidebar footer were observed failing before their
fixes. All seven destinations and the theme controls fit the minimum window size.

Two further public UI/Engine tests cover the Activity switch and Settings shortcut.
Saving Off closes the current usage interval without stopping focus or deleting old
records; saving On starts a fresh interval on the next observation. Discard retains
the saved setting, window-title consent is preserved, and reopening retains the
preference and recorded history. The shortcut reveals the control at 760×560 in both
themes, and Activity reports the saved on/off state. The missing switch label and
status/shortcut were observed failing before implementation. Use
`POMY_UI_SMOKE=1 POMY_ACTIVITY_SETTINGS_SMOKE=1 dbus-run-session -- sh scripts/test-wayland.sh`
for native previews of the shortcut and recording controls.

## Native desktop acceptance

The headless script uses a fresh runtime directory, a private D-Bus session, and an
isolated Sway compositor with software GLES rendering. Its idle probe receives real
Wayland events. It launches a disposable Pomy instance, compositor, and test helpers,
then closes them.
It never changes another application's memory, attaches a debugger, or suspends the host.

The following need interactive checks on each intended release desktop:

| Scenario | Acceptance |
|---|---|
| Lock/sleep/resume | Active focus pauses; sleep is excluded; unlock does not resume automatically |
| Tray and close | Primary activation toggles window visibility without pausing; right-click opens the menu; menu can show/pause/finish/quit; launcher reopens Pomy even if the tray host disappears; disabling background operation makes closing pause, save, and exit |
| Notifications and audio | Exactly one alert per durable completed phase; preferences control each channel independently |
| Native shortcut conflict | Conflict appears in Settings; another application's binding is not removed |
| Wayland portal approval | Approve, cancel, change, and revoke the shortcut; actual desktop binding is shown |
| macOS Accessibility | Denied permission leaves title capture unavailable; explicit grant enables supported titles |
| Login launch | Enable and disable only the current user's Pomy entry; launch preserves a custom data path |
| Package install/uninstall | Icons and shortcuts work; uninstall preserves user records by default |
| Unsupported Wayland capture | Timer/boards/history work; missing capture stays explicit with unknown coverage |

Windows/macOS installers and runtime behavior have not been executed on this Linux
host. Full application native compilation, tests, and packaging are configured in CI.
No remote CI run is claimed. Signed/notarized distribution and Linux portability testing
against older glibc versions are not part of these local results.
