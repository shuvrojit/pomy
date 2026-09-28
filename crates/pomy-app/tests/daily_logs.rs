use pomy::{Command, Engine};
use pomy_core::Stamp;
use std::collections::BTreeMap;

fn now() -> Stamp {
    Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 1_700_000_000_000,
    }
}

#[test]
fn daily_log_text_persists_by_date_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(
            Command::SaveDailyLog {
                date: "2026-09-27".into(),
                edit_id: None,
                markdown: "# Today\n\nKeep **all** formatting.  \n".into(),
            },
            now(),
        )
        .unwrap();

    drop(engine);
    let snapshot = Engine::open(&path).unwrap().snapshot();
    assert_eq!(
        snapshot.state.daily_logs,
        BTreeMap::from([(
            "2026-09-27".into(),
            "# Today\n\nKeep **all** formatting.  \n".into(),
        )])
    );
}

#[test]
fn saving_an_existing_date_updates_only_that_day_and_empty_text_clears_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    for (date, markdown) in [("2026-09-26", "Yesterday"), ("2026-09-27", "Old text")] {
        engine
            .dispatch(
                Command::SaveDailyLog {
                    date: date.into(),
                    edit_id: None,
                    markdown: markdown.into(),
                },
                now(),
            )
            .unwrap();
    }
    engine
        .dispatch(
            Command::SaveDailyLog {
                date: "2026-09-27".into(),
                edit_id: None,
                markdown: "Updated".into(),
            },
            now(),
        )
        .unwrap();
    engine
        .dispatch(
            Command::SaveDailyLog {
                date: "2026-09-27".into(),
                edit_id: None,
                markdown: String::new(),
            },
            now(),
        )
        .unwrap();

    assert_eq!(
        engine.snapshot().state.daily_logs,
        BTreeMap::from([("2026-09-26".into(), "Yesterday".into())])
    );
}

#[test]
fn daily_log_dates_must_be_valid_canonical_calendar_dates_without_mutating_on_error() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    for date in ["0001-01-01", "9999-12-31"] {
        engine
            .dispatch(
                Command::SaveDailyLog {
                    date: date.into(),
                    edit_id: None,
                    markdown: date.into(),
                },
                now(),
            )
            .unwrap();
    }
    let expected = engine.snapshot().state.daily_logs;

    for date in [
        "2026-2-03",
        "2026-02-3",
        "2026-02-29",
        "2025-02-29",
        "0000-12-31",
        "10000-01-01",
        "2026-13-01",
    ] {
        assert!(
            engine
                .dispatch(
                    Command::SaveDailyLog {
                        date: date.into(),
                        edit_id: None,
                        markdown: "must not be saved".into(),
                    },
                    now(),
                )
                .is_err(),
            "accepted {date}"
        );
        assert_eq!(engine.snapshot().state.daily_logs, expected);
        assert!(
            engine
                .dispatch(
                    Command::SaveDailyLog {
                        date: date.into(),
                        edit_id: None,
                        markdown: String::new(),
                    },
                    now(),
                )
                .is_err(),
            "accepted empty text for {date}"
        );
        assert_eq!(engine.snapshot().state.daily_logs, expected);
    }
}

#[test]
fn exported_backup_contains_daily_logs_and_restore_recovers_them() {
    let directory = tempfile::tempdir().unwrap();
    let db = directory.path().join("pomy.db");
    let backup = directory.path().join("backup.json");
    let mut engine = Engine::open(&db).unwrap();
    engine
        .dispatch(
            Command::SaveDailyLog {
                date: "2026-09-27".into(),
                edit_id: None,
                markdown: "A saved note".into(),
            },
            now(),
        )
        .unwrap();
    engine
        .dispatch(Command::ExportBackup(backup.clone()), now())
        .unwrap();
    let contents = std::fs::read_to_string(&backup).unwrap();
    let json: serde_json::Value = serde_json::from_str(&contents).unwrap();
    assert_eq!(json["state"]["daily_logs"]["2026-09-27"], "A saved note");

    engine.dispatch(Command::DeleteAll, now()).unwrap();
    assert!(engine.snapshot().state.daily_logs.is_empty());
    engine
        .dispatch(Command::RestoreBackup(backup), now())
        .unwrap();
    assert_eq!(
        engine
            .snapshot()
            .state
            .daily_logs
            .get("2026-09-27")
            .unwrap(),
        "A saved note"
    );
}

#[test]
fn database_and_backup_payloads_without_daily_logs_load_with_an_empty_collection() {
    let directory = tempfile::tempdir().unwrap();
    let db = directory.path().join("pomy.db");
    drop(Engine::open(&db).unwrap());

    let mut old_state = serde_json::to_value(pomy_core::AppState::default()).unwrap();
    old_state.as_object_mut().unwrap().remove("daily_logs");
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute(
            "UPDATE app_state SET payload = ?1 WHERE id = 1",
            [old_state.to_string()],
        )
        .unwrap();
    let mut engine = Engine::open(&db).unwrap();
    assert!(engine.snapshot().state.daily_logs.is_empty());

    engine
        .dispatch(
            Command::SaveDailyLog {
                date: "2026-09-27".into(),
                edit_id: None,
                markdown: "Current note".into(),
            },
            now(),
        )
        .unwrap();
    let mut legacy_backup: serde_json::Value = serde_json::from_str(
        &pomy_storage::Store::open(&db)
            .unwrap()
            .export_json()
            .unwrap(),
    )
    .unwrap();
    legacy_backup["state"]
        .as_object_mut()
        .unwrap()
        .remove("daily_logs");
    let path = directory.path().join("legacy-backup.json");
    std::fs::write(&path, legacy_backup.to_string()).unwrap();
    engine
        .dispatch(Command::RestoreBackup(path), now())
        .unwrap();
    assert!(engine.snapshot().state.daily_logs.is_empty());
}

#[test]
fn deleting_history_preserves_daily_logs_while_delete_all_clears_them() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(
            Command::SaveDailyLog {
                date: "2026-09-27".into(),
                edit_id: None,
                markdown: "Keep this note".into(),
            },
            now(),
        )
        .unwrap();
    engine.dispatch(Command::Start, now()).unwrap();
    let later = Stamp {
        continuous_ms: None,
        monotonic_ms: 2_000,
        unix_ms: 1_700_000_002_000,
    };
    engine.dispatch(Command::Finish, later).unwrap();

    engine.dispatch(Command::DeleteHistory, later).unwrap();
    assert!(engine.snapshot().history.is_empty());
    assert_eq!(
        engine.snapshot().state.daily_logs["2026-09-27"],
        "Keep this note"
    );
    engine.dispatch(Command::DeleteAll, later).unwrap();
    assert!(engine.snapshot().state.daily_logs.is_empty());
}

#[test]
fn retry_save_keeps_a_daily_log_after_a_storage_failure() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let edit_id = uuid::Uuid::new_v4();
    assert_eq!(engine.snapshot().saved_log_edit, None);
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture
        .execute_batch("CREATE TRIGGER refuse_daily_log BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture daily log failure'); END;")
        .unwrap();
    assert!(
        engine
            .dispatch(
                Command::SaveDailyLog {
                    date: "2026-09-27".into(),
                    edit_id: Some(edit_id),
                    markdown: "Retain through retry".into(),
                },
                now(),
            )
            .is_err()
    );
    assert!(engine.snapshot().error.is_some());
    assert_eq!(engine.snapshot().saved_log_edit, None);

    drop(fixture);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("DROP TRIGGER refuse_daily_log;")
        .unwrap();
    engine.dispatch(Command::RetrySave, now()).unwrap();
    assert_eq!(engine.snapshot().saved_log_edit, Some(edit_id));
    engine
        .dispatch(Command::AddBoard("Unrelated save".into()), now())
        .unwrap();
    assert_eq!(engine.snapshot().saved_log_edit, Some(edit_id));
    drop(engine);
    assert_eq!(
        Engine::open(&path).unwrap().snapshot().state.daily_logs["2026-09-27"],
        "Retain through retry"
    );
}
