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
