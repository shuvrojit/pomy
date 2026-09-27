use chrono::{Datelike, NaiveDate};
use eframe::egui::{self, RichText};

pub(super) fn show(
    ui: &mut egui::Ui,
    month: &mut NaiveDate,
    selected: NaiveDate,
    has_log: impl Fn(NaiveDate) -> bool,
) -> Option<NaiveDate> {
    let mut picked = None;
    ui.set_width(276.0);
    ui.horizontal(|ui| {
        if ui.small_button("Previous month").clicked()
            && let Some(previous) = month.pred_opt().filter(|d| d.year() >= 1)
        {
            *month = previous.with_day(1).unwrap();
        }
        if ui.small_button("Next month").clicked()
            && let Some(next) = month
                .checked_add_months(chrono::Months::new(1))
                .filter(|d| d.year() <= 9999)
        {
            *month = next;
        }
    });
    ui.label(RichText::new(month.format("%B %Y").to_string()).strong());
    egui::Grid::new("log_calendar_days")
        .spacing(egui::vec2(5.0, 5.0))
        .show(ui, |ui| {
            for day in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                ui.label(RichText::new(day).small().weak());
            }
            ui.end_row();
            let offset = month.weekday().num_days_from_monday();
            for cell in 0..42_u32 {
                let date = cell.checked_sub(offset).and_then(|n| month.with_day(n + 1));
                if let Some(date) = date {
                    let label = format!("{}{}", date.day(), if has_log(date) { "•" } else { "" });
                    let button = egui::Button::new(label)
                        .selected(date == selected)
                        .min_size(egui::vec2(34.0, 29.0));
                    let response = ui.add(button);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            true,
                            date == selected,
                            date.to_string(),
                        )
                    });
                    if response.clicked() {
                        picked = Some(date);
                    }
                } else {
                    ui.allocate_space(egui::vec2(34.0, 29.0));
                }
                if cell % 7 == 6 {
                    ui.end_row();
                }
            }
        });
    ui.label(RichText::new("• Days with logs").small().weak());
    picked
}
