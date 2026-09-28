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
    unix_ms: 1_000_000,
};

#[test]
fn automatic_backups_require_a_folder_and_save_the_chosen_interval() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let destination = directory.path().join("backups");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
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
        harness.query_by_label("Automatic backups").is_some(),
        "Settings must offer interval backups"
    );
    harness.get_by_label("Automatic backups").scroll_to_me();
    harness.run();
    harness.get_by_label("Automatic backups").click();
    harness.run();
    assert!(
        harness
            .get_by_label("Save changes")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Backup folder").scroll_to_me();
    harness.run();
    harness.get_by_label("Backup folder").focus();
    harness
        .get_by_label("Backup folder")
        .type_text(&destination.to_string_lossy());
    harness.run();
    harness.get_by_label("Backup interval unit").click();
    harness.run();
    harness.get_by_label("Hours").click();
    harness.run();
    harness.get_by_label("Back up every").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("6".into()));
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    harness.get_by_label("All changes saved");
    let saved = Engine::open(&path)
        .unwrap()
        .snapshot()
        .state
        .preferences
        .auto_backup;
    assert!(saved.enabled);
    assert_eq!(saved.directory, destination.to_string_lossy());
    assert_eq!(saved.interval_minutes, 360);
}

#[test]
fn an_invalid_backup_folder_can_be_discarded_or_disabled_in_a_small_window() {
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
    harness.get_by_label("Automatic backups").scroll_to_me();
    harness.run();
    harness.get_by_label("Automatic backups").click();
    harness.run();
    harness.get_by_label("Backup folder").scroll_to_me();
    harness.run();
    harness.get_by_label("Backup folder").focus();
    harness
        .get_by_label("Backup folder")
        .type_text("relative-folder");
    harness.run();
    assert!(
        harness
            .get_by_label("Save changes")
            .accesskit_node()
            .is_disabled()
    );
    for label in [
        "Backup folder",
        "Browse backup folder",
        "Save changes",
        "Discard changes",
    ] {
        let rect = harness.get_by_label(label).rect();
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 760.0 && rect.min.y >= 0.0 && rect.max.y <= 560.0,
            "{label} must fit the window: {rect:?}"
        );
    }
    harness.get_by_label("Discard changes").click();
    harness.run();
    harness.get_by_label("All changes saved");
    assert!(
        !harness
            .state()
            .1
            .snapshot()
            .state
            .preferences
            .auto_backup
            .enabled
    );
    harness.get_by_label("Automatic backups").scroll_to_me();
    harness.run();
    harness.get_by_label("Automatic backups").click();
    harness.run();
    harness.get_by_label("Automatic backups").click();
    harness.run();
    harness.get_by_label("All changes saved");
}

#[test]
fn backup_status_updates_do_not_replace_unsaved_settings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let mut prefs = engine.snapshot().state.preferences;
    prefs.auto_backup.enabled = true;
    prefs.auto_backup.directory = directory.path().join("my backups").to_string_lossy().into();
    engine
        .dispatch(pomy::Command::Preferences(prefs), NOW)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, NOW).unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Play a completion sound").click();
    harness.run();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        harness.state_mut().1.tick(NOW, None).unwrap();
        if harness
            .state()
            .1
            .snapshot()
            .auto_backup
            .last_success
            .is_some()
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Backup did not complete"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.run();
    harness.get_by_label("Unsaved changes");
    harness.get_by_label("Save changes").click();
    harness.run();
    let saved = Engine::open(&path).unwrap().snapshot();
    assert!(
        !saved.state.preferences.sound,
        "Status updates must preserve the edited preference"
    );
    assert!(saved.state.preferences.auto_backup.enabled);
}
