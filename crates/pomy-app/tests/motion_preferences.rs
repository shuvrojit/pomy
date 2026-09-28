use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::{Preferences, Stamp};

const NOW: Stamp = Stamp {
    continuous_ms: None,
    monotonic_ms: 0,
    unix_ms: 0,
};

#[test]
fn reduce_motion_is_a_saved_setting_that_can_be_discarded() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 700.0))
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
    harness.get_by_label("Reduce motion");
    harness.get_by_label("Reduce motion").click();
    harness.run();
    assert!(!harness.state().1.snapshot().state.preferences.reduce_motion);
    harness.get_by_label("Discard changes").click();
    harness.run();
    assert!(!harness.state().1.snapshot().state.preferences.reduce_motion);

    harness.get_by_label("Reduce motion").click();
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    assert!(harness.state().1.snapshot().state.preferences.reduce_motion);
    assert!(
        Engine::open(&path)
            .unwrap()
            .snapshot()
            .state
            .preferences
            .reduce_motion
    );
}

#[test]
fn older_preference_data_defaults_to_full_motion() {
    let preferences: Preferences = serde_json::from_str(r#"{"idle_minutes":5}"#).unwrap();
    assert!(!preferences.reduce_motion);
}
