//! Seed an isolated database and inspect app usage without recovering Engine state.
use pomy::{Command, Engine};
use pomy_core::Stamp;
use pomy_storage::Store;
use std::{path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(
        args.next()
            .ok_or("Usage: usage_fixture <database> [--probe]")?,
    );
    let probe = args.next().as_deref() == Some(std::ffi::OsStr::new("--probe"));
    if probe {
        let store = Store::open(&path)?;
        let state = store.load()?;
        let usage = store.usage()?;
        println!(
            "{}",
            serde_json::json!({
                "phase": format!("{:?}", state.timer.phase()),
                "session": state.timer.session().map(|session| session.id),
                "usage": usage.iter().map(|row| serde_json::json!({
                    "name": match &row.activity { pomy_core::Activity::App { name, .. } => Some(name.as_str()), _ => None },
                    "title": match &row.activity { pomy_core::Activity::App { title, .. } => title.as_deref(), _ => None },
                    "duration_ms": row.duration_ms,
                    "target": row.target,
                })).collect::<Vec<_>>(),
            })
        );
        if state.timer.phase() != pomy_core::Phase::Ready || state.timer.session().is_some() {
            return Err("Usage fixture unexpectedly has an active timer session".into());
        }
        return Ok(());
    }
    if path.exists() {
        return Err("Refusing to overwrite an existing database".into());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut engine = Engine::open(&path)?;
    let mut preferences = engine.snapshot().state.preferences;
    preferences.capture_activity = true;
    preferences.capture_titles = false;
    preferences.theme = pomy_core::Theme::Dark;
    engine.dispatch(
        Command::Preferences(preferences),
        Stamp {
            continuous_ms: None,
            monotonic_ms: 0,
            unix_ms: 0,
        },
    )?;
    Ok(())
}
