use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnRole {
    Todo,
    InProgress,
    Done,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Column {
    pub id: Uuid,
    pub name: String,
    pub role: ColumnRole,
    pub task_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Board {
    pub id: Uuid,
    pub name: String,
    pub columns: Vec<Column>,
    pub archived: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: Uuid,
    pub board_id: Uuid,
    pub column_id: Uuid,
    pub title: String,
    pub description: String,
    pub estimate_minutes: u32,
    pub archived: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BoardBook {
    pub boards: Vec<Board>,
    pub tasks: BTreeMap<Uuid, Task>,
}

impl BoardBook {
    pub fn edit_task(
        &mut self,
        id: Uuid,
        title: &str,
        description: &str,
        estimate_minutes: u32,
    ) -> Result<(), String> {
        let title = nonempty(title)?;
        let task = self.tasks.get_mut(&id).ok_or("Task is unavailable")?;
        task.title = title;
        task.description = description.into();
        task.estimate_minutes = estimate_minutes;
        Ok(())
    }
    pub fn search(&self, query: &str) -> Vec<&Task> {
        let query = query.to_lowercase();
        self.tasks
            .values()
            .filter(|t| {
                !t.archived
                    && self.board(t.board_id).is_some_and(|b| !b.archived)
                    && format!("{} {}", t.title, t.description)
                        .to_lowercase()
                        .contains(&query)
            })
            .collect()
    }
    pub fn add_column(&mut self, board_id: Uuid, name: &str) -> Result<Uuid, String> {
        let name = nonempty(name)?;
        let board = self
            .boards
            .iter_mut()
            .find(|b| b.id == board_id && !b.archived)
            .ok_or("Board is unavailable")?;
        let id = Uuid::new_v4();
        board.columns.push(Column {
            id,
            name,
            role: ColumnRole::Custom,
            task_ids: Vec::new(),
        });
        Ok(id)
    }
    pub fn rename_column(&mut self, id: Uuid, name: &str) -> Result<(), String> {
        let name = nonempty(name)?;
        self.boards
            .iter_mut()
            .flat_map(|b| &mut b.columns)
            .find(|c| c.id == id)
            .ok_or("Column is unavailable")?
            .name = name;
        Ok(())
    }
    pub fn reorder_column(
        &mut self,
        board_id: Uuid,
        id: Uuid,
        position: usize,
    ) -> Result<(), String> {
        let board = self
            .boards
            .iter_mut()
            .find(|b| b.id == board_id)
            .ok_or("Board is unavailable")?;
        let old = board
            .columns
            .iter()
            .position(|c| c.id == id)
            .ok_or("Column is unavailable")?;
        let column = board.columns.remove(old);
        board
            .columns
            .insert(position.min(board.columns.len()), column);
        Ok(())
    }
    pub fn remove_column(&mut self, id: Uuid) -> Result<(), String> {
        let board = self
            .boards
            .iter_mut()
            .find(|b| b.columns.iter().any(|c| c.id == id))
            .ok_or("Column is unavailable")?;
        let column = board
            .columns
            .iter()
            .find(|c| c.id == id)
            .ok_or("Column is unavailable")?;
        if column.role != ColumnRole::Custom {
            return Err("Required columns cannot be removed".into());
        }
        if !column.task_ids.is_empty() {
            return Err("Move the tasks before removing this column".into());
        }
        board.columns.retain(|c| c.id != id);
        Ok(())
    }
    pub fn archive_task(&mut self, id: Uuid, archived: bool) -> Result<(), String> {
        self.tasks
            .get_mut(&id)
            .ok_or("Task is unavailable")?
            .archived = archived;
        Ok(())
    }
    pub fn archive_board(&mut self, id: Uuid, archived: bool) -> Result<(), String> {
        self.boards
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or("Board is unavailable")?
            .archived = archived;
        Ok(())
    }
    pub fn add_board(&mut self, name: &str) -> Result<Uuid, String> {
        let name = nonempty(name)?;
        let id = Uuid::new_v4();
        let columns = [
            ("Todo", ColumnRole::Todo),
            ("In Progress", ColumnRole::InProgress),
            ("Done", ColumnRole::Done),
        ]
        .into_iter()
        .map(|(name, role)| Column {
            id: Uuid::new_v4(),
            name: name.into(),
            role,
            task_ids: Vec::new(),
        })
        .collect();
        self.boards.push(Board {
            id,
            name,
            columns,
            archived: false,
        });
        Ok(id)
    }
    pub fn board(&self, id: Uuid) -> Option<&Board> {
        self.boards.iter().find(|b| b.id == id)
    }
    pub fn task(&self, id: Uuid) -> Option<&Task> {
        self.tasks.get(&id)
    }
    pub fn role_column(&self, board: Uuid, role: ColumnRole) -> Option<Uuid> {
        self.board(board)?
            .columns
            .iter()
            .find(|c| c.role == role)
            .map(|c| c.id)
    }
    pub fn add_task(&mut self, board_id: Uuid, title: &str) -> Result<Uuid, String> {
        let title = nonempty(title)?;
        let board = self
            .boards
            .iter_mut()
            .find(|b| b.id == board_id && !b.archived)
            .ok_or("Board is unavailable")?;
        let column = board
            .columns
            .iter_mut()
            .find(|c| c.role == ColumnRole::Todo)
            .ok_or("Todo column is missing")?;
        let id = Uuid::new_v4();
        self.tasks.insert(
            id,
            Task {
                id,
                board_id,
                column_id: column.id,
                title,
                description: String::new(),
                estimate_minutes: 25,
                archived: false,
            },
        );
        column.task_ids.push(id);
        Ok(id)
    }
    pub fn tasks_in(&self, column_id: Uuid) -> Vec<&Task> {
        self.boards
            .iter()
            .flat_map(|b| &b.columns)
            .find(|c| c.id == column_id)
            .map(|c| {
                c.task_ids
                    .iter()
                    .filter_map(|id| self.tasks.get(id))
                    .filter(|t| !t.archived)
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn move_task(
        &mut self,
        task_id: Uuid,
        column_id: Uuid,
        position: usize,
    ) -> Result<(), String> {
        let board_id = self
            .boards
            .iter()
            .find(|b| !b.archived && b.columns.iter().any(|c| c.id == column_id))
            .ok_or("Destination column is unavailable")?
            .id;
        let task = self
            .tasks
            .get_mut(&task_id)
            .filter(|t| !t.archived)
            .ok_or("Task is unavailable")?;
        for c in self.boards.iter_mut().flat_map(|b| &mut b.columns) {
            c.task_ids.retain(|id| *id != task_id);
        }
        let column = self
            .boards
            .iter_mut()
            .flat_map(|b| &mut b.columns)
            .find(|c| c.id == column_id)
            .ok_or("Column is unavailable")?;
        column
            .task_ids
            .insert(position.min(column.task_ids.len()), task_id);
        task.board_id = board_id;
        task.column_id = column_id;
        Ok(())
    }
}

fn nonempty(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        Err("A name is required".into())
    } else {
        Ok(value.into())
    }
}
