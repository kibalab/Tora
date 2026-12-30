use super::*;
use crate::window::{feedback, focus_ring, motion};
use egui::{vec2, Align2, Rect};
use prose::mix;

/// Highlight.js has already classified the tokens at compile time. Record
/// offsets into one exact copy buffer, including whitespace and blank lines.
pub(super) struct Snippet {
    single: bool,
    lines: usize,
    highlights: Vec<std::ops::RangeInclusive<usize>>,
    pub(super) label: String,
    pub(super) source: String,
    tokens: Vec<(std::ops::Range<usize>, Tone)>,
}
#[derive(Copy, Clone)]
enum Tone {
    Plain,
    Keyword,
    Value,
    String,
    Comment,
    Function,
}
impl Snippet {
    pub(super) fn parse(pre: ElementRef<'_>) -> Self {
        let mut label = attr(pre, "data-title");
        if label.is_empty() {
            label = attr(pre, "data-lang")
        }
        let mut code = Self {
            label,
            single: attr(pre, "data-title").is_empty(),
            lines: 0,
            highlights: attr(pre, "data-lines")
                .split(',')
                .filter_map(|s| {
                    let (first, last) = s.split_once('-').unwrap_or((s, s));
                    Some(first.parse().ok()?..=last.parse().ok()?)
                })
                .collect(),
            source: String::new(),
            tokens: Vec::new(),
        };
        for node in pre.descendants() {
            let Some(text) = node.value().as_text() else {
                continue;
            };
            let tone = node
                .ancestors()
                .map_while(|n| ElementRef::wrap(n).filter(|e| *e != pre))
                .filter_map(|e| e.attr("class"))
                .flat_map(str::split_ascii_whitespace)
                .find_map(|class| {
                    Some(match class {
                        "hljs-keyword" | "hljs-selector-tag" | "hljs-built_in" | "hljs-name"
                        | "hljs-literal" => Tone::Keyword,
                        "hljs-title" | "hljs-attribute" | "hljs-number" | "hljs-section"
                        | "hljs-meta" => Tone::Function,
                        "hljs-string" | "hljs-regexp" | "hljs-addition" => Tone::String,
                        "hljs-attr" | "hljs-symbol" | "hljs-selector-class" | "hljs-deletion" => {
                            Tone::Value
                        }
                        "hljs-comment" | "hljs-quote" => Tone::Comment,
                        _ => return None,
                    })
                })
                .unwrap_or(Tone::Plain);
            let start = code.source.len();
            code.source.push_str(text);
            code.tokens.push((start..code.source.len(), tone));
        }
        code.lines = code.source.lines().count();
        code.single &= code.lines <= 1;
        code
    }
    pub(super) fn layout(&self, v: &egui::Visuals, size: f32, theme: &Theme) -> LayoutJob {
        let mut job = LayoutJob::default();
        for (range, tone) in &self.tokens {
            let color = match (tone, v.dark_mode) {
                (Tone::Keyword, true) => Color32::from_rgb(213, 173, 255),
                (Tone::Keyword, false) => Color32::from_rgb(128, 65, 189),
                (Tone::String, true) => Color32::from_rgb(136, 225, 201),
                (Tone::String, false) => Color32::from_rgb(5, 104, 78),
                (Tone::Value, true) => Color32::from_rgb(255, 164, 147),
                (Tone::Value, false) => Color32::from_rgb(164, 53, 33),
                (Tone::Comment, _) => theme.sub,
                (Tone::Function, true) => Color32::from_rgb(145, 189, 255),
                (Tone::Function, false) => Color32::from_rgb(24, 84, 179),
                (Tone::Plain, _) => theme.ink,
            };
            job.append(
                &self.source[range.clone()],
                0.,
                TextFormat {
                    font_id: FontId::monospace(size),
                    background: if theme.selected {
                        v.selection.bg_fill
                    } else {
                        Color32::TRANSPARENT
                    },
                    line_height: Some(size * 1.85),
                    color,
                    ..Default::default()
                },
            );
        }
        job
    }
}

#[derive(Clone)]
struct Options {
    wrap: bool,
    numbers: bool,
    folded: bool,
    expanded: bool,
    copy_until: f64,
}
impl View<'_> {
    pub(super) fn code(&mut self, ui: &mut Ui, code: &Snippet) {
        self.record(&code.source);
        let t = &self.theme;
        let count = code.lines;
        let id = ui.id().with("code");
        let mut options = ui.data(|d| d.get_temp::<Options>(id)).unwrap_or(Options {
            wrap: true,
            numbers: false,
            folded: count > 22,
            expanded: false,
            copy_until: 0.,
        });
        let width = ui.available_width();
        let pad = if t.compact { 12. } else { 16. };
        let size = if t.compact { 12. } else { 13. };
        let stroke = Stroke::new(1_f32, t.line);
        let label =
            |ko: &'static str, en: &'static str, ja: &'static str| match self.choices.lang.as_str()
            {
                "en" => en,
                "ja" => ja,
                _ => ko,
            };
        let start = ui.next_widget_position();
        let head_h = if code.single { 0. } else { 40. };
        let bg = ui.painter().add(egui::Shape::Noop);
        let head = Rect::from_min_size(start + vec2(1., 1.), vec2(width - 2., head_h));
        let painter = ui.painter().clone();
        if !code.single {
            let corners = egui::CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            };
            painter.rect_filled(head, corners, mix(t.soft, t.line, 0.86));
            painter.hline(head.x_range(), head.bottom() - 0.5, stroke);
        }
        let mut right = head.right() - if t.compact { 5. } else { 8. };
        let mut button = |key: &str, text: &str, strong: bool, icon: bool| {
            let font = t.font(13., strong);
            let galley = painter.layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
            let w = (galley.size().x + 14. + if icon { 22. } else { 0. }).max(32.);
            let hit_rect =
                Rect::from_min_size(egui::pos2(right - w, head.top() + 4.), vec2(w, 32.));
            right -= w + 2.;
            let hit = ui
                .interact(hit_rect, id.with(key), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let (hover, press) = feedback(&hit);
            let active = motion(ui.ctx(), hit.id.with("active"), strong, 0.13);
            let color = t.sub.lerp_to_gamma(t.tone, hover.max(active));
            if key == "wrap" && active > 0. {
                painter.rect_filled(hit_rect, 5, t.tint().gamma_multiply(active));
            }
            if hover.max(press) > 0. {
                painter.rect_filled(
                    hit_rect.shrink(press),
                    5,
                    t.bg.gamma_multiply(hover.max(press)),
                );
            }
            focus_ring(ui, &hit, t.tone);
            if icon {
                let p = hit_rect.left_center() + vec2(7., -7.);
                let outline = Stroke::new(1.15_f32, color);
                painter.rect_stroke(
                    Rect::from_min_size(p + vec2(5., 4.), vec2(8.5, 8.5)),
                    1,
                    outline,
                    egui::StrokeKind::Inside,
                );
                painter.add(egui::Shape::line(
                    [
                        vec2(2.5, 10.),
                        vec2(1.5, 10.),
                        vec2(1.5, 1.),
                        vec2(10.5, 1.),
                        vec2(10.5, 2.),
                    ]
                    .map(|v| p + v)
                    .to_vec(),
                    outline,
                ));
            }
            if key == "more" {
                for x in [-4., 0., 4.] {
                    painter.circle_filled(hit_rect.center() + vec2(x, 0.), 1.25, color);
                }
            } else {
                painter.galley(
                    hit_rect.right_center() - vec2(galley.size().x + 7., galley.size().y / 2.),
                    galley,
                    color,
                );
            }
            hit
        };
        let now = ui.input(|i| i.time);
        let copied = now < options.copy_until;
        if button(
            "copy",
            if copied {
                label("복사됨", "Copied", "コピー済み")
            } else {
                label("복사", "Copy", "コピー")
            },
            copied,
            true,
        )
        .clicked()
        {
            ui.ctx().copy_text(code.source.clone());
            options.copy_until = now + 1.5;
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(1550));
        }
        if count > 1 {
            let menu = button("more", "", false, false);
            if button(
                "wrap",
                label("줄 바꿈", "Wrap", "折り返し"),
                options.wrap,
                false,
            )
            .clicked()
            {
                options.wrap = !options.wrap;
            }
            self.needs_frame |= egui::Popup::menu(&menu)
                .show(|ui| {
                    ui.checkbox(
                        &mut options.numbers,
                        label("줄 번호", "Line numbers", "行番号"),
                    );
                    if count > 12 {
                        ui.checkbox(
                            &mut options.folded,
                            label("코드 접기", "Collapse code", "コードを折りたたむ"),
                        );
                    }
                    if ui
                        .button(label("코드 크게 보기", "Expand code", "コードを拡大"))
                        .clicked()
                    {
                        options.expanded = true;
                        ui.close();
                    }
                })
                .is_some();
        }
        if !code.single {
            let title = Rect::from_min_max(
                head.min + vec2(pad - 2., 0.),
                egui::pos2(right - 4., head.bottom()),
            );
            if title.width() > 1. {
                let mut job =
                    LayoutJob::simple_singleline(code.label.clone(), t.font(13., true), t.ink);
                job.wrap = egui::text::TextWrapping::truncate_at_width(title.width());
                let galley = ui.fonts(|f| f.layout_job(job));
                painter.galley(
                    title.left_center() - vec2(0., galley.size().y * 0.5),
                    galley,
                    t.ink,
                );
            }
        }
        let source_width = if code.single {
            right - start.x
        } else {
            width - 2.
        };
        let gutter = if options.numbers {
            (count.to_string().len() + 2) as f32 * size * 0.55
        } else {
            0.
        };
        let inset = 12.;
        let mut job = code.layout(ui.visuals(), size, t);
        if options.wrap {
            job.wrap.max_width = (source_width - 2. * pad - gutter).max(16.);
        }
        let galley = ui.fonts(|f| f.layout_job(job));
        let source_h = (galley.rows.len().max(1) as f32) * size * 1.85;
        let full = source_h + 2. * inset;
        let folded = if count > 12 {
            motion(ui.ctx(), id.with("folded"), options.folded, 0.18)
        } else {
            0.
        };
        let visible = egui::lerp(full..=full.min(256.), folded);
        self.needs_frame |= folded > 0. && folded < 1.;
        let rect = Rect::from_min_size(head.left_bottom(), vec2(source_width, visible));
        let mut body = ui.new_child(egui::UiBuilder::new().id_salt("source").max_rect(rect));
        body.shrink_clip_rect(rect);
        let draw = |ui: &mut Ui| {
            ui.add_space(inset);
            let origin = ui.next_widget_position();
            let mut line = 1;
            let mut first = true;
            if options.numbers || !code.highlights.is_empty() {
                for row in &galley.rows {
                    let p = origin + vec2(0., row.pos.y);
                    if p.y > ui.clip_rect().bottom() {
                        break;
                    }
                    let on_screen = p.y + row.size.y >= ui.clip_rect().top();
                    if on_screen && code.highlights.iter().any(|r| r.contains(&line)) {
                        let strip = Rect::from_min_size(p, vec2(source_width, row.size.y));
                        ui.painter().rect_filled(strip, 0, t.tint());
                    }
                    if on_screen && first && options.numbers {
                        ui.painter().text(
                            p + vec2(pad + gutter - size * 1.1, row.size.y / 2.),
                            Align2::RIGHT_CENTER,
                            line,
                            FontId::monospace(size),
                            t.sub,
                        );
                    }
                    first = row.ends_with_newline;
                    if first {
                        line += 1
                    }
                }
            }
            Frame::new()
                .inner_margin(egui::Margin {
                    left: (pad + gutter) as i8,
                    right: pad as i8,
                    ..Default::default()
                })
                .show(ui, |ui| {
                    prose::label(ui, galley.clone(), size * 0.425, source_h);
                });
        };
        if options.wrap {
            draw(&mut body)
        } else {
            ScrollArea::horizontal().show(&mut body, draw);
        }
        let extra = if count > 12 { 38.5 } else { 0. };
        let (_, frame) = ui.allocate_space(vec2(width, visible + head_h + 2. + extra));
        painter.set(
            bg,
            egui::Shape::rect_filled(frame, 9, mix(t.soft, t.bg, 0.72)),
        );
        painter.rect_stroke(frame, 9, stroke, egui::StrokeKind::Inside);
        if extra > 0. {
            let footer = Rect::from_min_max(frame.left_bottom() - vec2(0., extra), frame.max);
            let hit = ui
                .interact(footer, id.with("fold"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            painter.hline(frame.x_range(), footer.top(), stroke);
            let text = if options.folded {
                label("코드 전체 보기", "Show all lines", "すべての行を表示")
            } else {
                label("코드 접기", "Collapse code", "コードを折りたたむ")
            };
            let (hover, press) = feedback(&hit);
            let color = t.sub.lerp_to_gamma(t.tone, hover.max(press));
            let caption = painter.text(
                footer.center() - vec2(10., 0.),
                Align2::CENTER_CENTER,
                text,
                t.font(13., false),
                color,
            );
            let center = caption.right_center() + vec2(13., 0.);
            let dy = 4. * folded - 2.;
            painter.add(egui::Shape::line(
                [vec2(-4., -dy), vec2(0., dy), vec2(4., -dy)]
                    .map(|v| center + v)
                    .to_vec(),
                Stroke::new(1.3_f32, color),
            ));
            if hit.clicked() {
                self.needs_frame = true;
                options.folded = !options.folded;
                ui.ctx().request_repaint();
            }
        }
        if options.expanded {
            self.needs_frame = true;
            egui::Window::new(&code.label)
                .id(id.with("expanded"))
                .open(&mut options.expanded)
                .default_width(720.)
                .show(ui.ctx(), |ui| {
                    ScrollArea::both().show(ui, |ui| {
                        ui.add(
                            Label::new(code.layout(ui.visuals(), 16., t))
                                .extend()
                                .selectable(true),
                        );
                    });
                });
        }
        ui.data_mut(|d| d.insert_temp(id, options));
    }
}
