use super::{Page, UiState};
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, WidgetInfo,
    WidgetType, pos2, vec2,
};

struct Palette {
    surface: Color32,
    border: Color32,
    selected: Color32,
    hover: Color32,
    text: Color32,
    muted: Color32,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                surface: Color32::from_rgb(32, 34, 38),
                border: Color32::from_rgb(49, 52, 57),
                selected: Color32::from_rgb(49, 52, 58),
                hover: Color32::from_rgb(41, 44, 49),
                text: Color32::from_rgb(237, 239, 243),
                muted: Color32::from_rgb(155, 161, 173),
            }
        } else {
            Self {
                surface: Color32::WHITE,
                border: Color32::from_rgb(233, 235, 239),
                selected: Color32::from_rgb(240, 241, 244),
                hover: Color32::from_rgb(247, 248, 250),
                text: Color32::from_rgb(38, 42, 49),
                muted: Color32::from_rgb(113, 119, 131),
            }
        }
    }
}

impl UiState {
    pub(super) fn navigation(&mut self, ui: &mut egui::Ui, background: Color32) {
        let collapsed = self.navigation_collapsed;
        let palette = Palette::new(ui.visuals().dark_mode);
        egui::Panel::left("navigation")
            .exact_size(if collapsed { 92.0 } else { 232.0 })
            .resizable(false)
            .frame(egui::Frame::new().fill(background).inner_margin(12))
            .show(ui, |ui| {
                let card = egui::Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(12)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 3],
                        blur: 12,
                        spread: 0,
                        color: Color32::from_black_alpha(10),
                    })
                    .inner_margin(if collapsed { 8 } else { 12 })
                    .show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        ui.spacing_mut().item_spacing.y = 5.0;
                        let (header, _) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
                        let logo = Rect::from_min_size(
                            pos2(
                                if collapsed {
                                    header.center().x - 16.0
                                } else {
                                    header.left() + 5.0
                                },
                                header.top() + 8.0,
                            ),
                            vec2(32.0, 32.0),
                        );
                        ui.painter()
                            .rect_filled(logo, 10, Color32::from_rgb(42, 45, 50));
                        Icon::Timer.paint(ui, logo.center(), Color32::WHITE);
                        if !collapsed {
                            ui.painter().text(
                                pos2(logo.right() + 10.0, logo.center().y),
                                Align2::LEFT_CENTER,
                                "pomy",
                                FontId::proportional(20.0),
                                palette.text,
                            );
                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new("WORKSPACE")
                                    .size(10.0)
                                    .color(palette.muted),
                            );
                            ui.add_space(8.0);
                        }
                        for (page, label, icon) in [
                            (Page::Timer, "Timer", Icon::Timer),
                            (Page::Boards, "Boards", Icon::Boards),
                            (Page::History, "History", Icon::History),
                            (Page::Settings, "Settings", Icon::Settings),
                        ] {
                            if page == Page::Settings {
                                ui.add_space(10.0);
                                let (line, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 1.0),
                                    Sense::hover(),
                                );
                                ui.painter().hline(
                                    line.x_range(),
                                    line.top(),
                                    Stroke::new(1.0, palette.border),
                                );
                                ui.add_space(10.0);
                            }
                            if navigation_item(
                                ui,
                                label,
                                icon,
                                self.page == page,
                                collapsed,
                                &palette,
                            )
                            .clicked()
                            {
                                self.page = page;
                                self.preferences = None;
                                self.schedule = None;
                            }
                        }
                    });
                // Keep the toggle inside the panel while letting it overlap the card edge.
                let toggle = Rect::from_center_size(
                    pos2(
                        card.response.rect.right() - 4.0,
                        card.response.rect.top() + 32.0,
                    ),
                    vec2(22.0, 22.0),
                );
                let label = if collapsed {
                    "Expand sidebar"
                } else {
                    "Collapse sidebar"
                };
                let response =
                    ui.interact(toggle, ui.id().with("collapse_navigation"), Sense::click());
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
                ui.painter()
                    .circle_filled(toggle.center(), 11.0, palette.surface);
                ui.painter().circle_stroke(
                    toggle.center(),
                    11.0,
                    Stroke::new(
                        1.0,
                        if response.hovered() || response.has_focus() {
                            palette.muted
                        } else {
                            palette.border
                        },
                    ),
                );
                let direction = if collapsed { 1.0 } else { -1.0 };
                let c = toggle.center();
                ui.painter().add(egui::Shape::line(
                    vec![
                        c + vec2(-direction * 2.0, -3.5),
                        c + vec2(direction * 2.0, 0.0),
                        c + vec2(-direction * 2.0, 3.5),
                    ],
                    Stroke::new(1.5, palette.muted),
                ));
                if response.on_hover_text(label).clicked() {
                    self.navigation_collapsed = !collapsed;
                }
            });
    }
}

fn navigation_item(
    ui: &mut egui::Ui,
    label: &str,
    icon: Icon,
    selected: bool,
    collapsed: bool,
    palette: &Palette,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, label));
    let fill = if selected {
        palette.selected
    } else if response.hovered() {
        palette.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 7, fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(0.5),
            7,
            Stroke::new(1.5, palette.muted),
            StrokeKind::Inside,
        );
    }
    let color = if selected {
        palette.text
    } else {
        palette.muted
    };
    let center = pos2(
        if collapsed {
            rect.center().x
        } else {
            rect.left() + 18.0
        },
        rect.center().y,
    );
    icon.paint(ui, center, color);
    if !collapsed {
        ui.painter().text(
            pos2(rect.left() + 38.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            color,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

#[derive(Clone, Copy)]
enum Icon {
    Timer,
    Boards,
    History,
    Settings,
}

impl Icon {
    fn paint(self, ui: &egui::Ui, center: Pos2, color: Color32) {
        let painter = ui.painter();
        let stroke = Stroke::new(1.5, color);
        let point = |x, y| center + vec2(x, y);
        match self {
            Self::Timer => {
                painter.circle_stroke(center, 7.0, stroke);
                painter.line_segment([point(0.0, -4.0), center], stroke);
                painter.line_segment([center, point(3.0, 2.0)], stroke);
            }
            Self::Boards => {
                painter.rect_stroke(
                    Rect::from_center_size(center, vec2(16.0, 14.0)),
                    3,
                    stroke,
                    StrokeKind::Inside,
                );
                painter.line_segment([point(-2.5, -5.0), point(-2.5, 5.0)], stroke);
                painter.line_segment([point(3.0, -5.0), point(3.0, 5.0)], stroke);
            }
            Self::History => {
                painter.rect_stroke(
                    Rect::from_center_size(center, vec2(15.0, 14.0)),
                    3,
                    stroke,
                    StrokeKind::Inside,
                );
                for (x, height) in [(-4.0, 3.0), (0.0, 7.0), (4.0, 5.0)] {
                    painter.line_segment([point(x, 4.0), point(x, 4.0 - height)], stroke);
                }
            }
            Self::Settings => {
                for (y, knob) in [(-5.0, -2.0), (0.0, 3.0), (5.0, -1.0)] {
                    painter.line_segment([point(-7.0, y), point(7.0, y)], stroke);
                    painter.circle_filled(point(knob, y), 2.5, color);
                }
            }
        }
    }
}
