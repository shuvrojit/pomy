use pomy_core::{Activity, AppState, UsageInterval};
use pomy_storage::Store;
use uuid::Uuid;

#[test]
fn usage_history_is_upserted_and_returned_in_start_order() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("pomy.db")).unwrap();
    let state = AppState::default();
    let later = UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::App {
            name: "Editor".into(),
            title: None,
        },
        target: None,
        started_at_ms: 20,
        duration_ms: 5,
    };
    let earlier = UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::Idle,
        target: None,
        started_at_ms: 10,
        duration_ms: 5,
    };

    store
        .commit_with_usage(&state, &[], &[later.clone(), earlier.clone()])
        .unwrap();
    store
        .commit_with_usage(&state, &[], std::slice::from_ref(&later))
        .unwrap();

    assert_eq!(store.usage().unwrap(), vec![earlier, later]);
}

#[test]
fn invalid_usage_does_not_commit_state_or_sessions() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("pomy.db")).unwrap();
    let mut state = AppState::default();
    state.boards.add_board("Must roll back").unwrap();
    let invalid = UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::Idle,
        target: None,
        started_at_ms: 0,
        duration_ms: 0,
    };

    assert!(store.commit_with_usage(&state, &[], &[invalid]).is_err());
    assert!(store.load().unwrap().boards.boards.is_empty());
    assert!(store.usage().unwrap().is_empty());
}

#[test]
fn storage_failure_during_usage_upsert_rolls_back_state_and_usage() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    Store::open(&path).unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.execute_batch("CREATE TRIGGER reject_usage BEFORE INSERT ON app_usage BEGIN SELECT RAISE(ABORT, 'test failure'); END;").unwrap();
    drop(connection);

    let mut store = Store::open(&path).unwrap();
    let mut state = AppState::default();
    state.boards.add_board("Atomic").unwrap();
    let item = UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::Idle,
        target: None,
        started_at_ms: 0,
        duration_ms: 1,
    };
    assert!(store.commit_with_usage(&state, &[], &[item]).is_err());
    assert!(store.load().unwrap().boards.boards.is_empty());
    assert!(store.usage().unwrap().is_empty());
}

#[test]
fn backup_restore_legacy_backup_and_history_deletion_cover_usage() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("pomy.db")).unwrap();
    let state = AppState::default();
    let item = UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::Idle,
        target: None,
        started_at_ms: 0,
        duration_ms: 1,
    };
    store
        .commit_with_usage(&state, &[], std::slice::from_ref(&item))
        .unwrap();
    let backup = store.export_json().unwrap();
    store.delete_history().unwrap();
    assert!(store.usage().unwrap().is_empty());
    let previous = store.restore_json(&backup).unwrap().previous_backup;
    assert!(previous.exists());
    assert_eq!(store.usage().unwrap(), vec![item]);

    let mut legacy: serde_json::Value = serde_json::from_str(&backup).unwrap();
    legacy["version"] = serde_json::json!(1);
    legacy.as_object_mut().unwrap().remove("usage");
    store.restore_json(&legacy.to_string()).unwrap();
    assert!(store.usage().unwrap().is_empty());
    store
        .commit_with_usage(
            &state,
            &[],
            &[UsageInterval {
                id: Uuid::new_v4(),
                activity: Activity::Idle,
                target: None,
                started_at_ms: 5,
                duration_ms: 1,
            }],
        )
        .unwrap();
    store.delete_all().unwrap();
    assert!(store.usage().unwrap().is_empty());
}

#[test]
fn backup_restore_preserves_original_target_after_task_moves_to_another_board() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("pomy.db")).unwrap();
    let mut state = AppState::default();
    let old_board = state.boards.add_board("Original board").unwrap();
    let new_board = state.boards.add_board("New board").unwrap();
    let task = state.boards.add_task(old_board, "Moved task").unwrap();
    let historical = UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::App {
            name: "Editor".into(),
            title: None,
        },
        target: Some(pomy_core::FocusTarget {
            board_id: old_board,
            task_id: Some(task),
        }),
        started_at_ms: 100,
        duration_ms: 5,
    };
    store
        .commit_with_usage(&state, &[], std::slice::from_ref(&historical))
        .unwrap();

    let destination = state
        .boards
        .role_column(new_board, pomy_core::ColumnRole::Todo)
        .unwrap();
    state
        .boards
        .move_task(task, destination, usize::MAX)
        .unwrap();
    store.commit(&state, &[]).unwrap();

    let backup = store.export_json().unwrap();
    store.restore_json(&backup).unwrap();
    assert_eq!(store.usage().unwrap(), vec![historical]);
    assert_eq!(
        store.load().unwrap().boards.task(task).unwrap().board_id,
        new_board
    );
}

#[test]
fn version_one_database_migrates_without_losing_state_or_sessions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("legacy.db");
    {
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection.execute_batch("CREATE TABLE app_state (id INTEGER PRIMARY KEY CHECK(id=1), payload TEXT NOT NULL); CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at_ms INTEGER NOT NULL, mode TEXT NOT NULL, payload TEXT NOT NULL); CREATE INDEX sessions_started ON sessions(started_at_ms DESC); PRAGMA user_version=1;").unwrap();
        let mut state = AppState::default();
        state.boards.add_board("Legacy").unwrap();
        state
            .timer
            .start(pomy_core::Stamp {
                continuous_ms: None,
                monotonic_ms: 0,
                unix_ms: 100_000,
            })
            .unwrap();
        state
            .timer
            .finish_early(pomy_core::Stamp {
                continuous_ms: None,
                monotonic_ms: 2_000,
                unix_ms: 102_000,
            })
            .unwrap();
        let session = state.timer.take_finished().remove(0);
        connection
            .execute(
                "INSERT INTO app_state VALUES (1, ?1)",
                [serde_json::to_string(&state).unwrap()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO sessions VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![
                    session.id.to_string(),
                    session.started_at_ms,
                    format!("{:?}", session.mode),
                    serde_json::to_string(&session).unwrap()
                ],
            )
            .unwrap();
    }
    let store = Store::open(&path).unwrap();
    assert_eq!(store.load().unwrap().boards.boards[0].name, "Legacy");
    let sessions = store.sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].duration_ms, 2_000);
    assert!(store.usage().unwrap().is_empty());
}

#[test]
fn malformed_usage_backups_are_rejected_without_replacing_existing_data() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut store = Store::open(&path).unwrap();
    let mut state = AppState::default();
    state.boards.add_board("Keep existing data").unwrap();
    let existing = UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::App {
            name: "Existing app".into(),
            title: None,
        },
        target: None,
        started_at_ms: 10,
        duration_ms: 5,
    };
    store
        .commit_with_usage(&state, &[], std::slice::from_ref(&existing))
        .unwrap();

    let valid_source: serde_json::Value =
        serde_json::from_str(&store.export_json().unwrap()).unwrap();
    let mut duplicate = valid_source.clone();
    duplicate["usage"]
        .as_array_mut()
        .unwrap()
        .push(valid_source["usage"][0].clone());
    let mut invalid_time = valid_source.clone();
    invalid_time["usage"][0]["started_at_ms"] = serde_json::json!(i64::MAX);
    let mut invalid_target = valid_source;
    invalid_target["usage"][0]["target"] = serde_json::json!({
        "board_id": Uuid::new_v4(),
        "task_id": null
    });

    for backup in [duplicate, invalid_time, invalid_target] {
        assert!(store.restore_json(&backup.to_string()).is_err());
        assert_eq!(store.usage().unwrap(), vec![existing.clone()]);
        assert_eq!(
            store.load().unwrap().boards.boards[0].name,
            "Keep existing data"
        );
        assert_eq!(
            std::fs::read_dir(&directory)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry
                    .file_name()
                    .to_string_lossy()
                    .contains("before-restore"))
                .count(),
            0,
            "Invalid backup must be rejected before creating a pre-restore backup"
        );
    }
}

#[test]
fn interrupted_initial_migration_can_be_reopened_without_losing_state() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("partial.db");
    let mut legacy_state = AppState::default();
    legacy_state
        .boards
        .add_board("Retained after recovery")
        .unwrap();
    {
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection.execute_batch("CREATE TABLE app_state (id INTEGER PRIMARY KEY CHECK(id = 1), payload TEXT NOT NULL); CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at_ms INTEGER NOT NULL, mode TEXT NOT NULL, payload TEXT NOT NULL); CREATE INDEX sessions_started ON sessions(started_at_ms DESC);").unwrap();
        connection
            .execute(
                "INSERT INTO app_state VALUES (1, ?1)",
                [serde_json::to_string(&legacy_state).unwrap()],
            )
            .unwrap();
    }

    let store = Store::open(&path).unwrap();
    assert_eq!(
        store.load().unwrap().boards.boards[0].name,
        "Retained after recovery"
    );
    assert!(store.usage().unwrap().is_empty());
}
