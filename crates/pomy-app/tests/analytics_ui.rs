use chrono::{Local, TimeZone};
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::{AppState, PauseReason, Stamp, Timer, TimerSettings};

fn stamp(start: i64, seconds: u64) -> Stamp {
    Stamp {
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
    harness.get_by_label("View chart data").click();
    harness.run();
    harness.get_by_label("00:00 · 5 min");
    harness.get_by_label("Previous").click();
    harness.run();
    harness.get_by_label("Focus time: 5 min");
    harness.get_by_label("23:00 · 5 min");
}
