//! Populate an unused, disposable directory with sample analytics for native UI checks.
use chrono::{Local, TimeZone};
use pomy_core::{
    Activity, AppState, DistractionRule, FocusTarget, Mode, Stamp, Theme, Timer, TimerSettings,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or("Usage: analytics_fixture <unused-data-directory>")?;
    let database = directory.join("pomy.db");
    if database.exists() {
        return Err("Refusing to overwrite an existing database".into());
    }
    std::fs::create_dir_all(&directory)?;
    let mut state = AppState::default();
    state.preferences.theme = Theme::Dark;
    state
        .preferences
        .distraction_rules
        .push(DistractionRule::new(None, "Browser", "")?);
    let work = state.boards.add_board("Website launch")?;
    let personal = state.boards.add_board("Personal")?;
    let design = state.boards.add_task(work, "Design the landing page")?;
    let code = state.boards.add_task(work, "Build the onboarding flow")?;
    let read = state.boards.add_task(personal, "Read and take notes")?;
    state
        .boards
        .edit_task(design, "Design the landing page", "", 90)?;
    state
        .boards
        .edit_task(code, "Build the onboarding flow", "", 120)?;
    state
        .boards
        .edit_task(read, "Read and take notes", "", 30)?;
    let mut sessions = Vec::new();
    for days_ago in 0..14 {
        let date = Local::now().date_naive() - chrono::Duration::days(days_ago);
        for (index, hour) in [9, 10, 13, 15]
            .into_iter()
            .enumerate()
            .take(4 - days_ago as usize % 3)
        {
            let start = Local
                .from_local_datetime(&date.and_hms_opt(hour, 0, 0).unwrap())
                .earliest()
                .ok_or("Invalid sample date")?
                .timestamp_millis();
            let stamp = |seconds: u64| Stamp {
                continuous_ms: None,
                unix_ms: start + seconds as i64 * 1_000,
                monotonic_ms: seconds * 1_000,
            };
            let total = (25 - (days_ago as u64 + index as u64 * 3) % 12) * 60;
            let (board, task, app) = match index {
                0 => (work, design, "Design editor"),
                1 | 2 => (work, code, "Code editor"),
                _ => (personal, read, "Reader"),
            };
            let mut timer = Timer::new(TimerSettings::default());
            timer.select_target(
                Some(FocusTarget {
                    board_id: board,
                    task_id: Some(task),
                }),
                stamp(0),
            );
            timer.start(stamp(0))?;
            let mut elapsed = 0;
            for (activity, seconds) in [
                (
                    Activity::App {
                        name: app.into(),
                        title: None,
                    },
                    total * 70 / 100,
                ),
                (
                    Activity::App {
                        name: "Browser".into(),
                        title: None,
                    },
                    total * 15 / 100,
                ),
                (Activity::Idle, total * 10 / 100),
                (
                    Activity::Unknown("Tracking unavailable".into()),
                    total - total * 70 / 100 - total * 15 / 100 - total * 10 / 100,
                ),
            ] {
                timer.observe(activity, stamp(elapsed));
                for second in elapsed + 1..=elapsed + seconds {
                    timer.tick(stamp(second));
                }
                elapsed += seconds;
            }
            timer.finish_early(stamp(elapsed))?;
            sessions.extend(timer.take_finished());
            timer.set_mode(Mode::ShortBreak)?;
            timer.start(stamp(elapsed))?;
            for second in elapsed + 1..=elapsed + 300 {
                timer.tick(stamp(second));
            }
            sessions.extend(timer.take_finished());
        }
    }
    pomy_storage::Store::open(database)?.commit(&state, &sessions)?;
    Ok(())
}
