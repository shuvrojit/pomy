use pomy_core::{Activity, AppState, UsageInterval};
use uuid::Uuid;

fn interval(id: Uuid, start: i64, duration: u64) -> UsageInterval {
    UsageInterval {
        id,
        activity: Activity::App {
            name: "Editor".into(),
            title: None,
        },
        target: None,
        started_at_ms: start,
        duration_ms: duration,
    }
}

#[test]
fn usage_query_clips_time_and_filters_application_and_task() {
    let mut state = AppState::default();
    let board = state.boards.add_board("Work").unwrap();
    let task = state.boards.add_task(board, "Ship").unwrap();
    let id = Uuid::new_v4();
    let mut tracked = interval(id, 10, 20);
    tracked.target = Some(pomy_core::FocusTarget {
        board_id: board,
        task_id: Some(task),
    });
    let selection = pomy_core::HistoryQuery {
        start_ms: 15,
        end_ms: 25,
        board_id: Some(board),
        task_id: Some(task),
        app: Some("Editor".into()),
    };
    let mut expected = interval(id, 15, 10);
    expected.target = Some(pomy_core::FocusTarget {
        board_id: board,
        task_id: Some(task),
    });
    assert_eq!(selection.select_usage(&[tracked]), vec![expected]);
}
