# Implementation record

## Accepted design

Rebuild the main PomodoroLogger workflows in Rust with an egui/eframe UI,
SQLite persistence, and independent OS adapters. Support Linux, Windows,
and macOS. Use one selected task, interval-based accounting, pause on detected
lock/sleep, and a non-distracting/observed-active focus ratio. Operate locally.
Wayland capture supports native Hyprland/Sway IPC; other compositors explicitly
report unavailable capture. No shell extensions or legacy import in v1.

## Agreed test seams

The user's approval of the plan and request for TDD covers these public seams:

- Domain commands and snapshots: timer transitions, interval accounting, reports.
- Storage API: persistence, recovery, migration, backup/restore.
- Platform adapters: foreground observations, capability states, interruption handling.
- Application/UI workflows: timer, board editing, history, settings.

Use fake clocks and OS fixtures only at system boundaries. Storage tests use
real temporary databases. Each behavioral slice follows failing test, minimal
implementation, passing test, then an atomic commit. Keep implementation details
out of assertions. Scaffolding and documentation do not need artificial tests.

## Milestones

1. **Workspace and public seams:** four crates, pinned Rust toolchain, capability states,
   validated settings, real SQLite storage, and native CI configuration.
2. **Timer and recovery:** focus/break schedule, pause/resume, interruption handling,
   extension, partial finish/discard, completion cycles, durable checkpoints, and recovery.
3. **Boards and task accounting:** board/column/task commands, one selected task,
   interval splitting, Markdown descriptions, estimates, archives, search, drag and button moves.
4. **Activity and desktop integration:** consent/exclusions, X11/Hyprland/Sway/Windows/macOS
   adapters, Wayland idle protocol, native sleep/session events, tray, notifications/sound,
   per-user login launch, and native or portal-approved global shortcut.
5. **Reports and data management:** daily/weekly/monthly history, calendar, app/task/board
   filtering, focus ratio and coverage, a separate Activity page for continuous application
   usage, session and usage CSV, JSON backup/restore, and deletion.
6. **Delivery:** native GUI interaction tests and isolated Linux rendering, DEB/AppImage
   packaging, NSIS/app/DMG recipes, CI workflows, documentation, and final validation.

All six implementation stages are represented in atomic commits. Native Windows/macOS
runtime acceptance and signed distribution remain outside what can be verified on this
Linux host; their exact status is tracked in [VALIDATION.md](VALIDATION.md). No remote
workflow or release has been run or published by this build session.

## Module boundaries

| Crate | Owns | Public boundary |
|---|---|---|
| `pomy-core` | Timer, boards, preferences, activity intervals, validation, reports | Commands on domain objects using supplied `Stamp`; no OS or database |
| `pomy-storage` | Schema v1, WAL snapshots/history, backup validation and replacement | `Store` with real transactional SQLite operations |
| `pomy-platform` | Clocks, foreground/idle/lock sources, native interruption events | `DesktopSource`, `Monitor`, `InterruptionWatcher`, independent capabilities |
| `pomy` | Serialized engine, worker lifetime, native controls, UI and exports | `Command`, `Snapshot`, `Runtime`, `UiState` |

```mermaid
flowchart LR
  UI[egui UI and desktop controls] -->|commands| Engine[Serialized session engine]
  OS[OS metadata and event adapters] -->|observations / interruptions| Engine
  Engine --> Core[Pure domain model]
  Engine --> DB[(SQLite WAL)]
  Engine -->|snapshots| UI
  Engine -->|durable completions| Alerts[Notification and sound worker]
```

The engine and timer run independently of GUI rendering. The foreground sampler and
alerts each have a separate worker, so a permission prompt, file dialog, or sound device
cannot block timer heartbeats. OS interruption callbacks enter the serialized command
queue independently of the foreground sampler. A storage failure pauses work and retains
uncommitted session writes until retry succeeds.

## Deliberate behavior choices

- Exactly one selected task receives time. A board can retain several In Progress cards
  without attributing the same interval to every card.
- Detected interruptions pause before charging a long unobserved gap. Automatic phase
  transitions are optional, and an interruption never automatically resumes work.
- Application usage is collected while Pomy runs after consent, including outside focus
  sessions and while its window is hidden. Only observations during a running Focus task
  attach to that task; the rest are unassigned. Window titles have separate consent, and
  app exclusions run in the engine before data is stored. Session focus reports retain
  their existing accounting, and old session activity is not backfilled into usage records.
- Reports use recorded intervals rather than multiplying elapsed session wall time.
  Pauses, task switches, repeated applications, date boundaries, and missing titles retain
  their meaning. Current distraction rules can reclassify stored observations.
- Restore validates a complete candidate before creating the prior-data backup and
  replacing database rows transactionally. Imported active timers recover paused.
- Closing hides only with an available tray; otherwise it pauses, saves, and exits.
  Launch at login and global shortcuts default off. Native shortcut conflicts and portal
  permission states remain visible to the user.
- No other process's memory is inspected or modified. Native capture reads foreground
  metadata through OS APIs; tests start and stop only their own fixture processes.

## TDD evidence

Recorded below as each slice is completed. Cross-platform compilation and runtime
checks are reported separately; a Linux check does not validate another OS.

- Timer countdown: RED unresolved public timer API; GREEN one public behavior test passes.
- Timer controls, interruptions/recovery, completion cycles, task allocation, and schedules:
  seven successive RED/GREEN behavior slices; each committed after its focused tests passed.
- Boards: RED public workflow APIs missing; GREEN creation/reordering, editing/archiving,
  and selected-task completion scenarios pass.
- Activity and consent: RED missing timeline/report/privacy APIs; GREEN repeated app visits,
  unknown gaps, an independently calculated 66.67% focus / 80% coverage example, and
  metadata exclusion scenarios pass.
- Persistence: real SQLite RED/GREEN tests cover close/reopen, idempotent completion,
  settings backup/restore, rejection of malformed references, and preservation of existing data.
- Wayland: parser/selection RED/GREEN tests plus a real Unix-socket Sway fixture cover
  floating windows, Unicode titles, disconnects, and no silent XWayland fallback.
  The socket test requires sandbox escalation locally because socket creation is restricted.
- Runtime: RED missing serialized application/background APIs; GREEN window-independent
  checkpoint/recovery, commands, and completion delivery scenarios.
- UI: successive RED/GREEN interaction tests for timer, board/task creation, task editor,
  privacy consent, history coverage, destructive-action confirmation, extension/discard,
  and button-based completion/archive. Real rendering also runs in a private headless Sway.
- Desktop controls: RED/GREEN policy, login-entry quoting, and portal-trigger translation;
  native implementation compilation is separate from actual desktop runtime checks.
- Native interruptions: RED a short sleep/lock event left work running; GREEN callbacks
  pause immediately and locked sessions cannot resume until unlock.
- Native Wayland idle: RED actual isolated Sway returned no idle reading; GREEN the
  `ext-idle-notify` implementation receives idle events with capture disabled.
- Extension at expiry: RED a five-minute extension doubled the next auto-started break;
  GREEN the completed focus is saved and the break retains its configured duration.
- Backup validation: RED overflowing timestamps and hidden pending session writes were
  accepted; GREEN both are rejected without replacing existing records.
- Restore form state: RED saving an open form after restore re-enabled old capture settings;
  GREEN the form follows restored preferences. Reset behavior already passed verification.
- Storage failures: real SQLite abort triggers verify rollback, visible pause/error,
  retained pending work, retry, and no duplicate history. This verification passed against
  the existing failure-handling implementation.
- Idle checkpoints: RED a stopped timer attempted a database write after five seconds;
  GREEN stopped timers remain usable without idle checkpoint writes.
- Capability loss: RED failed idle/lock queries still claimed Available; GREEN those
  capabilities are downgraded independently of foreground capture.
- Imported completion counter: RED completing a validly typed checkpoint with a maximum
  counter panicked; GREEN the counter saturates and session completion still persists.

Each red/green slice is committed with its passing tests. Tests added solely to verify
existing behavior are identified as verification; scaffolding, packaging metadata,
documentation, and lint cleanup do not manufacture failing behavioral tests.
