use pomy_core::{Activity, AppState, Session, SessionOutcome};
use std::{io::Write, path::Path};

pub(crate) fn write_export(path: &Path, bytes: &[u8], extension: &str) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    {
        return Err(format!("Choose a .{extension} file for this export"));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    file.write_all(bytes).map_err(|e| e.to_string())?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) fn csv(state: &AppState, sessions: &[Session]) -> Result<Vec<u8>, String> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record([
            "session_id",
            "session_start_utc",
            "interval_start_utc",
            "outcome",
            "board",
            "task",
            "application",
            "title",
            "duration_ms",
            "activity_kind",
        ])
        .map_err(|e| e.to_string())?;
    for session in sessions {
        for allocation in &session.allocations {
            let board = allocation
                .target
                .as_ref()
                .and_then(|t| state.boards.board(t.board_id))
                .map(|b| b.name.as_str())
                .unwrap_or("");
            let task = allocation
                .target
                .as_ref()
                .and_then(|t| t.task_id)
                .and_then(|id| state.boards.task(id))
                .map(|t| t.title.as_str())
                .unwrap_or("");
            let start = allocation.offset_ms;
            let end = start + allocation.duration_ms;
            let mut cursor = start;
            let mut row = |from: u64, until: u64, activity: &Activity| -> Result<(), String> {
                let (app, title, kind) = match activity {
                    Activity::App { name, title } => {
                        (name.as_str(), title.as_deref().unwrap_or(""), "application")
                    }
                    Activity::Idle => ("", "", "idle"),
                    Activity::Unknown(_) => ("", "", "unknown"),
                };
                writer
                    .write_record([
                        session.id.to_string(),
                        iso(session.started_at_ms),
                        iso(allocation.started_at_ms + (from - start) as i64),
                        format!("{:?}", session.outcome),
                        cell(board),
                        cell(task),
                        cell(app),
                        cell(title),
                        (until - from).to_string(),
                        if session.outcome == SessionOutcome::Manual {
                            "manual"
                        } else {
                            kind
                        }
                        .into(),
                    ])
                    .map_err(|e| e.to_string())
            };
            for interval in &session.activities {
                let from = start.max(interval.offset_ms);
                let until = end.min(interval.offset_ms + interval.duration_ms);
                if from >= until {
                    continue;
                }
                if cursor < from {
                    row(cursor, from, &Activity::default())?;
                }
                row(from, until, &interval.activity)?;
                cursor = until;
            }
            if cursor < end {
                row(cursor, end, &Activity::default())?;
            }
        }
    }
    writer.into_inner().map_err(|e| e.to_string())
}

fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.to_rfc3339())
        .unwrap_or_else(|| ms.to_string())
}

pub(crate) fn usage_csv(
    state: &AppState,
    usage: &[pomy_core::UsageInterval],
) -> Result<Vec<u8>, String> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record([
            "usage_id",
            "interval_start_utc",
            "board",
            "task",
            "application",
            "title",
            "duration_ms",
            "activity_kind",
            "class",
            "tags",
        ])
        .map_err(|error| error.to_string())?;
    for row in usage {
        let board = row
            .target
            .as_ref()
            .and_then(|target| state.boards.board(target.board_id))
            .map_or("", |board| board.name.as_str());
        let task = row
            .target
            .as_ref()
            .and_then(|target| target.task_id)
            .and_then(|id| state.boards.task(id))
            .map_or("", |task| task.title.as_str());
        let (app, title, kind) = match &row.activity {
            Activity::App { name, title } => {
                (name.as_str(), title.as_deref().unwrap_or(""), "application")
            }
            Activity::Idle => ("", "", "idle"),
            Activity::Unknown(_) => ("", "", "unknown"),
        };
        let labels = state.application_labels.get(app);
        writer
            .write_record([
                row.id.to_string(),
                iso(row.started_at_ms),
                cell(board),
                cell(task),
                cell(app),
                cell(title),
                row.duration_ms.to_string(),
                kind.into(),
                cell(
                    labels
                        .and_then(|labels| labels.class.as_deref())
                        .unwrap_or(""),
                ),
                cell(
                    &labels
                        .map(|labels| labels.tags.join("; "))
                        .unwrap_or_default(),
                ),
            ])
            .map_err(|error| error.to_string())?;
    }
    writer.into_inner().map_err(|error| error.to_string())
}
fn cell(text: &str) -> String {
    if text.starts_with(['=', '+', '-', '@', '\t', '\r', '\n']) {
        format!("'{text}")
    } else {
        text.into()
    }
}
