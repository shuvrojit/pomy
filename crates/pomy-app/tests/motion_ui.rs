use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};

#[test]
fn sidebar_resizes_over_multiple_frames_and_settles_without_changing_page() {
    let directory = tempfile::tempdir().unwrap();
    let engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(32)
        .with_size(egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    let expanded = harness.get_by_label("Boards").rect().right();
    harness.get_by_label("Collapse sidebar").click();
    harness.step();
    harness.step();
    let intermediate = harness.get_by_label("Boards").rect().right();
    harness.run();
    let collapsed = harness.get_by_label("Boards").rect().right();
    assert!(
        intermediate < expanded && intermediate > collapsed,
        "Sidebar should visibly interpolate: expanded={expanded}, intermediate={intermediate}, collapsed={collapsed}"
    );
    harness.get_by_label("A place for your projects.");
    harness.get_by_label("Expand sidebar").click();
    harness.run();
    assert_eq!(harness.get_by_label("Boards").rect().right(), expanded);
    harness.get_by_label("A place for your projects.");
}

fn opacity(harness: &Harness<'_, (UiState, Engine)>, label: &str) -> f32 {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == label => Some(
                f32::from(text.override_text_color.unwrap_or(text.fallback_color).a()) / 255.0
                    * text.opacity_factor,
            ),
            _ => None,
        })
        .expect("The page description should be painted")
}

#[test]
fn page_changes_fade_without_moving_content_and_reduced_motion_is_immediate() {
    for reduced in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
        engine
            .dispatch(
                pomy::Command::Preferences(pomy_core::Preferences {
                    reduce_motion: reduced,
                    ..Default::default()
                }),
                pomy_core::Stamp {
                    continuous_ms: None,
                    monotonic_ms: 0,
                    unix_ms: 0,
                },
            )
            .unwrap();
        let mut harness = Harness::builder()
            .with_step_dt(1.0 / 60.0)
            .with_max_steps(32)
            .with_size(egui::vec2(760.0, 560.0))
            .build_ui_state(
                |ui, state: &mut (UiState, Engine)| {
                    state.0.show(ui, &state.1.snapshot());
                },
                (UiState::default(), engine),
            );
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
            .click();
        harness.step();
        let label = "See how your application time is distributed.";
        let during = opacity(&harness, label);
        let position = harness.get_by_label(label).rect();
        if reduced {
            assert_eq!(during, 1.0);
        } else {
            assert!(
                during > 0.0 && during < 1.0,
                "New page should visibly fade in: {during}"
            );
        }
        harness.run();
        assert_eq!(opacity(&harness, label), 1.0);
        assert_eq!(
            harness.get_by_label(label).rect(),
            position,
            "Fades must keep input geometry stable"
        );
        if reduced {
            harness.get_by_label("Collapse sidebar").click();
            harness.step();
            harness.step();
            let immediate = harness
                .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
                .rect();
            harness.run();
            assert_eq!(
                harness
                    .get_by_role_and_label(egui::accesskit::Role::Button, "Activity")
                    .rect(),
                immediate
            );
        }
    }
}
