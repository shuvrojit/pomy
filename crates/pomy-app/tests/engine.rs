use pomy::{Command, Engine};
use pomy_core::{Phase, Stamp};

fn at(seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        monotonic_ms: seconds * 1_000,
        unix_ms: 1_700_000_000_000 + seconds as i64 * 1_000,
    }
}

#[test]
fn timer_commands_persist_work_and_recover_paused_without_requiring_a_window() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(Command::AddBoard("Build".into()), at(0))
        .unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.dispatch(Command::Pause, at(2)).unwrap();
    drop(engine);
    let mut recovered = Engine::open(&path).unwrap();
    assert_eq!(recovered.snapshot().state.timer.phase(), Phase::Paused);
    assert_eq!(recovered.snapshot().state.timer.remaining_ms(), 1_498_000);
    recovered.dispatch(Command::Start, at(10)).unwrap();
    recovered.dispatch(Command::Finish, at(11)).unwrap();
    let snapshot = recovered.snapshot();
    assert_eq!(snapshot.history.len(), 1);
    assert_eq!(snapshot.history[0].duration_ms, 3_000);
    assert_eq!(snapshot.state.boards.boards[0].name, "Build");
}

#[test]
fn background_ticks_checkpoint_and_finalize_sessions_before_any_ui_acknowledgement() {
    use pomy_core::TimerSettings;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(
            Command::ConfigureTimer(TimerSettings {
                focus_minutes: 1,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    for second in 1..=6 {
        engine.tick(at(second), None).unwrap();
    }
    drop(engine);
    let mut recovered = Engine::open(&path).unwrap();
    assert_eq!(recovered.snapshot().state.timer.remaining_ms(), 55_000);
    recovered.dispatch(Command::Start, at(10)).unwrap();
    for second in 11..=65 {
        recovered.tick(at(second), None).unwrap();
    }
    assert_eq!(recovered.snapshot().history.len(), 1);
    assert_eq!(recovered.take_completions().len(), 1);
    recovered.tick(at(66), None).unwrap();
    assert!(recovered.take_completions().is_empty());
    assert_eq!(Engine::open(&path).unwrap().snapshot().history.len(), 1);
}

#[test]
fn board_commands_keep_task_accounting_and_edits_durable() {
    use pomy_core::ColumnRole;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), at(0))
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Draft".into(),
            },
            at(0),
        )
        .unwrap();
    let task = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    engine
        .dispatch(
            Command::EditTask {
                id: task,
                title: "Publish".into(),
                description: "**Ship** the guide".into(),
                estimate: 50,
            },
            at(0),
        )
        .unwrap();
    engine.dispatch(Command::FocusTask(task), at(0)).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    let done = engine
        .snapshot()
        .state
        .boards
        .role_column(board, ColumnRole::Done)
        .unwrap();
    engine
        .dispatch(
            Command::MoveTask {
                id: task,
                column: done,
                position: 0,
            },
            at(3),
        )
        .unwrap();
    engine.dispatch(Command::Finish, at(5)).unwrap();
    engine
        .dispatch(
            Command::ArchiveBoard {
                id: board,
                archived: true,
            },
            at(5),
        )
        .unwrap();
    let restored = Engine::open(&path).unwrap().snapshot();
    assert_eq!(restored.history[0].time_for_task(task), 3_000);
    assert_eq!(restored.history[0].unassigned_ms(), 2_000);
    assert!(restored.state.timer.selected_target().is_none());
    assert!(restored.state.boards.boards[0].archived);
    let task = restored.state.boards.task(task).unwrap();
    assert_eq!(task.title, "Publish");
    assert_eq!(task.description, "**Ship** the guide");
    assert_eq!(task.estimate_minutes, 50);
}

#[test]
fn customize_columns_and_archive_tasks_without_losing_history() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(Command::AddBoard("Old".into()), at(0))
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::RenameBoard {
                id: board,
                name: "Research".into(),
            },
            at(0),
        )
        .unwrap();
    engine
        .dispatch(
            Command::AddColumn {
                board,
                name: "Review".into(),
            },
            at(0),
        )
        .unwrap();
    let column = engine.snapshot().state.boards.boards[0].columns[3].id;
    engine
        .dispatch(
            Command::RenameColumn {
                id: column,
                name: "Feedback".into(),
            },
            at(0),
        )
        .unwrap();
    engine
        .dispatch(
            Command::ReorderColumn {
                board,
                id: column,
                position: 1,
            },
            at(0),
        )
        .unwrap();
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Read paper".into(),
            },
            at(0),
        )
        .unwrap();
    let task = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    engine.dispatch(Command::FocusTask(task), at(0)).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine
        .dispatch(
            Command::ArchiveTask {
                id: task,
                archived: true,
            },
            at(2),
        )
        .unwrap();
    engine.dispatch(Command::Finish, at(3)).unwrap();
    engine
        .dispatch(Command::RemoveColumn(column), at(3))
        .unwrap();
    let restored = Engine::open(path).unwrap().snapshot();
    assert_eq!(restored.state.boards.boards[0].name, "Research");
    assert_eq!(restored.state.boards.boards[0].columns.len(), 3);
    assert!(restored.state.boards.search("paper").is_empty());
    assert_eq!(restored.history[0].time_for_task(task), 2_000);
    assert_eq!(restored.history[0].unassigned_ms(), 1_000);
}

#[test]
fn privacy_changes_clear_observations_immediately_and_invalid_settings_are_visible() {
    use pomy_core::{Activity, Preferences};
    use pomy_platform::{Capabilities, PlatformSample};
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let prefs = Preferences {
        capture_activity: true,
        capture_titles: true,
        ..Default::default()
    };
    engine.dispatch(Command::Preferences(prefs), at(0)).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine
        .tick(
            at(1),
            Some(PlatformSample {
                activity: Activity::App {
                    name: "Editor".into(),
                    title: Some("Private".into()),
                },
                locked: Some(false),
                capabilities: Capabilities::default(),
            }),
        )
        .unwrap();
    engine
        .dispatch(Command::Preferences(Preferences::default()), at(2))
        .unwrap();
    engine.dispatch(Command::Finish, at(3)).unwrap();
    let snapshot = engine.snapshot();
    assert!(matches!(
        snapshot.history[0].activities.last().unwrap().activity,
        Activity::Unknown(_)
    ));
    let invalid = Preferences {
        idle_minutes: 0,
        ..Default::default()
    };
    assert!(
        engine
            .dispatch(Command::Preferences(invalid), at(3))
            .is_err()
    );
    assert!(engine.snapshot().notice.unwrap().contains("Idle threshold"));
    assert_eq!(engine.snapshot().state.preferences.idle_minutes, 5);
    assert!(engine.snapshot().error.is_none());
}

#[test]
fn extended_work_can_be_unassigned_and_discarded_before_switching_modes() {
    use pomy_core::Mode;
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.dispatch(Command::Extend(10), at(1)).unwrap();
    engine.dispatch(Command::Unassign, at(2)).unwrap();
    engine.dispatch(Command::Pause, at(3)).unwrap();
    assert_eq!(engine.snapshot().state.timer.remaining_ms(), 2_097_000);
    engine.dispatch(Command::Discard, at(3)).unwrap();
    engine
        .dispatch(Command::Mode(Mode::LongBreak), at(3))
        .unwrap();
    let snapshot = engine.snapshot();
    assert!(snapshot.history.is_empty());
    assert_eq!(snapshot.state.timer.remaining_ms(), 900_000);
    assert_eq!(snapshot.state.timer.phase(), Phase::Ready);
}

#[test]
fn desktop_toggle_actions_are_serialized_against_current_timer_state() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine.dispatch(Command::Toggle, at(0)).unwrap();
    engine.dispatch(Command::Toggle, at(2)).unwrap();
    assert_eq!(engine.snapshot().state.timer.phase(), Phase::Paused);
    assert_eq!(engine.snapshot().state.timer.remaining_ms(), 1_498_000);
    engine.dispatch(Command::Toggle, at(10)).unwrap();
    engine.dispatch(Command::Finish, at(11)).unwrap();
    assert_eq!(engine.snapshot().history[0].duration_ms, 3_000);
}

#[test]
fn native_sleep_and_lock_events_pause_even_between_heartbeat_ticks() {
    use pomy_core::PauseReason;
    use pomy_platform::DesktopEvent;
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine
        .dispatch(
            Command::DesktopEvent(DesktopEvent::Pause(PauseReason::Sleeping)),
            at(1),
        )
        .unwrap();
    engine.tick(at(3), None).unwrap();
    assert_eq!(engine.snapshot().state.timer.remaining_ms(), 1_499_000);
    assert_eq!(
        engine.snapshot().state.timer.pause_reason(),
        Some(PauseReason::Sleeping)
    );
    engine
        .dispatch(
            Command::DesktopEvent(DesktopEvent::LockChanged(Some(true))),
            at(3),
        )
        .unwrap();
    assert!(engine.dispatch(Command::Start, at(3)).is_err());
    assert!(engine.dispatch(Command::StartFocus, at(3)).is_err());
    assert_eq!(engine.snapshot().state.timer.phase(), Phase::Paused);
    engine
        .dispatch(
            Command::DesktopEvent(DesktopEvent::LockChanged(Some(false))),
            at(4),
        )
        .unwrap();
    engine.dispatch(Command::Start, at(4)).unwrap();
    engine.dispatch(Command::Finish, at(5)).unwrap();
    assert_eq!(engine.snapshot().history[0].duration_ms, 2_000);
}

#[test]
fn extending_at_completion_does_not_extend_the_automatically_started_break() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(
            Command::ConfigureTimer(pomy_core::TimerSettings {
                focus_minutes: 1,
                auto_start: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    for second in 1..60 {
        engine.tick(at(second), None).unwrap();
    }
    engine.dispatch(Command::Extend(5), at(60)).unwrap();
    let snapshot = engine.snapshot();
    assert_eq!(snapshot.state.timer.mode(), pomy_core::Mode::ShortBreak);
    assert_eq!(snapshot.state.timer.remaining_ms(), 300_000);
    assert_eq!(snapshot.history.len(), 1);
}

#[test]
fn failed_checkpoints_pause_and_retry_without_losing_or_duplicating_work() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_checkpoint BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture storage failure'); END;").unwrap();
    for second in 1..5 {
        engine.tick(at(second), None).unwrap();
    }
    assert!(engine.tick(at(5), None).is_err());
    assert_eq!(engine.snapshot().state.timer.phase(), Phase::Paused);
    assert!(engine.snapshot().error.is_some());
    assert!(engine.dispatch(Command::Start, at(6)).is_err());
    fixture
        .execute_batch("DROP TRIGGER refuse_checkpoint;")
        .unwrap();
    engine.dispatch(Command::RetrySave, at(7)).unwrap();
    assert!(engine.snapshot().error.is_none());
    engine.dispatch(Command::Start, at(8)).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_history BEFORE INSERT ON sessions BEGIN SELECT RAISE(ABORT, 'fixture history failure'); END;").unwrap();
    assert!(engine.dispatch(Command::Finish, at(9)).is_err());
    assert!(engine.snapshot().history.is_empty());
    let persisted = pomy_storage::Store::open(&path).unwrap();
    assert_eq!(persisted.load().unwrap().timer.phase(), Phase::Running);
    assert!(persisted.sessions().unwrap().is_empty());
    fixture
        .execute_batch("DROP TRIGGER refuse_history;")
        .unwrap();
    engine.dispatch(Command::RetrySave, at(10)).unwrap();
    engine.dispatch(Command::RetrySave, at(11)).unwrap();
    let recovered = Engine::open(&path).unwrap().snapshot();
    assert_eq!(recovered.history.len(), 1);
    assert_eq!(recovered.history[0].duration_ms, 6_000);
    assert_eq!(recovered.state.timer.phase(), Phase::Completed);
}

#[test]
fn a_stopped_timer_does_not_write_idle_checkpoints() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let fixture = rusqlite::Connection::open(path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_checkpoint BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'unexpected idle write'); END;").unwrap();
    engine.tick(at(5), None).unwrap();
    engine.tick(at(10), None).unwrap();
    assert_eq!(engine.snapshot().state.timer.phase(), Phase::Ready);
    assert!(engine.snapshot().error.is_none());
}
