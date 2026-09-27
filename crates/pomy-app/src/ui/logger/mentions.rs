use eframe::egui::{self, RichText};
use pomy_core::BoardBook;
use std::ops::Range;

pub(super) struct MentionPicker {
    range: Range<usize>,
    query: String,
    focus: bool,
}

pub(super) struct Pick {
    pub insert: Option<(Range<usize>, String)>,
    pub close: bool,
}

impl MentionPicker {
    pub fn start(&self) -> usize {
        self.range.start
    }
    pub fn new(range: Range<usize>, query: String) -> Self {
        Self {
            range,
            query,
            focus: true,
        }
    }

    pub fn at_cursor(text: &str, cursor: Range<usize>) -> Option<Self> {
        if !cursor.is_empty() {
            return None;
        }
        let prefix: String = text.chars().take(cursor.start).collect();
        let at = prefix.rfind('@')?;
        if prefix[..at]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace())
        {
            return None;
        }
        let query = &prefix[at + 1..];
        if query.contains('\n') || query.chars().count() > 80 {
            return None;
        }
        Some(Self::new(
            prefix[..at].chars().count()..cursor.end,
            query.into(),
        ))
    }

    pub fn show(&mut self, ctx: &egui::Context, boards: &BoardBook) -> Pick {
        let colors = super::BoardColors::new(ctx.global_style().visuals.dark_mode);
        let mut result = Pick {
            insert: None,
            close: false,
        };
        let modal = egui::Modal::new(egui::Id::new("log_task_mention"))
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(12)
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                colors.apply(ui);
                ui.set_width(440.0_f32.min(ctx.content_rect().width() - 80.0));
                ui.heading("Mention a task");
                ui.label(
                    RichText::new("Link this entry to a task, including completed work.")
                        .color(colors.muted),
                );
                let label = ui.label("Mention task search");
                let search = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.query)
                            .desired_width(f32::INFINITY)
                            .hint_text("Search tasks or boards…")
                            .margin(egui::vec2(10.0, 9.0)),
                    )
                    .labelled_by(label.id);
                if std::mem::take(&mut self.focus) {
                    search.request_focus();
                }
                let query = self.query.to_lowercase();
                let mut tasks: Vec<_> = boards
                    .tasks
                    .values()
                    .filter_map(|task| {
                        let board = boards.board(task.board_id)?;
                        format!("{} {}", task.title, board.name)
                            .to_lowercase()
                            .contains(&query)
                            .then_some((task, board))
                    })
                    .collect();
                tasks.sort_by_key(|(task, board)| {
                    (
                        task.title.to_lowercase(),
                        board.name.to_lowercase(),
                        task.id,
                    )
                });
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 240.0).clamp(100.0, 280.0))
                    .show(ui, |ui| {
                        if tasks.is_empty() {
                            ui.label(
                                "No matching tasks. Try another name or create a task in Boards.",
                            );
                        }
                        for (task, board) in tasks {
                            let label = format!(
                                "{} · {}{}",
                                task.title,
                                board.name,
                                if task.archived || board.archived {
                                    " (archived)"
                                } else {
                                    ""
                                }
                            );
                            if ui
                                .add_sized(
                                    [ui.available_width(), 36.0],
                                    egui::Button::new(label).wrap(),
                                )
                                .clicked()
                            {
                                let title = task
                                    .title
                                    .replace('\\', "\\\\")
                                    .replace('[', "\\[")
                                    .replace(']', "\\]")
                                    .replace(['\r', '\n'], " ");
                                result.insert = Some((
                                    self.range.clone(),
                                    format!("[@{title}](pomy://task/{}) ", task.id),
                                ));
                                result.close = true;
                            }
                        }
                    });
                result.close |= ui.button("Cancel mention").clicked();
            });
        result.close |= modal.should_close();
        result
    }
}
