use eframe::egui;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use pomy::{Engine, UiState};
use pomy_core::Stamp;

const NOW: Stamp = Stamp {
    continuous_ms: None,
    monotonic_ms: 0,
    unix_ms: 0,
};

#[test]
fn activity_switch_saves_and_discards_without_stopping_focus_or_erasing_history() {
    use pomy::Command;
    use pomy_core::{Activity, Phase, Preferences};
    use pomy_platform::{Capabilities, PlatformSample};

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let at = |seconds: u64| Stamp {
        continuous_ms: None,
        monotonic_ms: seconds * 1_000,
        unix_ms: seconds as i64 * 1_000,
    };
    let sample = |name: &str| {
        Some(PlatformSample {
            activity: Activity::App {
                name: name.into(),
                title: Some("Window title".into()),
            },
            locked: Some(false),
            capabilities: Capabilities::default(),
        })
    };
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                capture_titles: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.tick(at(0), sample("Editor")).unwrap();
    engine.tick(at(1), sample("Editor")).unwrap();
    let session = engine.snapshot().state.timer.session().unwrap().id;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine, Stamp)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, state.2).unwrap();
                }
            },
            (UiState::default(), engine, at(2)),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    harness
        .get_by_label("Enable activity tracking")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Enable activity tracking").click();
    harness.run();
    assert!(
        harness
            .state()
            .1
            .snapshot()
            .state
            .preferences
            .capture_activity,
        "Draft edits must wait for Save changes"
    );
    assert!(
        harness
            .get_by_label("Also record window titles")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Discard changes").click();
    harness.run();
    assert!(
        !harness
            .get_by_label("Also record window titles")
            .accesskit_node()
            .is_disabled()
    );

    harness.get_by_label("Enable activity tracking").click();
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    assert!(
        !harness
            .state()
            .1
            .snapshot()
            .state
            .preferences
            .capture_activity
    );
    harness
        .state_mut()
        .1
        .tick(at(3), sample("Disabled app"))
        .unwrap();
    harness
        .state_mut()
        .1
        .tick(at(5), sample("Disabled app"))
        .unwrap();
    let off = harness.state().1.snapshot();
    assert_eq!(off.state.timer.phase(), Phase::Running);
    assert_eq!(off.state.timer.session().unwrap().id, session);
    assert!(off.current_usage.is_none());
    assert_eq!(
        off.usage.iter().map(|row| row.duration_ms).sum::<u64>(),
        2_000
    );
    assert!(
        off.usage
            .iter()
            .all(|row| matches!(&row.activity, Activity::App {name, ..} if name == "Editor"))
    );

    harness.state_mut().2 = at(5);
    harness.get_by_label("Enable activity tracking").click();
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    harness
        .state_mut()
        .1
        .tick(at(5), sample("Browser"))
        .unwrap();
    harness
        .state_mut()
        .1
        .tick(at(6), sample("Browser"))
        .unwrap();
    let on = harness.state().1.snapshot();
    assert!(on.state.preferences.capture_activity);
    assert!(
        on.state.preferences.capture_titles,
        "Keep the user's existing title preference"
    );
    assert_eq!(on.state.timer.phase(), Phase::Running);
    assert_eq!(on.state.timer.session().unwrap().id, session);
    let current = on.current_usage.unwrap();
    assert_eq!(current.started_at_ms, at(5).unix_ms);
    assert_eq!(current.duration_ms, 1_000);
    assert!(matches!(&current.activity, Activity::App {name, ..} if name == "Browser"));
    harness
        .state_mut()
        .1
        .dispatch(Command::Pause, at(6))
        .unwrap();
    drop(harness);
    let saved = Engine::open(path).unwrap().snapshot();
    assert!(saved.state.preferences.capture_activity);
    assert_eq!(
        saved.usage.iter().map(|row| row.duration_ms).sum::<u64>(),
        3_000
    );
}

#[test]
fn settings_offer_an_explicit_quit_without_saving_unrelated_drafts() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, NOW).unwrap();
                }
            },
            (
                UiState::default(),
                Engine::open(directory.path().join("pomy.db")).unwrap(),
            ),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    assert!(!harness.state_mut().0.take_quit_request());
    harness.get_by_label("Play a completion sound").click();
    harness.run();
    let quit = harness.get_by_label("Quit Pomy");
    assert!(quit.rect().max.x <= 760.0 && quit.rect().max.y <= 560.0);
    quit.click();
    harness.run();
    assert!(harness.state_mut().0.take_quit_request());
    assert!(
        !harness.state_mut().0.take_quit_request(),
        "Quit should be delivered once"
    );
    assert!(
        harness.state().1.snapshot().state.preferences.sound,
        "Quit must not silently save settings drafts"
    );
}

#[test]
fn visible_settings_save_preferences_and_timer_changes_together() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1120.0, 900.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, NOW).unwrap();
                }
            },
            (UiState::default(), Engine::open(&path).unwrap()),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    assert!(
        harness.query_by_label("Focus minutes").is_some(),
        "Timer settings should be visible without expanding a section"
    );
    harness.get_by_label("Play a completion sound").click();
    harness.run();
    harness.get_by_label("Focus minutes").scroll_to_me();
    harness.run();
    harness.get_by_label("Focus minutes").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::A);
    harness.event(egui::Event::Text("40".into()));
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(harness.state().1.snapshot().state.preferences.sound);
    assert_eq!(
        harness
            .state()
            .1
            .snapshot()
            .state
            .timer
            .settings()
            .focus_minutes,
        25
    );
    harness.get_by_label("Unsaved changes");
    harness.get_by_label("Save changes").click();
    harness.run();
    let saved = Engine::open(path).unwrap().snapshot();
    assert!(!saved.state.preferences.sound);
    assert_eq!(saved.state.timer.settings().focus_minutes, 40);
    harness.get_by_label("All changes saved");
}

#[test]
fn an_invalid_rule_keeps_save_and_discard_visible_in_a_small_window() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, NOW).unwrap();
                }
            },
            (UiState::default(), Engine::open(path).unwrap()),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Play a completion sound").click();
    harness.run();
    harness.get_by_label("Add distraction rule").scroll_to_me();
    harness.run();
    harness.get_by_label("Add distraction rule").click();
    harness.run();
    harness.get_by_label("Application pattern").scroll_to_me();
    harness.run();
    harness.get_by_label("Application pattern").click();
    harness.run();
    harness.get_by_label("Application pattern").type_text("[");
    harness.run();
    assert_eq!(
        harness
            .get_by_label("Application pattern")
            .value()
            .as_deref(),
        Some("[")
    );
    let save = harness.get_by_label("Save changes");
    assert!(
        save.accesskit_node().is_disabled(),
        "An invalid rule must not be saved"
    );
    assert!(
        save.rect().max.y <= 560.0,
        "Validation errors must not push Save changes outside the window"
    );
    assert!(harness.get_by_label("Discard changes").rect().max.y <= 560.0);
    harness.get_by_label("Discard changes").click();
    harness.run();
    harness.get_by_label("All changes saved");
    let saved = harness.state().1.snapshot().state.preferences;
    assert!(saved.sound);
    assert!(saved.distraction_rules.is_empty());
}

#[test]
fn failed_settings_writes_are_reported_until_retry_succeeds() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(pomy::Command::Preferences(Default::default()), NOW)
        .unwrap();
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_settings BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture storage failure'); END;").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    // The real engine reports the fixture's storage error through its snapshot.
                    let _ = state.1.dispatch(command, NOW);
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Play a completion sound").click();
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    assert!(harness.state().1.snapshot().error.is_some());
    assert!(
        harness.query_by_label("Changes not saved").is_some(),
        "A failed write must not be reported as saved"
    );
    // Reopening an engine writes its recovery checkpoint, so release the
    // storage fault before verifying that the failed save left the old value.
    fixture
        .execute_batch("DROP TRIGGER refuse_settings;")
        .unwrap();
    assert!(
        Engine::open(&path)
            .unwrap()
            .snapshot()
            .state
            .preferences
            .sound
    );
    harness.get_by_label("Retry saving").click();
    harness.run();
    harness.get_by_label("All changes saved");
    assert!(
        !Engine::open(path)
            .unwrap()
            .snapshot()
            .state
            .preferences
            .sound
    );
}

#[test]
fn cancelling_data_deletion_keeps_unsaved_settings_edits() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, NOW).unwrap();
                }
            },
            (UiState::default(), Engine::open(&path).unwrap()),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Play a completion sound").click();
    harness.run();
    harness.get_by_label("Delete history").scroll_to_me();
    harness.run();
    harness.get_by_label("Delete history").click();
    harness.run();
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(
        harness.query_by_label("Unsaved changes").is_some(),
        "Cancelling deletion must preserve the settings draft"
    );
    harness.get_by_label("Save changes").click();
    harness.run();
    assert!(
        !Engine::open(path)
            .unwrap()
            .snapshot()
            .state
            .preferences
            .sound
    );
}

#[test]
fn excluded_applications_can_be_entered_on_separate_lines() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, NOW).unwrap();
                }
            },
            (UiState::default(), Engine::open(&path).unwrap()),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Excluded applications").scroll_to_me();
    harness.run();
    harness.get_by_label("Excluded applications").click();
    harness.run();
    harness
        .get_by_label("Excluded applications")
        .type_text("First App");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness
        .get_by_label("Excluded applications")
        .type_text("Second App");
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    assert_eq!(
        Engine::open(path)
            .unwrap()
            .snapshot()
            .state
            .preferences
            .excluded_apps,
        vec!["First App", "Second App"]
    );
}

#[test]
fn settings_controls_stay_inside_the_minimum_window_width() {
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
    harness.get_by_label("Settings").click();
    harness.run();
    for width in [760.0, 1280.0, 760.0] {
        harness.set_size(egui::vec2(width, 560.0));
        harness.run();
        for label in [
            "Show session notifications",
            "Play a completion sound",
            "Launch at login",
        ] {
            assert!(
                harness.get_by_label(label).rect().right() <= width,
                "{label} must fit inside the window after resizing"
            );
        }
    }
}
