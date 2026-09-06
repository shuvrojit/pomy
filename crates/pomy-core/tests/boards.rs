use pomy_core::{BoardBook, ColumnRole};

#[test]
fn tasks_move_between_board_columns_in_user_selected_order() {
    let mut book = BoardBook::default();
    let board = book.add_board("Rust rebuild").unwrap();
    let active = book.role_column(board, ColumnRole::InProgress).unwrap();
    let a = book.add_task(board, "Timer").unwrap();
    let b = book.add_task(board, "Storage").unwrap();
    book.move_task(a, active, 0).unwrap();
    book.move_task(b, active, 0).unwrap();
    let titles: Vec<_> = book
        .tasks_in(active)
        .iter()
        .map(|t| t.title.as_str())
        .collect();
    assert_eq!(titles, ["Storage", "Timer"]);
    assert_eq!(book.task(a).unwrap().board_id, board);
}

#[test]
fn editing_and_archiving_preserve_task_identity_and_required_columns() {
    let mut book = BoardBook::default();
    let board = book.add_board("Build").unwrap();
    let task = book.add_task(board, "Draft").unwrap();
    book.edit_task(task, "Timer design", "**Reliable** recovery", 50)
        .unwrap();
    assert_eq!(book.search("timer").len(), 1);
    let custom = book.add_column(board, "Review").unwrap();
    book.rename_column(custom, "In review").unwrap();
    book.reorder_column(board, custom, 1).unwrap();
    book.remove_column(custom).unwrap();
    let active = book.role_column(board, ColumnRole::InProgress).unwrap();
    assert!(book.remove_column(active).is_err());
    book.archive_task(task, true).unwrap();
    assert!(book.search("timer").is_empty());
    assert_eq!(
        (
            book.task(task).unwrap().estimate_minutes,
            book.task(task).unwrap().description.as_str()
        ),
        (50, "**Reliable** recovery")
    );
    book.archive_board(board, true).unwrap();
    assert!(book.add_task(board, "Hidden").is_err());
}
