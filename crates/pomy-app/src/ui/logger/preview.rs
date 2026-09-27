use eframe::egui::{self, RichText};
use pomy_core::BoardBook;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use uuid::Uuid;

#[derive(Clone, Default)]
struct Style {
    strong: bool,
    italics: bool,
    strike: bool,
    code: bool,
    heading: Option<u8>,
}
impl Style {
    fn text(&self, value: &str) -> RichText {
        let mut text = RichText::new(value);
        if self.strong {
            text = text.strong();
        }
        if self.italics {
            text = text.italics();
        }
        if self.strike {
            text = text.strikethrough();
        }
        if self.code {
            text = text
                .monospace()
                .background_color(egui::Color32::from_black_alpha(30));
        }
        if let Some(level) = self.heading {
            text = text.size(28.0 - f32::from(level) * 2.0).strong();
        }
        text
    }
}
struct Span {
    text: String,
    style: Style,
    url: Option<String>,
}

fn line(ui: &mut egui::Ui, spans: &mut Vec<Span>, boards: &BoardBook, open: &mut Option<Uuid>) {
    if spans.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for span in spans.drain(..) {
            let text = span.style.text(&span.text);
            match span.url {
                Some(url) if url.starts_with("pomy://task/") => {
                    if let Ok(id) = url[12..].parse::<Uuid>()
                        && let Some(task) = boards.task(id)
                    {
                        if ui
                            .link(format!("@{}", task.title))
                            .on_hover_text("Open task details")
                            .clicked()
                        {
                            *open = Some(id);
                        }
                    } else {
                        ui.weak(format!("{} (task unavailable)", span.text));
                    }
                }
                Some(url) if url.starts_with("https://") || url.starts_with("http://") => {
                    ui.hyperlink_to(text, url);
                }
                _ => {
                    ui.label(text);
                }
            }
        }
    });
}

pub(super) fn show(ui: &mut egui::Ui, markdown: &str, boards: &BoardBook) -> Option<Uuid> {
    let mut open = None;
    let mut style = Style::default();
    let mut spans = Vec::new();
    let mut link: Option<(String, String)> = None;
    let mut lists: Vec<Option<u64>> = Vec::new();
    for event in Parser::new_ext(
        markdown,
        Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH,
    ) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                line(ui, &mut spans, boards, &mut open);
                style.heading = Some(level as u8);
            }
            Event::End(TagEnd::Heading(_)) => {
                line(ui, &mut spans, boards, &mut open);
                style.heading = None;
            }
            Event::Start(Tag::Strong) => style.strong = true,
            Event::End(TagEnd::Strong) => style.strong = false,
            Event::Start(Tag::Emphasis) => style.italics = true,
            Event::End(TagEnd::Emphasis) => style.italics = false,
            Event::Start(Tag::Strikethrough) => style.strike = true,
            Event::End(TagEnd::Strikethrough) => style.strike = false,
            Event::Start(Tag::CodeBlock(_)) => {
                line(ui, &mut spans, boards, &mut open);
                style.code = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                line(ui, &mut spans, boards, &mut open);
                style.code = false;
            }
            Event::Start(Tag::List(start)) => {
                line(ui, &mut spans, boards, &mut open);
                lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                line(ui, &mut spans, boards, &mut open);
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                line(ui, &mut spans, boards, &mut open);
                let bullet = match lists.last_mut() {
                    Some(Some(n)) => {
                        let prefix = format!("{n}. ");
                        *n = n.saturating_add(1);
                        prefix
                    }
                    _ => "• ".into(),
                };
                spans.push(Span {
                    text: bullet,
                    style: style.clone(),
                    url: None,
                });
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item) | Event::HardBreak => {
                line(ui, &mut spans, boards, &mut open)
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                link = Some((dest_url.to_string(), String::new()))
            }
            Event::End(TagEnd::Link) => {
                if let Some((url, text)) = link.take() {
                    spans.push(Span {
                        text,
                        style: style.clone(),
                        url: Some(url),
                    });
                }
            }
            Event::Code(text) => {
                if let Some((_, label)) = &mut link {
                    label.push_str(&text);
                } else {
                    spans.push(Span {
                        text: text.to_string(),
                        style: Style {
                            code: true,
                            ..style.clone()
                        },
                        url: None,
                    });
                }
            }
            Event::Text(text) => {
                if let Some((_, label)) = &mut link {
                    label.push_str(&text);
                } else {
                    spans.push(Span {
                        text: text.to_string(),
                        style: style.clone(),
                        url: None,
                    });
                }
            }
            Event::SoftBreak => spans.push(Span {
                text: " ".into(),
                style: style.clone(),
                url: None,
            }),
            Event::TaskListMarker(checked) => spans.push(Span {
                text: if checked { "☑ " } else { "☐ " }.into(),
                style: style.clone(),
                url: None,
            }),
            Event::Rule => {
                line(ui, &mut spans, boards, &mut open);
                ui.separator();
            }
            _ => {}
        }
    }
    line(ui, &mut spans, boards, &mut open);
    open
}
