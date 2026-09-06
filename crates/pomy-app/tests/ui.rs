use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::{Phase, Stamp};

#[test]
fn timer_buttons_start_and_pause_real_application_state() {
    let directory = tempfile::tempdir().unwrap();
    let engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut (UiState, Engine)| {
            for command in state.0.show(ui, &state.1.snapshot()) {
                state
                    .1
                    .dispatch(
                        command,
                        Stamp {
                            monotonic_ms: 0,
                            unix_ms: 100_000,
                        },
                    )
                    .unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Start focus").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Running
    );
    harness.get_by_label("Pause").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Paused
    );
    harness.get_by_label("Resume");
}
