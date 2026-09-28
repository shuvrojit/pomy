use pomy_core::{AppState, Stamp};
use pomy_storage::Store;

#[test]
fn committed_boards_and_session_completion_survive_reopening_without_duplicates() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut state = AppState::default();
    state.boards.add_board("Ship Pomy").unwrap();
    state
        .timer
        .start(Stamp {
            continuous_ms: None,
            monotonic_ms: 0,
            unix_ms: 100_000,
        })
        .unwrap();
    state
        .timer
        .finish_early(Stamp {
            continuous_ms: None,
            monotonic_ms: 2_000,
            unix_ms: 102_000,
        })
        .unwrap();
    let finished = state.timer.take_finished();
    {
        let mut store = Store::open(&path).unwrap();
        store.commit(&state, &finished).unwrap();
        store.commit(&state, &finished).unwrap();
    }
    let store = Store::open(&path).unwrap();
    assert_eq!(store.load().unwrap().boards.boards[0].name, "Ship Pomy");
    let history = store.sessions().unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].duration_ms, 2_000);
}

#[test]
fn backup_restore_preserves_settings_and_rejects_bad_input_without_changing_data() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("pomy.db")).unwrap();
    let mut state = AppState::default();
    state.boards.add_board("Original").unwrap();
    state.preferences.capture_activity = true;
    store.commit(&state, &[]).unwrap();
    let backup = store.export_json().unwrap();
    state.boards.add_board("Later").unwrap();
    store.commit(&state, &[]).unwrap();
    let result = store.restore_json(&backup).unwrap();
    assert!(result.previous_backup.exists());
    assert_eq!(store.load().unwrap().boards.boards.len(), 1);
    assert!(store.load().unwrap().preferences.capture_activity);
    assert!(store.restore_json("not json").is_err());
    let mut bad: serde_json::Value = serde_json::from_str(&backup).unwrap();
    bad["state"]["boards"]["boards"][0]["columns"] = serde_json::json!([]);
    assert!(store.restore_json(&bad.to_string()).is_err());
    assert_eq!(store.load().unwrap().boards.boards[0].name, "Original");
    state
        .timer
        .start(Stamp {
            continuous_ms: None,
            monotonic_ms: 0,
            unix_ms: 0,
        })
        .unwrap();
    store.commit(&state, &[]).unwrap();
    assert!(store.restore_json(&backup).is_err());
}

#[test]
fn deleting_history_preserves_boards_and_deleting_all_data_resets_preferences() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut store = Store::open(&path).unwrap();
    let mut state = AppState::default();
    state.boards.add_board("Keep this").unwrap();
    state.preferences.capture_activity = true;
    state
        .timer
        .start(Stamp {
            continuous_ms: None,
            monotonic_ms: 0,
            unix_ms: 0,
        })
        .unwrap();
    store.commit(&state, &[]).unwrap();
    assert!(store.delete_history().is_err());
    state
        .timer
        .finish_early(Stamp {
            continuous_ms: None,
            monotonic_ms: 1_000,
            unix_ms: 1_000,
        })
        .unwrap();
    let finished = state.timer.take_finished();
    store.commit(&state, &finished).unwrap();
    store.delete_history().unwrap();
    assert!(store.sessions().unwrap().is_empty());
    assert_eq!(store.load().unwrap().boards.boards[0].name, "Keep this");
    store.delete_all().unwrap();
    drop(store);
    let store = Store::open(path).unwrap();
    assert!(store.load().unwrap().boards.boards.is_empty());
    assert!(!store.load().unwrap().preferences.capture_activity);
}

#[test]
fn malformed_timer_checkpoints_are_rejected_before_a_restore_changes_data() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("pomy.db")).unwrap();
    let mut state = AppState::default();
    state.boards.add_board("Original").unwrap();
    store.commit(&state, &[]).unwrap();
    let backup: serde_json::Value = serde_json::from_str(&store.export_json().unwrap()).unwrap();
    let mut broken = backup.clone();
    broken["state"]["timer"]["phase"] = serde_json::json!("Running");
    assert!(store.restore_json(&broken.to_string()).is_err());
    assert_eq!(store.load().unwrap().boards.boards[0].name, "Original");
    let mut overflow = backup;
    overflow["state"]["timer"]["remaining_ms"] = serde_json::json!(u64::MAX);
    assert!(store.restore_json(&overflow.to_string()).is_err());
}

#[test]
fn restore_rejects_overflowing_intervals_and_hidden_pending_sessions() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("pomy.db")).unwrap();
    let mut state = AppState::default();
    state.boards.add_board("Keep me").unwrap();
    state
        .timer
        .start(Stamp {
            continuous_ms: None,
            monotonic_ms: 0,
            unix_ms: 0,
        })
        .unwrap();
    state
        .timer
        .finish_early(Stamp {
            continuous_ms: None,
            monotonic_ms: 1_000,
            unix_ms: 1_000,
        })
        .unwrap();
    let finished = state.timer.take_finished();
    store.commit(&state, &finished).unwrap();
    let backup: serde_json::Value = serde_json::from_str(&store.export_json().unwrap()).unwrap();
    let mut bad = backup.clone();
    bad["sessions"][0]["allocations"][0]["started_at_ms"] = serde_json::json!(i64::MAX);
    assert!(
        store.restore_json(&bad.to_string()).is_err(),
        "invalid wall-time interval accepted"
    );
    let mut bad = backup.clone();
    bad["state"]["timer"]["finished"] = backup["sessions"].clone();
    assert!(
        store.restore_json(&bad.to_string()).is_err(),
        "hidden pending history accepted"
    );
    assert_eq!(store.load().unwrap().boards.boards[0].name, "Keep me");
    assert_eq!(store.sessions().unwrap().len(), 1);
}
