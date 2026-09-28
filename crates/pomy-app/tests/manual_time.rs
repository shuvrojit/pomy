use pomy::{Command, Engine};
use pomy_core::{ColumnRole, HistoryQuery, Mode, Phase, SessionOutcome, Stamp};
use uuid::Uuid;

const NOW: Stamp = Stamp {
    continuous_ms: None,
    monotonic_ms: 0,
    unix_ms: 10_000_000,
};

fn task(engine: &mut Engine) -> (Uuid, Uuid) {
    engine
        .dispatch(Command::AddBoard("Work".into()), NOW)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Write the outline".into(),
            },
            NOW,
        )
        .unwrap();
    let task = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    (board, task)
}

#[test]
fn manual_time_is_durable_task_time_without_changing_the_running_timer() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let (board, task_id) = task(&mut engine);
    let done = engine
        .snapshot()
        .state
        .boards
        .role_column(board, ColumnRole::Done)
        .unwrap();
    engine
        .dispatch(
            Command::MoveTask {
                id: task_id,
                column: done,
                position: 0,
            },
            NOW,
        )
        .unwrap();
    engine.dispatch(Command::Start, NOW).unwrap();
    let before = engine.snapshot().state.timer;
    let id = Uuid::new_v4();
    engine
        .dispatch(
            Command::AddManualTime {
                id,
                task_id,
                started_at_ms: 1_000_000,
                duration_minutes: 30,
            },
            NOW,
        )
        .unwrap();
    let snapshot = engine.snapshot();
    let entry = &snapshot.history[0];
    assert_eq!(entry.id, id);
    assert_eq!(entry.mode, Mode::Focus);
    assert_eq!(entry.outcome, SessionOutcome::Manual);
    assert_eq!(entry.time_for_task(task_id), 1_800_000);
    assert_eq!(entry.started_at_ms, 1_000_000);
    assert_eq!(entry.ended_at_ms, Some(2_800_000));
    assert!(entry.activities.is_empty());
    assert!(snapshot.usage.is_empty());
    assert_eq!(snapshot.state.boards.task(task_id).unwrap().column_id, done);
    assert_eq!(snapshot.state.timer.phase(), Phase::Running);
    assert_eq!(
        serde_json::to_value(&snapshot.state.timer).unwrap(),
        serde_json::to_value(before).unwrap()
    );
    assert!(engine.take_completions().is_empty());
    let selected = HistoryQuery {
        task_id: Some(task_id),
        ..Default::default()
    }
    .select(&snapshot.history);
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].duration_ms, 1_800_000);
    drop(engine);
    let reopened = Engine::open(path).unwrap().snapshot();
    assert_eq!(
        reopened
            .history
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .time_for_task(task_id),
        1_800_000
    );
}

#[test]
fn invalid_manual_time_is_rejected_without_saving_history() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let (board, task_id) = task(&mut engine);
    for (id, task, start, minutes) in [
        (Uuid::new_v4(), task_id, 1_000_000, 0),
        (Uuid::new_v4(), task_id, -90_000_000, 1441),
        (Uuid::new_v4(), task_id, NOW.unix_ms, 1),
        (Uuid::new_v4(), task_id, i64::MAX, 1),
        (Uuid::new_v4(), task_id, i64::MIN, 1),
        (Uuid::nil(), task_id, 1_000_000, 25),
        (Uuid::new_v4(), Uuid::new_v4(), 1_000_000, 25),
    ] {
        assert!(
            engine
                .dispatch(
                    Command::AddManualTime {
                        id,
                        task_id: task,
                        started_at_ms: start,
                        duration_minutes: minutes,
                    },
                    NOW
                )
                .is_err(),
            "accepted invalid entry: {id}, {start}, {minutes}"
        );
        assert!(engine.snapshot().history.is_empty());
    }
    engine
        .dispatch(
            Command::ArchiveTask {
                id: task_id,
                archived: true,
            },
            NOW,
        )
        .unwrap();
    let add = || Command::AddManualTime {
        id: Uuid::new_v4(),
        task_id,
        started_at_ms: 1_000_000,
        duration_minutes: 25,
    };
    assert!(engine.dispatch(add(), NOW).is_err());
    engine
        .dispatch(
            Command::ArchiveTask {
                id: task_id,
                archived: false,
            },
            NOW,
        )
        .unwrap();
    engine
        .dispatch(
            Command::ArchiveBoard {
                id: board,
                archived: true,
            },
            NOW,
        )
        .unwrap();
    assert!(engine.dispatch(add(), NOW).is_err());
    assert!(engine.snapshot().history.is_empty());
    assert!(engine.snapshot().error.is_none());
}

#[test]
fn retrying_an_entry_is_idempotent_and_cannot_overwrite_another_session() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let (_, task_id) = task(&mut engine);
    let id = Uuid::new_v4();
    let add = |id, minutes| Command::AddManualTime {
        id,
        task_id,
        started_at_ms: 1_000_000,
        duration_minutes: minutes,
    };
    engine.dispatch(add(id, 25), NOW).unwrap();
    engine.dispatch(add(id, 25), NOW).unwrap();
    assert_eq!(engine.snapshot().history.len(), 1);
    assert!(engine.dispatch(add(id, 30), NOW).is_err());
    assert_eq!(engine.snapshot().history[0].duration_ms, 1_500_000);

    engine.dispatch(Command::Start, NOW).unwrap();
    let running_id = engine.snapshot().state.timer.session().unwrap().id;
    assert!(engine.dispatch(add(running_id, 25), NOW).is_err());
    engine
        .dispatch(
            Command::Finish,
            Stamp {
                continuous_ms: None,
                monotonic_ms: 2_000,
                unix_ms: NOW.unix_ms + 2_000,
            },
        )
        .unwrap();
    assert!(engine.dispatch(add(running_id, 25), NOW).is_err());
    assert_eq!(engine.snapshot().history.len(), 2);
    assert_eq!(
        engine
            .snapshot()
            .history
            .iter()
            .find(|s| s.id == running_id)
            .unwrap()
            .outcome,
        SessionOutcome::Partial
    );
}

#[test]
fn manual_time_survives_backup_and_exports_only_the_selected_day_as_manual() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let (board, task_id) = task(&mut engine);
    // 1969-12-31 23:45 UTC to 1970-01-01 00:15 UTC.
    engine
        .dispatch(
            Command::AddManualTime {
                id: Uuid::new_v4(),
                task_id,
                started_at_ms: -900_000,
                duration_minutes: 30,
            },
            NOW,
        )
        .unwrap();
    let backup = directory.path().join("manual.json");
    engine
        .dispatch(Command::ExportBackup(backup.clone()), NOW)
        .unwrap();
    engine.dispatch(Command::DeleteAll, NOW).unwrap();
    engine
        .dispatch(Command::RestoreBackup(backup), NOW)
        .unwrap();
    let snapshot = engine.snapshot();
    assert_eq!(snapshot.history.len(), 1);
    assert_eq!(snapshot.history[0].outcome, SessionOutcome::Manual);
    assert_eq!(snapshot.history[0].time_for_task(task_id), 1_800_000);
    assert!(snapshot.usage.is_empty());
    let query = HistoryQuery {
        start_ms: 0,
        end_ms: 86_400_000,
        board_id: Some(board),
        task_id: Some(task_id),
        app: None,
    };
    let selected = query.select(&snapshot.history);
    assert_eq!(selected[0].duration_ms, 900_000);
    assert_eq!(selected[0].started_at_ms, 0);
    assert_eq!(selected[0].outcome, SessionOutcome::Manual);
    assert!(
        HistoryQuery {
            app: Some("Editor".into()),
            ..Default::default()
        }
        .select(&snapshot.history)
        .is_empty()
    );
    let csv = directory.path().join("manual.csv");
    engine
        .dispatch(
            Command::ExportCsv {
                path: csv.clone(),
                query,
            },
            NOW,
        )
        .unwrap();
    let records = csv::Reader::from_path(csv)
        .unwrap()
        .records()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(&records[0][3], "Manual");
    assert_eq!(&records[0][5], "Write the outline");
    assert_eq!(&records[0][6], "");
    assert_eq!(&records[0][8], "900000");
    assert_eq!(&records[0][9], "manual");
}
