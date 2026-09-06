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
            monotonic_ms: 0,
            unix_ms: 100_000,
        })
        .unwrap();
    state
        .timer
        .finish_early(Stamp {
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
            monotonic_ms: 0,
            unix_ms: 0,
        })
        .unwrap();
    store.commit(&state, &[]).unwrap();
    assert!(store.restore_json(&backup).is_err());
}
