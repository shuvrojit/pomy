//! Seed an unused timer preview directory, or verify its persisted focus selection.
use pomy::{Command, Engine};
use pomy_core::{Mode, Preferences, Stamp, Theme};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let directory = args
        .next()
        .map(std::path::PathBuf::from)
        .ok_or("Usage: timer_fixture <data-directory> [--verify]")?;
    let database = directory.join("pomy.db");
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--verify")) {
        let snapshot = Engine::open(database)?.snapshot();
        let task = snapshot
            .state
            .timer
            .selected_target()
            .and_then(|t| t.task_id)
            .and_then(|id| snapshot.state.boards.task(id));
        if snapshot.state.timer.mode() != Mode::Focus
            || task.is_none_or(|t| t.title != "Design the landing page")
            || snapshot
                .state
                .timer
                .session()
                .is_none_or(|s| s.duration_ms == 0)
        {
            return Err("Native timer preview did not start focus on the selected task".into());
        }
        println!("Native timer selection and recorded focus verified");
        return Ok(());
    }
    if database.exists() {
        return Err("Refusing to overwrite an existing database".into());
    }
    std::fs::create_dir_all(&directory)?;
    let mut engine = Engine::open(database)?;
    let now = Stamp {
        continuous_ms: None,
        unix_ms: 0,
        monotonic_ms: 0,
    };
    engine.dispatch(
        Command::Preferences(Preferences {
            theme: Theme::Dark,
            sound: false,
            notifications: false,
            ..Default::default()
        }),
        now,
    )?;
    engine.dispatch(Command::AddBoard("Website launch".into()), now)?;
    let board = engine.snapshot().state.boards.boards[0].id;
    for title in [
        "Design the landing page",
        "Write the project brief",
        "Review keyboard and screen-reader accessibility across the onboarding, analytics, settings, and timer pages before launch",
    ] {
        engine.dispatch(
            Command::AddTask {
                board,
                title: title.into(),
            },
            now,
        )?;
    }
    engine.dispatch(Command::Mode(Mode::LongBreak), now)?;
    Ok(())
}
