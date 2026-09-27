use eframe::egui;

/// Copy the text as written, including Markdown, whitespace, and task links.
pub(super) fn copy_button(ui: &mut egui::Ui, label: &str, text: &str) -> egui::Response {
    let id = ui.make_persistent_id(("copy_feedback", label));
    let content = egui::Id::new(text);
    let now = ui.input(|input| input.time);
    let copied_until = ui.data(|data| {
        data.get_temp::<(egui::Id, f64)>(id)
            .filter(|(previous, until)| *previous == content && now < *until)
            .map(|(_, until)| until)
    });
    let response = ui.add_enabled(
        !text.is_empty(),
        egui::Button::new(if copied_until.is_some() {
            "Copied"
        } else {
            label
        })
        .min_size(egui::vec2(86.0, 32.0)),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label)
    });
    if response.clicked() {
        ui.ctx().copy_text(text.to_owned());
        ui.data_mut(|data| data.insert_temp(id, (content, now + 2.0)));
        ui.ctx().request_repaint();
    }
    if let Some(until) = copied_until {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(until - now));
    }
    response.on_hover_text("Copy the full text, including Markdown, to the clipboard")
}
