//! Seed disposable session history for native timeline layout checks.
use chrono::{Local, TimeZone};
use pomy_core::{Activity, AppState, FocusTarget, Stamp, Theme, Timer, TimerSettings};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or("Usage: session_fixture <unused-data-directory>")?;
    let database = directory.join("pomy.db");
    if database.exists() {
        return Err("Refusing to overwrite an existing database".into());
    }
    std::fs::create_dir_all(&directory)?;
    let mut state = AppState::default();
    state.preferences.theme = Theme::Dark;
    let board = state.boards.add_board("Website launch")?;
    let design = state.boards.add_task(board, "Design the landing page")?;
    let review = state
        .boards
        .add_task(board, "Review accessibility and keyboard navigation")?;
    let start = Local::now().date_naive().and_hms_opt(9, 0, 0).unwrap();
    let start = Local
        .from_local_datetime(&start)
        .earliest()
        .ok_or("Invalid sample date")?
        .timestamp_millis();
    let stamp = |seconds: u64| Stamp {
        continuous_ms: None,
        unix_ms: start + seconds as i64 * 1000,
        monotonic_ms: seconds * 1000,
    };
    let mut timer = Timer::new(TimerSettings::default());
    timer.select_target(
        Some(FocusTarget {
            board_id: board,
            task_id: Some(design),
        }),
        stamp(0),
    );
    timer.start(stamp(0))?;
    let mut elapsed = 0;
    for (activity, seconds, task) in [
        (Activity::Unknown("Tracking is off".into()), 5, Some(design)),
        (Activity::App { name: "Alacritty".into(), title: Some("Create a plan to build this tool in Rust | pomy".into()) }, 90, Some(design)),
        (Activity::App { name: "Firefox".into(), title: Some("Design research · Accessible navigation, keyboard shortcuts, and readable layouts for the Website launch project — Mozilla Firefox".into()) }, 45, Some(design)),
        (Activity::Idle, 15, None),
        (Activity::App { name: "Code editor".into(), title: Some("session_timeline.rs — Review accessibility and keyboard navigation".into()) }, 120, Some(review)),
    ] {
        timer.select_target(task.map(|task| FocusTarget { board_id: board, task_id: Some(task) }), stamp(elapsed));
        timer.observe(activity, stamp(elapsed));
        for second in elapsed + 1..=elapsed + seconds { timer.tick(stamp(second)); }
        elapsed += seconds;
    }
    timer.finish_early(stamp(elapsed))?;
    let mut sessions = timer.take_finished();
    // Reproduce the short duplicate records seen in older captures.
    let repeated = sessions[0].activities.remove(1);
    for index in (0..18).rev() {
        let mut row = repeated.clone();
        row.started_at_ms += index * 5000;
        row.offset_ms += index as u64 * 5000;
        row.duration_ms = 5000;
        sessions[0].activities.insert(1, row);
    }
    pomy_storage::Store::open(database)?.commit(&state, &sessions)?;
    Ok(())
}
