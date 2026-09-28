//! Seed and verify journal data for the isolated native Wayland smoke check.
use chrono::Local;
use pomy::{Command, Engine};
use pomy_core::Stamp;

const TODAY_TEXT: &str = "Today note saved by native smoke.";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or("Usage: logger_fixture <unused-data-directory> [--verify]")?;
    let database = directory.join("pomy.db");
    let verify = std::env::args().nth(2).as_deref() == Some("--verify");
    if verify {
        verify_database(database)?;
        return Ok(());
    }
    if database.exists() {
        return Err("Refusing to overwrite an existing database".into());
    }
    std::fs::create_dir_all(&directory)?;
    let mut engine = Engine::open(database)?;
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine.dispatch(Command::AddBoard("Work".into()), now)?;
    let board = engine.snapshot().state.boards.boards[0].id;
    engine.dispatch(
        Command::AddTask {
            board,
            title: "Write the project brief".into(),
        },
        now,
    )?;
    let task = engine
        .snapshot()
        .state
        .boards
        .tasks
        .values()
        .find(|task| task.title == "Write the project brief")
        .ok_or("Fixture task was not created")?
        .id;
    let yesterday = Local::now().date_naive() - chrono::Duration::days(1);
    let markdown = format!(
        "# Yesterday\n\n- Drafted the brief\n- Follow up with the team\n\n```text\nKeep the scope small.\n```\n\nRemember: [@Write the project brief](pomy://task/{task})\n"
    );
    engine.dispatch(
        Command::SaveDailyLog {
            date: yesterday.to_string(),
            edit_id: None,
            markdown,
        },
        now,
    )?;
    Ok(())
}

fn verify_database(database: std::path::PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    if !database.is_file() {
        return Err("The preview database does not exist".into());
    }
    let state = Engine::open(database)?.snapshot().state;
    let today = Local::now().date_naive();
    let yesterday = today - chrono::Duration::days(1);
    let today_key = today.format("%Y-%m-%d").to_string();
    let previous_key = yesterday.format("%Y-%m-%d").to_string();
    if state.daily_logs.get(&today_key).map(String::as_str) != Some(TODAY_TEXT) {
        return Err(format!(
            "Native smoke did not save today's exact text: {:?}",
            state.daily_logs.get(&today_key)
        )
        .into());
    }
    let previous = state
        .daily_logs
        .get(&previous_key)
        .ok_or("Previous-day journal entry was lost")?;
    for expected in [
        "# Yesterday",
        "- Drafted the brief",
        "```text",
        "Keep the scope small.",
    ] {
        if !previous.contains(expected) {
            return Err(format!("Previous-day journal entry lost {expected:?}").into());
        }
    }
    let task = state
        .boards
        .tasks
        .values()
        .find(|task| task.title == "Write the project brief")
        .ok_or("Fixture task was lost")?;
    let mention = format!("[@Write the project brief](pomy://task/{})", task.id);
    if !previous.contains(&mention) {
        return Err("Previous-day task mention was not preserved".into());
    }
    println!(
        "Native logger edits persisted and the previous-day Markdown and task mention remained intact"
    );
    Ok(())
}
