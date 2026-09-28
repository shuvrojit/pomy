use chrono::Local;
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::Stamp;

#[test]
fn activity_settings_shortcut_reveals_the_switch_and_reflects_saved_state() {
    use pomy::Command;
    use pomy_core::{Preferences, Theme};

    for theme in [Theme::Dark, Theme::Light] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pomy.db");
        let now = Stamp {
            continuous_ms: None,
            monotonic_ms: 0,
            unix_ms: 0,
        };
        let mut engine = Engine::open(&path).unwrap();
        engine
            .dispatch(
                Command::Preferences(Preferences {
                    theme,
                    ..Default::default()
                }),
                now,
            )
            .unwrap();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(760.0, 560.0))
            .build_ui_state(
                |ui, state: &mut (UiState, Engine)| {
                    for command in state.0.show(ui, &state.1.snapshot()) {
                        state.1.dispatch(command, now).unwrap();
                    }
                },
                (UiState::default(), engine),
            );
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
            .click();
        harness.run();
        harness.get_by_label("Activity tracking is off");
        harness.get_by_label("Tracking settings").click();
        harness.run();
        let toggle = harness.get_by_label("Enable activity tracking");
        let rect = toggle.rect();
        assert!(
            rect.min.y >= 24.0 && rect.max.y < 480.0 && rect.max.x <= 760.0,
            "The shortcut should reveal the switch above the save bar: {rect:?}"
        );
        toggle.click();
        harness.run();
        harness.get_by_label("Save changes").click();
        harness.run();
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
            .click();
        harness.run();
        harness.get_by_label("Activity tracking is on");

        harness.get_by_label("Tracking settings").click();
        harness.run();
        harness.get_by_label("Enable activity tracking").click();
        harness.run();
        harness.get_by_label("Discard changes").click();
        harness.run();
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
            .click();
        harness.run();
        harness.get_by_label("Activity tracking is on");

        harness.get_by_label("Tracking settings").click();
        harness.run();
        harness.get_by_label("Enable activity tracking").click();
        harness.run();
        harness.get_by_label("Save changes").click();
        harness.run();
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
            .click();
        harness.run();
        harness.get_by_label("Activity tracking is off");
        assert!(
            !Engine::open(&path)
                .unwrap()
                .snapshot()
                .state
                .preferences
                .capture_activity
        );
    }
}

#[test]
fn activity_has_its_own_destination_in_both_sidebar_sizes() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (
                UiState::default(),
                Engine::open(directory.path().join("pomy.db")).unwrap(),
            ),
        );
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
        .click();
    harness.run();
    harness.get_by_label("Application usage");
    harness.get_by_label("Export application usage CSV");
    assert!(harness.query_by_label("Session timeline").is_none());
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Session timeline");
    assert!(harness.query_by_label("Application usage").is_none());
    assert!(
        harness
            .query_by_label("Export application usage CSV")
            .is_none()
    );
    harness.get_by_label("Collapse sidebar").click();
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
        .click();
    harness.run();
    harness.get_by_label("Application usage");
    harness.get_by_label("Expand sidebar").click();
    harness.run();
    for label in ["Activity", "Settings", "Light theme", "Dark theme"] {
        let rect = harness
            .get_by_role_and_label(egui::accesskit::Role::Button, label)
            .rect();
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 760.0 && rect.min.y >= 0.0 && rect.max.y <= 560.0,
            "{label} must remain visible in the expanded sidebar: {rect:?}"
        );
    }
}

#[test]
fn activity_exposes_application_class_filter_and_classification_action() {
    use pomy::Command;
    use pomy_core::{Activity, Preferences};
    use pomy_platform::{Capabilities, PlatformSample};

    let directory = tempfile::tempdir().unwrap();
    let start = chrono::TimeZone::from_local_datetime(
        &Local,
        &Local::now().date_naive().and_hms_opt(12, 0, 0).unwrap(),
    )
    .single()
    .unwrap()
    .timestamp_millis();
    let at = |seconds: u64| Stamp {
        continuous_ms: None,
        unix_ms: start + seconds as i64 * 1_000,
        monotonic_ms: seconds * 1_000,
    };
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    let sample = |name: &str| {
        Some(PlatformSample {
            activity: Activity::App {
                name: name.into(),
                title: None,
            },
            locked: Some(false),
            capabilities: Capabilities::default(),
        })
    };
    engine.tick(at(0), sample("Editor")).unwrap();
    engine.tick(at(5), sample("Browser")).unwrap();
    engine.tick(at(10), sample("Browser")).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, at(10)).unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
        .click();
    harness.run();
    harness.get_by_label("Class filter");
    harness.get_by_label("Classify Editor").scroll_to_me();
    harness.run();
    harness.get_by_label("Classify Editor").click();
    harness.run();
    harness.get_by_label("Labels apply to all past and future activity for this application.");
    harness.get_by_label("Class").click();
    harness.run();
    harness.get_by_label("Class").type_text("Development");
    harness.run();
    harness.get_by_label("Tags").click();
    harness.run();
    harness.get_by_label("Tags").type_text("coding, focus");
    harness.run();
    assert_eq!(
        harness.get_by_label("Class").value().as_deref(),
        Some("Development")
    );
    assert_eq!(
        harness.get_by_label("Tags").value().as_deref(),
        Some("coding, focus")
    );
    harness.get_by_label("Save labels").click();
    harness.run();
    let labels = &harness.state().1.snapshot().state.application_labels["Editor"];
    assert_eq!(labels.class.as_deref(), Some("Development"));
    assert_eq!(labels.tags, ["coding", "focus"]);

    harness.get_by_label("Class filter").scroll_to_me();
    harness.run();
    harness.get_by_label("Class filter").click();
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Development")
        .click();
    harness.run();
    harness.get_by_label("Application usage").scroll_to_me();
    harness.run();
    harness.get_by_label("Recorded application usage: 5 s");
}

#[test]
fn activity_explains_application_usage_when_no_intervals_are_recorded() {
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
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
        .click();
    harness.run();
    let heading = harness.get_by_label("Application usage");
    heading.scroll_to_me();
    harness.run();
    harness.get_by_label("No application usage recorded for this view.");
}

#[test]
fn enabled_application_recording_explains_an_empty_date_without_suggesting_enable() {
    use pomy::{Command, Engine};
    use pomy_core::{Preferences, Stamp};

    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            Stamp {
                continuous_ms: None,
                monotonic_ms: 0,
                unix_ms: Local::now().timestamp_millis(),
            },
        )
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), engine),
        );
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
        .click();
    harness.run();
    let heading = harness.get_by_label("Application usage");
    heading.scroll_to_me();
    harness.run();
    harness.get_by_label(
        "No application observations in this range. Try another date or check desktop capabilities in Settings.",
    );
    assert!(
        harness
            .query_by_label(
                "Enable application usage recording in Settings to collect future activity."
            )
            .is_none()
    );
}

#[test]
fn task_filter_limits_attached_usage_without_changing_focus_time() {
    use pomy::{Command, Engine};
    use pomy_core::{Activity, Preferences, Stamp};
    use pomy_platform::{Capabilities, PlatformSample};

    let directory = tempfile::tempdir().unwrap();
    let start = Local::now().timestamp_millis();
    let at = |seconds: u64| Stamp {
        continuous_ms: None,
        unix_ms: start + seconds as i64 * 1_000,
        monotonic_ms: seconds * 1_000,
    };
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), at(0))
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Write the brief".into(),
            },
            at(0),
        )
        .unwrap();
    let task = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    engine.dispatch(Command::FocusTask(task), at(0)).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    let sample = |name: &str| {
        Some(PlatformSample {
            activity: Activity::App {
                name: name.into(),
                title: None,
            },
            locked: Some(false),
            capabilities: Capabilities::default(),
        })
    };
    engine.tick(at(0), sample("Editor")).unwrap();
    for second in 1..=60 {
        engine.tick(at(second), sample("Editor")).unwrap();
    }
    engine.dispatch(Command::Pause, at(60)).unwrap();
    engine.dispatch(Command::Finish, at(60)).unwrap();
    engine.tick(at(60), sample("Browser")).unwrap();
    engine.tick(at(61), sample("Browser")).unwrap();

    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 900.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), engine),
        );
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
        .click();
    harness.run();
    let heading = harness.get_by_label("Application usage");
    heading.scroll_to_me();
    harness.run();
    harness.get_by_label("Recorded application usage: 1 min 1 s");
    harness.get_by_label("Attached to tasks: 1 min");
    harness.get_by_label("Unassigned: 1 s");

    harness.get_by_label("Task filter").scroll_to_me();
    harness.run();
    harness.get_by_label("Task filter").click();
    harness.run();
    harness
        .get_by_role_and_label(eframe::egui::accesskit::Role::Button, "Write the brief")
        .click();
    harness.run();
    harness.get_by_label("Application usage").scroll_to_me();
    harness.run();
    harness.get_by_label("Recorded application usage: 1 min");
    harness.get_by_label("Attached to tasks: 1 min");
    harness.get_by_label("Unassigned: 0 s");
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Focus time: 1 min");
    assert!(harness.query_by_label("Application usage").is_none());
}

#[test]
fn activity_includes_usage_recorded_outside_focus_sessions() {
    use pomy::Command;
    use pomy_core::{Activity, Preferences};
    use pomy_platform::{Capabilities, PlatformSample};

    let directory = tempfile::tempdir().unwrap();
    let start = Local::now().timestamp_millis();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let at = |seconds: u64| Stamp {
        continuous_ms: None,
        unix_ms: start + seconds as i64 * 1_000,
        monotonic_ms: seconds * 1_000,
    };
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    let sample = |name: &str| {
        Some(PlatformSample {
            activity: Activity::App {
                name: name.into(),
                title: Some("Private window title".into()),
            },
            locked: Some(false),
            capabilities: Capabilities::default(),
        })
    };
    engine.tick(at(0), sample("Editor")).unwrap();
    engine.tick(at(4), sample("Browser")).unwrap();
    engine.tick(at(8), sample("Browser")).unwrap();
    assert!(
        engine.snapshot().current_usage.is_some() || !engine.snapshot().usage.is_empty(),
        "Engine should expose the application usage recorded by the ticks"
    );

    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), engine),
        );
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
        .click();
    harness.run();
    harness.get_by_label("Application filter").click();
    harness.run();
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Browser");
    harness.get_by_label("All applications").click();
    harness.run();
    let usage_heading = harness.get_by_label("Application usage");
    usage_heading.scroll_to_me();
    harness.run();
    harness.get_by_label("Recorded application usage");
    harness.get_by_label("Recorded application usage: 8 s");
    harness.get_by_label("Latest usage");
    harness.get_by_label("Task: Unassigned");
    assert!(harness.query_by_label("Private window title").is_none());

    // Each destination keeps its own date and filters. Applications observed
    // outside focus belong in Activity's picker, not the session-history picker.
    harness.get_by_label("Application filter").scroll_to_me();
    harness.run();
    harness.get_by_label("Application filter").click();
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Browser")
        .click();
    harness.run();
    harness.get_by_label("Recorded application usage: 4 s");
    harness.get_by_label("Previous").click();
    harness.run();
    let today = Local::now().date_naive();
    let yesterday_label = today.pred_opt().unwrap().format("%A, %d %B %Y").to_string();
    harness.get_by_label(&yesterday_label);
    harness.get_by_label("No application usage matches these filters.");

    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label(&today.format("%A, %d %B %Y").to_string());
    assert_eq!(
        harness
            .get_by_label("Application filter")
            .value()
            .as_deref(),
        Some("All applications")
    );
    harness.get_by_label("Application filter").click();
    harness.run();
    assert!(harness.query_by_label("Browser").is_none());
    assert!(harness.query_by_label("Editor").is_none());
    harness.get_by_label("All applications").click();
    harness.run();
    harness.get_by_label("Next").click();
    harness.run();

    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
        .click();
    harness.run();
    harness.get_by_label(&yesterday_label);
    assert_eq!(
        harness
            .get_by_label("Application filter")
            .value()
            .as_deref(),
        Some("Browser")
    );
    harness.get_by_label("Today").click();
    harness.run();
    harness.get_by_label("Recorded application usage: 4 s");
}
