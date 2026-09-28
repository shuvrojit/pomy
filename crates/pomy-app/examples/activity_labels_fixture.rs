//! Populate an unused database with application class and tag examples.
use chrono::{Local, TimeZone};
use pomy_core::{Activity, AppState, ApplicationLabels, FocusTarget, Theme, UsageInterval};
use pomy_storage::Store;
use uuid::Uuid;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let database = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or("Usage: activity_labels_fixture <unused-database-path>")?;
    if database.exists() {
        return Err("Refusing to overwrite an existing database".into());
    }
    if let Some(parent) = database.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut state = AppState::default();
    state.preferences.theme = Theme::Dark;
    state.preferences.capture_activity = false;
    state.preferences.capture_titles = false;

    let work = state.boards.add_board("Product launch")?;
    let personal = state.boards.add_board("Personal learning")?;
    let planning = state.boards.add_task(work, "Plan release milestones")?;
    let implementation = state.boards.add_task(work, "Build editor features")?;
    let reading = state.boards.add_task(personal, "Read systems notes")?;

    let labels = [
        (
            "Editor",
            ApplicationLabels::new("Work", vec!["Rust".into(), "planning".into()])?,
        ),
        (
            "Browser",
            ApplicationLabels::new("Study", vec!["reading".into()])?,
        ),
        (
            "Terminal",
            ApplicationLabels::new("Work", vec!["Rust".into()])?,
        ),
        (
            "Music",
            ApplicationLabels::new("Personal", vec!["audio".into()])?,
        ),
        (
            "A Long Application Name for Narrow Layout Preview",
            ApplicationLabels::new(
                "A Long Organization Class for Narrow Activity Layouts",
                vec!["long-tag-name-for-layout-preview".into()],
            )?,
        ),
    ];
    state.application_labels.extend(
        labels
            .into_iter()
            .map(|(application, labels)| (application.to_owned(), labels)),
    );

    let today = Local::now().date_naive();
    let start = Local
        .from_local_datetime(&today.and_hms_opt(9, 0, 0).ok_or("Invalid local time")?)
        .earliest()
        .ok_or("Invalid local date")?
        .timestamp_millis();
    let rows = [
        interval(
            "Editor",
            Some("Release plan and Rust notes"),
            Some((work, planning)),
            start,
            42,
        ),
        interval(
            "Browser",
            Some("Reading: systems design"),
            Some((personal, reading)),
            start + 45 * 60_000,
            31,
        ),
        interval(
            "Terminal",
            Some("cargo test pomy-core"),
            Some((work, implementation)),
            start + 80 * 60_000,
            37,
        ),
        interval(
            "Music",
            Some("Focus playlist"),
            None,
            start + 120 * 60_000,
            24,
        ),
        interval(
            "Unclassified application",
            Some("No class or tags assigned"),
            None,
            start + 150 * 60_000,
            18,
        ),
        interval(
            "Editor",
            Some("Unassigned scratch buffer"),
            None,
            start + 175 * 60_000,
            13,
        ),
        interval(
            "A Long Application Name for Narrow Layout Preview",
            Some("Very long sample title for preview layout"),
            Some((work, implementation)),
            start + 195 * 60_000,
            16,
        ),
    ];
    Store::open(database)?.commit_with_usage(&state, &[], &rows)?;
    Ok(())
}

fn interval(
    name: &str,
    title: Option<&str>,
    assignment: Option<(Uuid, Uuid)>,
    started_at_ms: i64,
    duration_minutes: u64,
) -> UsageInterval {
    let target = assignment.map(|(board_id, task_id)| FocusTarget {
        board_id,
        task_id: Some(task_id),
    });
    UsageInterval {
        id: Uuid::new_v4(),
        activity: Activity::App {
            name: name.to_owned(),
            title: title.map(str::to_owned),
        },
        target,
        started_at_ms,
        duration_ms: duration_minutes * 60_000,
    }
}
