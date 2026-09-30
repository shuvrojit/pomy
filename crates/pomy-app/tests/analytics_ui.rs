use chrono::{Local, TimeZone};
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::{AppState, PauseReason, Stamp, Timer, TimerSettings};

#[test]
fn analytics_refreshes_after_manual_time_task_edits_and_history_replacement() {
    use pomy::Command;
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let start = Local::now().date_naive().and_hms_opt(0, 0, 0).unwrap();
    let start = Local
        .from_local_datetime(&start)
        .earliest()
        .unwrap()
        .timestamp_millis();
    let now = stamp(start, 3600);
    engine
        .dispatch(Command::AddBoard("Work".into()), now)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Draft".into(),
            },
            now,
        )
        .unwrap();
    let task = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    let backup = directory.path().join("before.json");
    engine
        .dispatch(Command::ExportBackup(backup.clone()), now)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 1100.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Focus time: 0 s");
    harness
        .state_mut()
        .1
        .dispatch(
            Command::AddManualTime {
                id: uuid::Uuid::new_v4(),
                task_id: task,
                started_at_ms: start,
                duration_minutes: 15,
            },
            now,
        )
        .unwrap();
    harness.run();
    harness.get_by_label("Focus time: 15 min");
    harness.get_by_label("00:00 · 15 min");
    harness
        .state_mut()
        .1
        .dispatch(
            Command::EditTask {
                id: task,
                title: "Review draft".into(),
                description: String::new(),
                estimate: 30,
            },
            now,
        )
        .unwrap();
    harness.run();
    harness.get_by_label("15 min focused · 30 min estimated");
    harness.get_by_label("Month").click();
    harness.run();
    harness.get_by_label("Focus time: 15 min");
    // Restoring a backup must invalidate derived data.
    harness
        .state_mut()
        .1
        .dispatch(Command::RestoreBackup(backup), now)
        .unwrap();
    harness.run();
    harness.get_by_label("Focus time: 0 s");
    harness.get_by_label("No sessions in this view. Try another date range or clear the filters.");
    harness
        .state_mut()
        .1
        .dispatch(
            Command::AddManualTime {
                id: uuid::Uuid::new_v4(),
                task_id: task,
                started_at_ms: start,
                duration_minutes: 5,
            },
            now,
        )
        .unwrap();
    harness.run();
    harness.get_by_label("Focus time: 5 min");
    harness
        .state_mut()
        .1
        .dispatch(Command::DeleteHistory, now)
        .unwrap();
    harness.run();
    harness.get_by_label("Focus time: 0 s");
}

fn stamp(start: i64, seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        unix_ms: start + seconds as i64 * 1_000,
        monotonic_ms: seconds * 1_000,
    }
}

fn advance(timer: &mut Timer, start: i64, from: u64, to: u64) {
    for second in from + 1..=to {
        timer.tick(stamp(start, second));
    }
}

#[test]
fn analytics_details_are_open_without_expanding_any_section() {
    use pomy_core::{Activity, FocusTarget, Mode};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut state = AppState::default();
    let board = state.boards.add_board("Work").unwrap();
    let task = state.boards.add_task(board, "Write the brief").unwrap();
    state
        .boards
        .edit_task(task, "Write the brief", "", 25)
        .unwrap();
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
            title: None,
        },
        stamp(start, 0),
    );
    advance(&mut timer, start, 0, 60);
    timer.finish_early(stamp(start, 60)).unwrap();
    let mut sessions = timer.take_finished();
    timer.set_mode(Mode::ShortBreak).unwrap();
    timer.start(stamp(start, 60)).unwrap();
    advance(&mut timer, start, 60, 120);
    timer.finish_early(stamp(start, 120)).unwrap();
    sessions.extend(timer.take_finished());
    pomy_storage::Store::open(&path)
        .unwrap()
        .commit(&state, &sessions)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 900.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), Engine::open(path).unwrap()),
        );
    harness.get_by_label("History").click();
    harness.run();
    // Scroll to content directly; never click a disclosure arrow to reveal it.
    for label in [
        "09:00 · 1 min",
        "Mon",
        "1 min focused · 25 min estimated",
        "Editor",
    ] {
        harness.get_by_label(label).scroll_to_me();
        harness.run();
        harness.get_by_label(label);
    }
    let break_label = format!(
        "{}  ·  Short break  ·  1 min",
        Local
            .timestamp_millis_opt(start + 60_000)
            .unwrap()
            .format("%a %d %b · %H:%M")
    );
    harness.get_by_label(&break_label).scroll_to_me();
    harness.run();
    harness.get_by_label(&break_label);
}

#[test]
fn empty_analytics_explains_each_section_at_the_minimum_window_size() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (
                UiState::default(),
                Engine::open(directory.path().join("pomy.db")).unwrap(),
            ),
        );
    harness.get_by_label("History").click();
    harness.run();
    for label in [
        "No tasks match this view.",
        "No sessions in this view. Try another date range or clear the filters.",
        "No breaks in this date range.",
    ] {
        assert!(
            harness.query_by_label(label).is_some(),
            "Missing empty state: {label}"
        );
        harness.get_by_label(label).scroll_to_me();
        harness.run();
        harness.get_by_label(label);
    }
}

#[test]
fn analytics_filters_update_the_breakdown_and_application_charts_together() {
    use pomy_core::{Activity, DistractionRule, FocusTarget};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut state = AppState::default();
    let work = state.boards.add_board("Work").unwrap();
    let personal = state.boards.add_board("Personal").unwrap();
    state
        .preferences
        .distraction_rules
        .push(DistractionRule::new(None, "Browser", "").unwrap());
    let start = Local::now().date_naive().and_hms_opt(9, 0, 0).unwrap();
    let start = Local
        .from_local_datetime(&start)
        .earliest()
        .unwrap()
        .timestamp_millis();
    let mut sessions = Vec::new();
    for (board, activities) in [
        (
            work,
            vec![
                (
                    Activity::App {
                        name: "Editor".into(),
                        title: None,
                    },
                    480,
                ),
                (
                    Activity::App {
                        name: "Browser".into(),
                        title: None,
                    },
                    120,
                ),
                (Activity::Idle, 60),
                (Activity::Unknown("Tracking unavailable".into()), 60),
            ],
        ),
        (
            personal,
            vec![(
                Activity::App {
                    name: "Editor".into(),
                    title: None,
                },
                180,
            )],
        ),
    ] {
        let mut timer = Timer::new(TimerSettings::default());
        timer.select_target(
            Some(FocusTarget {
                board_id: board,
                task_id: None,
            }),
            stamp(start, 0),
        );
        timer.start(stamp(start, 0)).unwrap();
        let mut elapsed = 0;
        for (activity, seconds) in activities {
            timer.observe(activity, stamp(start, elapsed));
            advance(&mut timer, start, elapsed, elapsed + seconds);
            elapsed += seconds;
        }
        timer.finish_early(stamp(start, elapsed)).unwrap();
        sessions.extend(timer.take_finished());
    }
    pomy_storage::Store::open(&path)
        .unwrap()
        .commit(&state, &sessions)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 1100.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), Engine::open(path).unwrap()),
        );
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Focus time: 15 min");
    assert!(
        harness.query_by_label("Activity breakdown").is_some(),
        "Analytics needs a breakdown that includes unknown and idle time"
    );
    harness.get_by_label("Non-distracting · 11 min");
    harness.get_by_label("Distracting · 2 min");
    harness.get_by_label("Idle · 1 min");
    harness.get_by_label("Unknown · 1 min");
    harness.get_by_label("Board filter").click();
    harness.run();
    harness.get_by_label("Work").click();
    harness.run();
    harness.get_by_label("Focus time: 12 min");
    harness.get_by_label("Non-distracting · 8 min");
    // Selecting an application directly from its bar filters the whole dashboard.
    harness
        .get_by_label("Filter by application: Browser · 2 min")
        .click();
    harness.run();
    harness.get_by_label("Focus time: 2 min");
    harness.get_by_label("Focus ratio: 0%");
    harness.get_by_label("Coverage: 100%");
    harness.get_by_label("Unknown · 0 s");
    harness.get_by_label("09:00 · 2 min");
    harness.get_by_label("Clear filters").click();
    harness.run();
    harness.get_by_label("Focus time: 15 min");
    harness.get_by_label("Non-distracting · 11 min");
}

#[test]
fn focus_chart_splits_midnight_and_excludes_a_pause() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let midnight = Local::now().date_naive().and_hms_opt(0, 0, 0).unwrap();
    let start = Local
        .from_local_datetime(&midnight)
        .earliest()
        .unwrap()
        .timestamp_millis()
        - 10 * 60_000;
    let mut timer = Timer::new(TimerSettings::default());
    timer.start(stamp(start, 0)).unwrap();
    advance(&mut timer, start, 0, 300);
    timer.pause(stamp(start, 300), PauseReason::Manual);
    timer.resume(stamp(start, 900)).unwrap();
    advance(&mut timer, start, 900, 1_200);
    timer.finish_early(stamp(start, 1_200)).unwrap();
    pomy_storage::Store::open(&path)
        .unwrap()
        .commit(&AppState::default(), &timer.take_finished())
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 900.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), Engine::open(path).unwrap()),
        );
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Focus time: 5 min");
    assert!(
        harness.query_by_label("Focus over time").is_some(),
        "History needs an hourly focus chart"
    );
    harness.get_by_label("00:00 · 5 min");
    harness.get_by_label("Previous").click();
    harness.run();
    harness.get_by_label("Focus time: 5 min");
    harness.get_by_label("23:00 · 5 min");
}

#[test]
fn month_view_labels_its_range_and_filters_daily_bars_by_task() {
    use chrono::Datelike;
    use pomy_core::FocusTarget;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut state = AppState::default();
    let board = state.boards.add_board("Launch").unwrap();
    let write = state.boards.add_task(board, "Write the brief").unwrap();
    let review = state.boards.add_task(board, "Review the brief").unwrap();
    let first = Local::now().date_naive().with_day(1).unwrap();
    let mut sessions = Vec::new();
    for (day, task, minutes) in [(first, write, 8), (first.succ_opt().unwrap(), review, 12)] {
        let start = Local
            .from_local_datetime(&day.and_hms_opt(9, 0, 0).unwrap())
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
        advance(&mut timer, start, 0, minutes * 60);
        timer.finish_early(stamp(start, minutes * 60)).unwrap();
        sessions.extend(timer.take_finished());
    }
    pomy_storage::Store::open(&path)
        .unwrap()
        .commit(&state, &sessions)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 1000.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), Engine::open(path).unwrap()),
        );
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Month").click();
    harness.run();
    assert!(
        harness
            .query_all_by_label(&first.format("%B %Y").to_string())
            .next()
            .is_some(),
        "Month analytics must label the whole selected month"
    );
    harness.get_by_label("Focus time: 20 min");
    harness.get_by_label("Sessions: 2");
    harness.get_by_label(&format!("{} · 8 min", first.format("%a %d %b")));
    harness.get_by_label(&format!(
        "{} · 12 min",
        first.succ_opt().unwrap().format("%a %d %b")
    ));
    harness.get_by_label("Task filter").click();
    harness.run();
    harness
        .get_by_role_and_label(eframe::egui::accesskit::Role::Button, "Write the brief")
        .click();
    harness.run();
    harness.get_by_label("Focus time: 8 min");
    harness.get_by_label("Sessions: 1");
    harness.get_by_label(&format!(
        "{} · 0 s",
        first.succ_opt().unwrap().format("%a %d %b")
    ));
    harness.get_by_label("Previous").click();
    harness.run();
    harness.get_by_label("Focus time: 0 s");
    harness.get_by_label("No focus recorded for this range or these filters.");
}
