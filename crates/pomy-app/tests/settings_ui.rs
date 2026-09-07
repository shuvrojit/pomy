use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::Stamp;

const NOW: Stamp = Stamp {
    monotonic_ms: 0,
    unix_ms: 0,
};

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
