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

1. Workspace, settings, persistence, and platform capability probes.
2. Timer and durable recovery.
3. Boards and accurate task accounting.
4. Foreground/idle capture and desktop controls.
5. Reports and portable data management.
6. Packaging, CI, UI validation, and release documentation.

## TDD evidence

Recorded below as each slice is completed. Cross-platform compilation and runtime
checks are reported separately; a Linux check does not validate another OS.

- Timer countdown: RED unresolved public timer API; GREEN one public behavior test passes.
