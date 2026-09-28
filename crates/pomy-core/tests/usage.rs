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

#[test]
fn activity_filters_combine_labels_search_assignment_and_time() {
    use pomy_core::{ActivityLabelFilter, ApplicationLabels, UsageAssignment, UsageQuery};
    let mut state = AppState::default();
    let board = state.boards.add_board("Work").unwrap();
    let task = state.boards.add_task(board, "Ship").unwrap();
    state.application_labels.insert(
        "Editor".into(),
        ApplicationLabels::new("Work", vec!["Rust".into()]).unwrap(),
    );
    let mut tracked = interval(Uuid::new_v4(), 10, 20);
    tracked.activity = Activity::App {
        name: "Editor".into(),
        title: Some("Release notes".into()),
    };
    tracked.target = Some(pomy_core::FocusTarget {
        board_id: board,
        task_id: Some(task),
    });
    let unassigned = interval(Uuid::new_v4(), 10, 20);
    let mut browser = unassigned.clone();
    browser.id = Uuid::new_v4();
    browser.activity = Activity::App {
        name: "Browser".into(),
        title: Some("Release notes".into()),
    };
    let mut idle = interval(Uuid::new_v4(), 10, 20);
    idle.activity = Activity::Idle;
    let rows = vec![tracked.clone(), unassigned.clone(), browser.clone(), idle];
    let mut query = UsageQuery {
        history: pomy_core::HistoryQuery {
            start_ms: 15,
            end_ms: 25,
            ..Default::default()
        },
        search: " RELEASE ".into(),
        class: ActivityLabelFilter::Named("work".into()),
        tag: ActivityLabelFilter::Named("RUST".into()),
        assignment: UsageAssignment::Assigned,
    };
    let mut expected = tracked;
    expected.started_at_ms = 15;
    expected.duration_ms = 10;
    assert_eq!(
        query.select(&rows, &state.application_labels),
        vec![expected]
    );
    query.search = "EDITOR".into();
    query.assignment = UsageAssignment::Unassigned;
    let mut expected = unassigned;
    expected.started_at_ms = 15;
    expected.duration_ms = 10;
    assert_eq!(
        query.select(&rows, &state.application_labels),
        vec![expected]
    );
    query.search.clear();
    query.class = ActivityLabelFilter::Unlabelled;
    query.tag = ActivityLabelFilter::Unlabelled;
    let mut expected = browser;
    expected.started_at_ms = 15;
    expected.duration_ms = 10;
    assert_eq!(
        query.select(&rows, &state.application_labels),
        vec![expected]
    );
    assert_eq!(
        UsageQuery::default()
            .select(&rows, &state.application_labels)
            .len(),
        3
    );
    assert_eq!(rows[0].duration_ms, 20);
}
