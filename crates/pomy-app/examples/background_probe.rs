//! Read a disposable native preview's persisted timer without recovering its session.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let database = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or("Usage: background_probe <existing-database>")?;
    if !database.is_file() {
        return Err("The preview database does not exist".into());
    }
    let state = pomy_storage::Store::open(database)?.load()?;
    println!(
        "{}",
        serde_json::json!({
            "phase": format!("{:?}", state.timer.phase()),
            "session": state.timer.session().map(|s| s.id),
            "duration_ms": state.timer.session().map(|s| s.duration_ms).unwrap_or(0),
            "quick_notes": state.quick_notes,
        })
    );
    Ok(())
}
