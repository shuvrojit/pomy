use chrono::{Local, TimeZone};
use eframe::egui;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use pomy::{Engine, UiState};
use pomy_core::{Activity, AppState, ApplicationLabels, FocusTarget, Stamp, UsageInterval};
use pomy_storage::Store;
use uuid::Uuid;

fn activity(path: &std::path::Path) -> Harness<'static, (UiState, Engine)> {
    let mut state = AppState::default();
    let board = state.boards.add_board("Project").unwrap();
    let task = state.boards.add_task(board, "Write plan").unwrap();
    state.application_labels.insert(
        "Editor".into(),
        ApplicationLabels::new("Work", vec!["Rust".into()]).unwrap(),
    );
    let date = Local::now().date_naive().pred_opt().unwrap();
    let start = Local
        .from_local_datetime(&date.and_hms_opt(12, 0, 0).unwrap())
        .earliest()
        .unwrap()
        .timestamp_millis();
    let usage = [
        (
            "Editor",
            "Release plan",
            Some(FocusTarget {
                board_id: board,
                task_id: Some(task),
            }),
            2,
        ),
        ("Browser", "Reference", None, 3),
        ("Editor", "Scratch", None, 1),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, title, target, minutes))| UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::App {
            name: name.into(),
            title: Some(title.into()),
        },
        target,
        started_at_ms: start + index as i64 * 600_000,
        duration_ms: minutes * 60_000,
    })
    .collect::<Vec<_>>();
    Store::open(path)
        .unwrap()
        .commit_with_usage(&state, &[], &usage)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    let _ = state.1.dispatch(
                        command,
                        Stamp {
                            continuous_ms: None,
                            monotonic_ms: 0,
                            unix_ms: 0,
                        },
                    );
                }
            },
            (UiState::default(), Engine::open(path).unwrap()),
        );
    click(&mut harness, "Activity");
    click(&mut harness, "Previous");
    harness
}

fn click(harness: &mut Harness<'_, (UiState, Engine)>, name: &str) {
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, name)
        .scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, name)
        .click();
    harness.run();
}

fn filter(harness: &mut Harness<'_, (UiState, Engine)>, name: &str, choice: &str) {
    harness.get_by_label(name).scroll_to_me();
    harness.run();
    harness.get_by_label(name).click();
    harness.run();
    click(harness, choice);
}

#[test]
fn combined_activity_filters_and_clear_keep_the_selected_day() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = activity(&directory.path().join("pomy.db"));
    filter(&mut harness, "Class filter", "Work");
    filter(&mut harness, "Tag filter", "Rust");
    filter(&mut harness, "Assignment filter", "Assigned");
    harness.get_by_label("Search activity").focus();
    harness.run();
    harness.event(egui::Event::Text("PLAN".into()));
    harness.run();
    harness.get_by_label("Application usage").scroll_to_me();
    harness.run();
    harness.get_by_label("Recorded application usage: 2 min");
    harness.get_by_label("Attached to tasks: 2 min");
    click(&mut harness, "Clear filters");
    assert_eq!(
        harness.get_by_label("Search activity").value().as_deref(),
        Some("")
    );
    let date = Local::now()
        .date_naive()
        .pred_opt()
        .unwrap()
        .format("%A, %d %B %Y")
        .to_string();
    harness.get_by_label(&date);
    harness.get_by_label("Application usage").scroll_to_me();
    harness.run();
    harness.get_by_label("Recorded application usage: 6 min");
    harness.get_by_label("Attached to tasks: 2 min");
    harness.get_by_label("Unassigned: 4 min");
}

#[test]
fn failed_label_save_keeps_the_draft_and_retries_from_the_editor() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = activity(&path);
    click(&mut harness, "Classify Browser");
    harness.get_by_label("Class").focus();
    harness.run();
    harness.event(egui::Event::Text("Study".into()));
    harness.run();
    harness.get_by_label("Tags").focus();
    harness.run();
    harness.event(egui::Event::Text("reading, reading".into()));
    harness.run();
    let fault = rusqlite::Connection::open(&path).unwrap();
    fault.execute_batch("CREATE TRIGGER refuse_labels BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture storage failure'); END;").unwrap();
    click(&mut harness, "Save labels");
    assert!(harness.state().1.snapshot().error.is_some());
    harness.get_by_label("Changes not saved");
    assert_eq!(
        harness.get_by_label("Class").value().as_deref(),
        Some("Study")
    );
    assert!(harness.get_by_label("Class").accesskit_node().is_disabled());
    let retry = harness.get_by_label("Retry save").rect();
    assert!(
        retry.min.y >= 0.0 && retry.max.y <= 560.0 && retry.max.x <= 760.0,
        "Retry must fit the small window: {retry:?}"
    );
    assert!(
        !Store::open(&path)
            .unwrap()
            .load()
            .unwrap()
            .application_labels
            .contains_key("Browser")
    );
    fault.execute_batch("DROP TRIGGER refuse_labels").unwrap();
    click(&mut harness, "Retry save");
    assert!(harness.state().1.snapshot().error.is_none());
    assert!(harness.query_by_label("Save labels").is_none());
    let saved = Store::open(&path).unwrap().load().unwrap();
    assert_eq!(
        saved.application_labels["Browser"].class.as_deref(),
        Some("Study")
    );
    assert_eq!(saved.application_labels["Browser"].tags, ["reading"]);
}

#[test]
fn clearing_activity_search_keeps_the_class_filter_and_returns_focus_to_the_input() {
    for theme in ["Dark theme", "Light theme"] {
        let directory = tempfile::tempdir().unwrap();
        let mut harness = activity(&directory.path().join("pomy.db"));
        click(&mut harness, theme);
        filter(&mut harness, "Class filter", "Work");
        harness.get_by_label("Search activity").focus();
        harness.run();
        harness.event(egui::Event::Text("PLAN".into()));
        harness.run();
        harness.get_by_label("Application usage").scroll_to_me();
        harness.run();
        harness.get_by_label("Recorded application usage: 2 min");
        click(&mut harness, "Clear activity search");
        assert_eq!(
            harness.get_by_label("Search activity").value().as_deref(),
            Some("")
        );
        assert!(harness.get_by_label("Search activity").is_focused());
        // The Work class still excludes the three minutes recorded in Browser.
        harness.get_by_label("Application usage").scroll_to_me();
        harness.run();
        harness.get_by_label("Recorded application usage: 3 min");
        harness.get_by_label("Search activity").focus();
        harness.run();
        harness.event(egui::Event::Text("scratch".into()));
        harness.run();
        harness.get_by_label("Application usage").scroll_to_me();
        harness.run();
        harness.get_by_label("Recorded application usage: 1 min");
    }
}
