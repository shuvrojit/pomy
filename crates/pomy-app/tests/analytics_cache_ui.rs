use chrono::{Local, TimeZone};
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Command, Engine, UiState};
use pomy_core::{
    Activity, ActivityInterval, Allocation, AppState, DistractionRule, FocusTarget, Mode, Session,
    SessionOutcome, Stamp,
};

fn now_after(start_ms: i64, duration_ms: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        unix_ms: start_ms + duration_ms as i64 + 3_600_000,
        monotonic_ms: duration_ms + 3_600_000,
    }
}

fn focus_session(state: &AppState, start_ms: i64, duration_ms: u64, app: &str) -> Session {
    let task = state.boards.tasks.values().next().unwrap();
    Session {
        id: uuid::Uuid::new_v4(),
        mode: Mode::Focus,
        started_at_ms: start_ms,
        ended_at_ms: Some(start_ms + duration_ms as i64),
        duration_ms,
        outcome: SessionOutcome::Completed,
        allocations: vec![Allocation {
            target: Some(FocusTarget {
                board_id: task.board_id,
                task_id: Some(task.id),
            }),
            started_at_ms: start_ms,
            offset_ms: 0,
            duration_ms,
        }],
        activities: vec![ActivityInterval {
            activity: Activity::App {
                name: app.into(),
                title: None,
            },
            target: Some(FocusTarget {
                board_id: task.board_id,
                task_id: Some(task.id),
            }),
            started_at_ms: start_ms,
            offset_ms: 0,
            duration_ms,
        }],
    }
}

fn open_harness(engine: Engine) -> Harness<'static, (UiState, Engine)> {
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
    harness
}

fn fixture_state() -> (AppState, uuid::Uuid) {
    let mut state = AppState::default();
    let board = state.boards.add_board("Work").unwrap();
    let task = state.boards.add_task(board, "Draft").unwrap();
    (state, task)
}

fn start_today() -> i64 {
    let at = Local::now().date_naive().and_hms_opt(9, 0, 0).unwrap();
    Local
        .from_local_datetime(&at)
        .earliest()
        .unwrap()
        .timestamp_millis()
}

#[test]
fn changing_distraction_rules_reclassifies_unchanged_history() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let (state, _) = fixture_state();
    let start = start_today();
    let session = focus_session(&state, start, 60_000, "Browser");
    pomy_storage::Store::open(&path)
        .unwrap()
        .commit(&state, &[session])
        .unwrap();
    let engine = Engine::open(path).unwrap();
    let mut harness = open_harness(engine);
    harness.get_by_label("Non-distracting · 1 min");

    let mut preferences = harness.state_mut().1.snapshot().state.preferences;
    preferences
        .distraction_rules
        .push(DistractionRule::new(None, "Browser", "").unwrap());
    harness
        .state_mut()
        .1
        .dispatch(Command::Preferences(preferences), now_after(start, 60_000))
        .unwrap();
    harness.run();
    harness.get_by_label("Non-distracting · 0 s");
    harness.get_by_label("Distracting · 1 min");
}

#[test]
fn restoring_same_length_history_replaces_cached_totals() {
    let directory = tempfile::tempdir().unwrap();
    let first_path = directory.path().join("first.db");
    let replacement_path = directory.path().join("replacement.db");
    let (state, _) = fixture_state();
    let start = start_today();

    let first_session = focus_session(&state, start, 10 * 60_000, "Browser");
    pomy_storage::Store::open(&first_path)
        .unwrap()
        .commit(&state, &[first_session])
        .unwrap();
    let first_engine = Engine::open(&first_path).unwrap();

    let replacement_session = focus_session(&state, start, 5 * 60_000, "Browser");
    pomy_storage::Store::open(&replacement_path)
        .unwrap()
        .commit(&state, &[replacement_session])
        .unwrap();
    let mut replacement_engine = Engine::open(&replacement_path).unwrap();
    let replacement_backup = directory.path().join("replacement.json");
    replacement_engine
        .dispatch(
            Command::ExportBackup(replacement_backup.clone()),
            now_after(start, 5 * 60_000),
        )
        .unwrap();

    let mut harness = open_harness(first_engine);
    harness.get_by_label("Focus time: 10 min");
    harness
        .state_mut()
        .1
        .dispatch(
            Command::RestoreBackup(replacement_backup),
            now_after(start, 10 * 60_000),
        )
        .unwrap();
    harness.run();
    harness.get_by_label("Focus time: 5 min");
    harness.get_by_label("Non-distracting · 5 min");
}
