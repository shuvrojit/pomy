use chrono::{Local, TimeZone};
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::{Activity, AppState, FocusTarget, Session, Stamp, Theme, Timer, TimerSettings};

fn stamp(start: i64, seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        unix_ms: start + seconds as i64 * 1_000,
        monotonic_ms: seconds * 1_000,
    }
}

fn fixture() -> (AppState, Session) {
    let mut state = AppState::default();
    state.preferences.theme = Theme::Dark;
    let board = state.boards.add_board("Work").unwrap();
    let task = state.boards.add_task(board, "Write the brief").unwrap();
    let start = Local::now().date_naive().and_hms_opt(9, 0, 0).unwrap();
    let start = Local
        .from_local_datetime(&start)
        .earliest()
        .unwrap()
        .timestamp_millis();
    let mut timer = Timer::new(TimerSettings::default());
    timer.select_target(
        Some(FocusTarget {
            board_id: board,
            task_id: Some(task),
        }),
        stamp(start, 0),
    );
    timer.start(stamp(start, 0)).unwrap();
    timer.observe(
        Activity::App {
            name: "Editor".into(),
            title: Some("Project brief".into()),
        },
        stamp(start, 0),
    );
    for second in 1..=65 {
        timer.tick(stamp(start, second));
    }
    timer.observe(Activity::Idle, stamp(start, 65));
    for second in 66..=75 {
        timer.tick(stamp(start, second));
    }
    timer.select_target(None, stamp(start, 75));
    timer.observe(
        Activity::App {
            name: "Browser".into(),
            title: Some("Research notes".into()),
        },
        stamp(start, 75),
    );
    for second in 76..=90 {
        timer.tick(stamp(start, second));
    }
    timer.finish_early(stamp(start, 90)).unwrap();
    let mut session = timer.take_finished().remove(0);
    // Older captures can contain consecutive records for the same app and title.
    // Keep them durable as separate records; only their presentation is grouped.
    let mut continuation = session.activities[0].clone();
    session.activities[0].duration_ms = 25_000;
    continuation.started_at_ms += 25_000;
    continuation.offset_ms += 25_000;
    continuation.duration_ms = 40_000;
    session.activities.insert(1, continuation);
    (state, session)
}

fn timeline(
    path: &std::path::Path,
    state: AppState,
    session: Session,
) -> Harness<'static, (UiState, Engine)> {
    pomy_storage::Store::open(path)
        .unwrap()
        .commit(&state, &[session])
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), Engine::open(path).unwrap()),
        );
    harness.get_by_label("History").click();
    harness.run();
    harness
}

#[test]
fn consecutive_matching_records_form_readable_blocks_without_changing_history() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let (state, session) = fixture();
    let original = serde_json::to_value(&session).unwrap();
    let mut harness = timeline(&path, state, session);
    harness
        .get_by_label("3 activity blocks · 4 records")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("1 min 5 s");
    harness.get_by_label("Project brief");
    harness.get_by_label("Research notes");
    harness.get_by_label("Show individual records");
    assert_eq!(
        serde_json::to_value(&harness.state().1.snapshot().history[0]).unwrap(),
        original
    );
    assert_eq!(
        serde_json::to_value(&Engine::open(path).unwrap().snapshot().history[0]).unwrap(),
        original
    );
}

#[test]
fn individual_records_can_be_revealed_and_hidden_without_collapsing_the_session() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = fixture();
    let mut harness = timeline(&directory.path().join("pomy.db"), state, session);
    let record = "09:00:00–09:00:25 · 25 s";
    assert!(harness.query_by_label(record).is_none());
    harness
        .get_by_label("Show individual records")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Show individual records").click();
    harness.run();
    harness.get_by_label(record);
    harness.get_by_label("09:00:25–09:01:05 · 40 s");
    harness.get_by_label("Research notes");
    harness.get_by_label("Show individual records").click();
    harness.run();
    assert!(harness.query_by_label(record).is_none());
    harness.get_by_label("1 min 5 s");
}

#[test]
fn long_titles_leave_time_and_duration_readable_at_the_minimum_window_size() {
    for theme in [Theme::Dark, Theme::Light] {
        let directory = tempfile::tempdir().unwrap();
        let (mut state, mut session) = fixture();
        state.preferences.theme = theme;
        let title =
            "Research — accessibility, keyboard controls, and a long document title / ".repeat(8);
        for interval in session.activities.iter_mut().take(2) {
            interval.activity = Activity::App {
                name: "Editor".into(),
                title: Some(title.clone()),
            };
        }
        let mut harness = timeline(&directory.path().join("pomy.db"), state, session);
        harness.get_by_label("1 min 5 s").scroll_to_me();
        harness.run();
        for label in ["1 min 5 s", "09:00:00–09:01:05", &title] {
            let rect = harness.get_by_label(label).rect();
            assert!(
                rect.min.x >= 0.0 && rect.max.x <= 760.0,
                "{label} extends past the window: {rect:?}"
            );
        }
        let title_rect = harness.get_by_label(&title).rect();
        assert!(
            title_rect.height() <= 40.0,
            "Long window titles should use at most two lines, with the full title on hover: {title_rect:?}"
        );
        harness
            .get_by_label("Show individual records")
            .scroll_to_me();
        harness.run();
        let toggle = harness.get_by_label("Show individual records").rect();
        assert!(toggle.min.y >= 0.0 && toggle.max.y <= 560.0);
    }
}

#[test]
fn pauses_and_task_switches_keep_matching_applications_in_separate_blocks() {
    let directory = tempfile::tempdir().unwrap();
    let (mut state, original) = fixture();
    let target = original.activities[0].target.clone().unwrap();
    let next_task = state
        .boards
        .add_task(target.board_id, "Review the brief")
        .unwrap();
    let start = original.started_at_ms;
    let editor = Activity::App {
        name: "Editor".into(),
        title: Some("Project brief".into()),
    };
    let mut timer = Timer::new(TimerSettings::default());
    timer.select_target(Some(target.clone()), stamp(start, 0));
    timer.start(stamp(start, 0)).unwrap();
    timer.observe(editor.clone(), stamp(start, 0));
    for second in 1..=60 {
        timer.tick(stamp(start, second));
    }
    timer.pause(stamp(start, 60), pomy_core::PauseReason::Manual);
    timer.resume(stamp(start, 120)).unwrap();
    timer.observe(editor, stamp(start, 120));
    for second in 121..=145 {
        timer.tick(stamp(start, second));
    }
    timer.select_target(
        Some(FocusTarget {
            board_id: target.board_id,
            task_id: Some(next_task),
        }),
        stamp(start, 145),
    );
    for second in 146..=160 {
        timer.tick(stamp(start, second));
    }
    timer.finish_early(stamp(start, 160)).unwrap();
    let session = timer.take_finished().remove(0);
    let mut harness = timeline(&directory.path().join("pomy.db"), state, session);
    harness
        .get_by_label("3 activity blocks · 3 records")
        .scroll_to_me();
    harness.run();
    for label in [
        "09:00:00–09:01:00",
        "09:02:00–09:02:25",
        "09:02:25–09:02:40",
    ] {
        harness.get_by_label(label);
    }
    assert_eq!(harness.state().1.snapshot().history[0].duration_ms, 100_000);
    assert_eq!(
        harness.state().1.snapshot().history[0].time_for_task(next_task),
        15_000
    );
    // Filtering also retains the pause gap and must not bridge omitted task time.
    harness.get_by_label("Task filter").scroll_to_me();
    harness.run();
    harness.get_by_label("Task filter").click();
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Write the brief")
        .click();
    harness.run();
    harness.get_by_label("2 activity blocks · 2 records");
    harness.get_by_label("09:00:00–09:01:00");
    harness.get_by_label("09:02:00–09:02:25");
    assert!(harness.query_by_label("09:02:25–09:02:40").is_none());
}

#[test]
fn sessions_without_activity_still_explain_their_task_context() {
    let directory = tempfile::tempdir().unwrap();
    let (state, mut session) = fixture();
    session.activities.clear();
    let mut harness = timeline(&directory.path().join("pomy.db"), state, session);
    let empty = "No application activity was recorded for this session.";
    harness.get_by_label(empty).scroll_to_me();
    harness.run();
    harness.get_by_label("Write the brief · Unassigned");
    assert!(harness.query_by_label("Show individual records").is_none());
    assert_eq!(harness.state().1.snapshot().history[0].duration_ms, 90_000);
}
