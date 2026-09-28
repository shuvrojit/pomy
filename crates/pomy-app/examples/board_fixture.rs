//! Create sample boards in a new, disposable data directory for native UI checks.
use pomy::{Command, Engine};
use pomy_core::{ColumnRole, Stamp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or("Usage: board_fixture <unused-data-directory>")?;
    let database = directory.join("pomy.db");
    if std::env::args().nth(2).as_deref() == Some("--verify-drag") {
        if !database.is_file() {
            return Err("The preview database does not exist".into());
        }
        let state = Engine::open(database)?.snapshot().state;
        let board = state
            .boards
            .boards
            .iter()
            .find(|b| b.name == "Website launch")
            .ok_or("Preview board missing")?;
        let progress = state
            .boards
            .role_column(board.id, ColumnRole::InProgress)
            .unwrap();
        let titles: Vec<_> = state
            .boards
            .tasks_in(progress)
            .iter()
            .map(|t| t.title.clone())
            .collect();
        if titles
            != [
                "Sketch the onboarding flow",
                "Design the landing page",
                "Draft the project brief",
            ]
        {
            return Err(
                format!("Native drag did not move and reorder the task: {titles:?}").into(),
            );
        }
        if state.boards.tasks.len() != 6 {
            return Err("Dragging changed the number of tasks".into());
        }
        println!("Native card dragging and reordering persisted without duplicating tasks");
        return Ok(());
    }
    if std::env::args().nth(2).as_deref() == Some("--verify-editor") {
        if !database.is_file() {
            return Err("The preview database does not exist".into());
        }
        let state = Engine::open(database)?.snapshot().state;
        let task = state
            .boards
            .tasks
            .values()
            .find(|task| task.title == "Plan the onboarding flow")
            .ok_or("Edited preview task missing")?;
        if task.description != "**First** draft" || task.estimate_minutes != 45 {
            return Err(format!(
                "Native editor did not persist the task fields: title={:?}, description={:?}, estimate={}",
                task.title, task.description, task.estimate_minutes
            )
            .into());
        }
        println!("Native task editor fields persisted");
        return Ok(());
    }
    if std::env::args().nth(2).as_deref() == Some("--verify-composer") {
        if !database.is_file() {
            return Err("The preview database does not exist".into());
        }
        let state = Engine::open(database)?.snapshot().state;
        let named: Vec<_> = state
            .boards
            .boards
            .iter()
            .filter(|board| board.name == "Native board")
            .collect();
        if named.len() != 1
            || named[0]
                .columns
                .iter()
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>()
                != ["Todo", "In Progress", "Done"]
            || [ColumnRole::Todo, ColumnRole::InProgress, ColumnRole::Done]
                .iter()
                .any(|role| state.boards.role_column(named[0].id, *role).is_none())
        {
            return Err(format!(
                "Expected one Native board with three default columns, found {}",
                named.len()
            )
            .into());
        }
        if state.boards.boards.len() != 3 {
            return Err("Creating the board changed the fixture board count".into());
        }
        for name in ["Personal", "Website launch"] {
            if state
                .boards
                .boards
                .iter()
                .filter(|board| board.name == name)
                .count()
                != 1
            {
                return Err(format!("Fixture board {name:?} was lost").into());
            }
        }
        let original_tasks = [
            "Sketch the onboarding flow",
            "Review keyboard and screen-reader accessibility across the new pages",
            "Write the release checklist",
            "Design the landing page",
            "Draft the project brief",
            "Define the project goals",
        ];
        if state.boards.tasks.len() != original_tasks.len()
            || original_tasks
                .iter()
                .any(|title| !state.boards.tasks.values().any(|task| task.title == *title))
        {
            return Err("Creating a board changed the fixture tasks".into());
        }
        println!(
            "Native board composer created one board with its default columns and preserved the fixture data"
        );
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
    engine.dispatch(Command::AddBoard("Personal".into()), now)?;
    engine.dispatch(Command::AddBoard("Website launch".into()), now)?;
    let board = engine.snapshot().state.boards.boards[1].id;
    for (role, title, description, estimate) in [
        (
            ColumnRole::Todo,
            "Sketch the onboarding flow",
            "Map the first five minutes of the experience.",
            25,
        ),
        (
            ColumnRole::Todo,
            "Review keyboard and screen-reader accessibility across the new pages",
            "Check that every control has a clear name and a visible focus state.",
            30,
        ),
        (
            ColumnRole::Todo,
            "Write the release checklist",
            "Keep the launch simple and repeatable.",
            15,
        ),
        (
            ColumnRole::InProgress,
            "Design the landing page",
            "One clear message, with room to breathe.",
            45,
        ),
        (
            ColumnRole::InProgress,
            "Draft the project brief",
            "Bring the goals and scope together in one place.",
            25,
        ),
        (
            ColumnRole::Done,
            "Define the project goals",
            "Agree on what a successful launch looks like.",
            25,
        ),
    ] {
        let column = engine
            .snapshot()
            .state
            .boards
            .role_column(board, role)
            .unwrap();
        engine.dispatch(
            Command::AddTaskToColumn {
                column,
                title: title.into(),
            },
            now,
        )?;
        let task = engine
            .snapshot()
            .state
            .boards
            .tasks
            .values()
            .find(|task| task.title == title)
            .unwrap()
            .id;
        engine.dispatch(
            Command::EditTask {
                id: task,
                title: title.into(),
                description: description.into(),
                estimate,
            },
            now,
        )?;
    }
    Ok(())
}
