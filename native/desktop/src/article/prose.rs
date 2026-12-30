use super::*;
use crate::window::feedback;
use egui::{vec2, Align, FontFamily, Rect, UiBuilder};

pub(super) struct Theme {
    pub ink: Color32,
    pub sub: Color32,
    pub line: Color32,
    pub soft: Color32,
    pub tone: Color32,
    pub bg: Color32,
    pub selected: bool,
    pub compact: bool,
    pub viewport: f32,
    bold: bool,
}
pub(super) fn mix(a: Color32, b: Color32, ratio: f32) -> Color32 {
    let blend = |x: u8, y: u8| ((x as f32) * ratio + (y as f32) * (1. - ratio)).round() as u8;
    Color32::from_rgb(
        blend(a.r(), b.r()),
        blend(a.g(), b.g()),
        blend(a.b(), b.b()),
    )
}
impl Theme {
    pub fn new(ui: &Ui, editor: bool, selected: bool) -> Self {
        // Iframe media queries use the preview pane, not the outer app.
        let viewport = if editor {
            // The pane clips the document to its own viewport before the
            // centered content width and gutters are applied.
            ui.clip_rect().width()
        } else {
            ui.ctx().screen_rect().width()
        };
        let dark = ui.visuals().dark_mode;
        let css = |light: [u8; 3], night: [u8; 3]| {
            let [r, g, b] = if dark { night } else { light };
            Color32::from_rgb(r, g, b)
        };
        Self {
            ink: css([24, 25, 28], [236, 240, 246]),
            sub: css([95, 98, 107], [171, 182, 200]),
            line: css([231, 232, 235], [48, 53, 65]),
            soft: css([246, 247, 249], [27, 31, 40]),
            tone: if editor {
                css([32, 89, 186], [164, 193, 246])
            } else {
                ui.visuals().hyperlink_color
            },
            bg: css([255, 255, 255], [17, 20, 26]),
            selected,
            compact: viewport <= 780.,
            viewport,
            bold: ui.fonts(|f| f.families().contains(&FontFamily::Name("bold".into()))),
        }
    }
    pub fn tint(&self) -> Color32 {
        mix(self.tone, self.bg, 0.08)
    }
    pub fn font(&self, size: f32, strong: bool) -> FontId {
        // epaint converts logical em size to each fallback font’s ascent
        // and descent. Pass CSS pixels directly, including for CJK fallback.
        let family = if strong && self.bold {
            FontFamily::Name("bold".into())
        } else {
            FontFamily::Proportional
        };
        FontId::new(size, family)
    }
    fn metrics(&self, level: u8) -> (f32, f32, f32) {
        let (size, height, letter) = match level {
            1 => ((self.viewport * 0.03).clamp(30., 40.), 1.32, -0.04),
            2 => (if self.compact { 21. } else { 23. }, 1.45, -0.04),
            3 => (if self.compact { 18. } else { 18.88 }, 1.45, -0.035),
            4 => (16.64, 1.45, -0.035),
            5 => (if self.compact { 15. } else { 16. }, 1.7, -0.018), // page description
            6 => (14.56, 1.65, -0.012),                               // table
            _ => (15., 1.78, -0.012),
        };
        (size, height * size, letter * size)
    }
}

pub(super) fn label(
    ui: &mut Ui,
    galley: Arc<egui::Galley>,
    dy: f32,
    height: f32,
) -> egui::Response {
    // Line boxes include leading above and below the glyphs. Keep fractional
    // vertical space between paragraphs instead of rounding every line.
    let size = galley.size();
    let (_, bounds) = ui.allocate_space(vec2(size.x, height));
    let rect = Rect::from_min_size(bounds.min + vec2(0., dy), size);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(Align::Min)),
    );
    child.add(Label::new(galley).selectable(true))
}

impl View<'_> {
    pub(super) fn header(&mut self, ui: &mut Ui, header: &Header, title: &str, pad: bool) {
        if !header.group.is_empty() {
            let old = ui.spacing().interact_size.y;
            ui.spacing_mut().interact_size.y = 23.14;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 9.;
                for (word, class, link) in &header.group {
                    let edition = class == "kd-edition";
                    let color = if edition {
                        self.theme.tone
                    } else if word == "/" {
                        mix(self.theme.sub, self.theme.bg, 0.56)
                    } else {
                        self.theme.sub
                    };
                    let text = egui::RichText::new(word)
                        .font(self.theme.font(if edition { 12. } else { 13. }, edition))
                        .color(color);
                    if let Some(href) = link {
                        let hit = ui
                            .add(Label::new(text).selectable(false).sense(Sense::click()))
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let (hover, press) = feedback(&hit);
                        let t = hover.max(press);
                        if t > 0. {
                            ui.painter().rect_filled(
                                hit.rect.expand(2.),
                                4,
                                self.theme.tone.gamma_multiply(0.08 * t),
                            );
                        }
                        if hit.clicked() {
                            self.clicked = Some(href.clone())
                        }
                    } else {
                        ui.label(text);
                    }
                }
            });
            ui.spacing_mut().interact_size.y = old;
            ui.add_space(8.);
        }
        self.text(
            ui,
            &[(title.to_owned(), Style::default())],
            1,
            ui.available_width(),
            None,
        );
        if !header.summary.is_empty() {
            ui.add_space(8.);
            self.text(
                ui,
                &[(
                    header.summary.clone(),
                    Style {
                        quiet: true,
                        ..Default::default()
                    },
                )],
                5,
                ui.available_width(),
                None,
            );
        }
        let controls = self.choices.header(ui, &self.theme);
        ui.add_space(if controls { 12. } else { 16. });
        let (_, rect) = ui.allocate_space(vec2(ui.available_width(), 1.));
        ui.painter().rect_filled(rect, 0, self.theme.line);
        if pad {
            ui.add_space(16.)
        }
    }

    pub(super) fn directory(&mut self, ui: &mut Ui, entries: &[DirectoryLink]) {
        let (x, pad, gap) = if self.theme.compact {
            (0., 12., 12.)
        } else {
            (8., 12., 16.)
        };
        for item in entries {
            self.record(&item.title);
            self.record(&item.note);
            let t = &self.theme;
            let w = ui.available_width();
            let max = (w - 2. * (x + gap) - 36.).max(10.);
            let text = |label: &str, size: f32, color: Color32, strong: bool| {
                let mut job = LayoutJob::simple(label.to_owned(), t.font(size, strong), color, max);
                let format = &mut job.sections[0].format;
                format.line_height = Some(size * 1.78);
                format.extra_letter_spacing = -size * 0.012;
                if t.selected {
                    format.background = ui.visuals().selection.bg_fill;
                }
                ui.fonts(|f| f.layout_job(job))
            };
            let title = text(&item.title, 15., t.tone, true);
            let note = text(&item.note, 14., t.sub, false);
            let top = title.rows.len() as f32 * 26.7;
            let h = top + note.rows.len() as f32 * 24.92 + 2. * pad + 1.;
            let (rect, hit) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            if hit.clicked() {
                self.clicked = Some(item.href.clone())
            }
            let painter = ui.painter();
            let (hover, press) = feedback(&hit);
            let hover = hover.max(press);
            hit.on_hover_cursor(egui::CursorIcon::PointingHand);
            if hover > 0. {
                painter.rect_filled(rect, 0, t.soft.gamma_multiply(hover));
            }
            let color = t.sub.lerp_to_gamma(t.tone, hover);
            // Tint one monochrome texture instead of rasterizing a new SVG
            // for each intermediate hover color.
            let icon_key = egui::Id::new(("directory-icon", &item.icon));
            if let Some(picture) = self.pictures.entry(icon_key).or_insert_with(|| {
                let svg = item
                    .icon
                    .replacen("<svg ", r#"<svg xmlns="http://www.w3.org/2000/svg" "#, 1)
                    .replace("currentColor", "white");
                let (pixels, size) = svg_image(&svg, None)?;
                let texture = ui
                    .ctx()
                    .load_texture("topic", pixels, egui::TextureOptions::LINEAR);
                Some(Picture { texture, size })
            }) {
                painter.image(
                    picture.texture.id(),
                    Rect::from_center_size(rect.left_center() + vec2(x + 10., 0.), vec2(20., 20.)),
                    Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    color,
                );
            }
            let pos = rect.min + vec2(x + 20. + gap, pad + 3.);
            painter.galley(pos, title, t.tone);
            painter.galley(pos + vec2(0., top), note, t.sub);
            let arrow = rect.right_center() - vec2(x + 8. - hover * 2., 0.);
            let stroke = Stroke::new(1.25_f32, color);
            painter.line_segment([arrow - vec2(5., 0.), arrow + vec2(5., 0.)], stroke);
            painter.add(egui::Shape::line(
                [vec2(1., -4.), vec2(5., 0.), vec2(1., 4.)]
                    .map(|p| arrow + p)
                    .to_vec(),
                stroke,
            ));
            painter.hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1_f32, t.line),
            );
        }
    }

    pub(super) fn text(
        &mut self,
        ui: &mut Ui,
        runs: &[(String, Style)],
        level: u8,
        width: f32,
        anchor: Option<&str>,
    ) {
        let mut job = LayoutJob::default();
        let (size, height, spacing) = self.theme.metrics(level);
        job.wrap.max_width = width.max(12.);
        job.first_row_min_height = height;
        let heading = matches!(level, 1..=4);
        let mut regions = vec![];
        let mut offset = 0;
        let mut after_pad = 0.;
        for (text, s) in runs {
            let color = if s.quiet {
                self.theme.sub
            } else if s.href.is_some() {
                self.theme.tone
            } else if s.bold || heading || s.code {
                self.theme.ink
            } else {
                mix(self.theme.ink, self.theme.sub, 0.62)
            };
            let monosize = size * 0.88;
            let font_id = if s.code {
                FontId::monospace(monosize)
            } else {
                self.theme.font(size, heading || s.bold)
            };
            let mut format = TextFormat {
                font_id,
                color,
                italics: s.italic,
                extra_letter_spacing: if s.code { 0. } else { spacing },
                line_height: Some(if s.code {
                    (height - 5.).max(monosize)
                } else {
                    height
                }),
                valign: Align::Center,
                ..Default::default()
            };
            if s.strike {
                format.strikethrough = Stroke::new(1_f32, color)
            }
            if self.theme.selected {
                format.background = ui.visuals().selection.bg_fill;
            }
            let end = offset + text.chars().count();
            let pad = if s.code { monosize * 0.31 + 1. } else { 0. };
            if s.href.is_some() || s.code {
                regions.push((offset..end, s.href.as_deref(), pad));
            }
            offset = end;
            job.append(text, after_pad + pad, format);
            after_pad = pad;
        }
        job.wrap.max_width = (width - after_pad).max(12.);
        self.record(&job.text);
        let galley = ui.fonts(|f| f.layout_job(job));
        let row_count = galley.rows.len() as f32;
        let top = ui.next_widget_position();
        let shift = (height - 1.33 * size) * 0.5;
        let background = ui.painter().add(egui::Shape::Noop);
        let response = label(
            ui,
            galley.clone(),
            shift,
            height * row_count + if level == 2 { 2. } else { 0. },
        );
        if !ui.is_rect_visible(response.rect) {
            return;
        }
        if let Some(id) = anchor.filter(|_| heading) {
            if let Some(row) = galley.rows.last() {
                let x = top.x + row.rect().right() + 22.;
                if x < top.x + width - 8. {
                    let p = egui::pos2(x, top.y + row.pos.y + height * 0.57);
                    let hit = ui
                        .interact(
                            Rect::from_center_size(p, vec2(28., 28.)),
                            response.id.with("anchor"),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let (hover, press) = feedback(&hit);
                    let color = mix(self.theme.sub, self.theme.bg, 0.72)
                        .lerp_to_gamma(self.theme.tone, hover.max(press));
                    let stroke = Stroke::new(1.25_f32, color);
                    for sign in [1., -1.] {
                        let points = [
                            (-0.6, -3.),
                            (1.7, -5.3),
                            (3.5, -5.6),
                            (5., -4.9),
                            (5.6, -3.6),
                            (5.2, -2.),
                            (2.9, 0.4),
                        ]
                        .map(|(x, y)| p + vec2(x, y) * sign);
                        ui.painter().add(egui::Shape::line(points.to_vec(), stroke));
                    }
                    ui.painter()
                        .line_segment([p + vec2(-2., 2.), p + vec2(2., -2.)], stroke);
                    if hit.clicked() {
                        self.clicked = Some(["#", id].concat())
                    }
                }
            }
        }
        if regions.is_empty() {
            return;
        }
        let mut start = 0;
        let mut index = 0;
        let mut chips = vec![];
        for row in &galley.rows {
            let end = start + row.char_count_excluding_newline();
            while index < regions.len() && regions[index].0.end <= start {
                index += 1
            }
            for (range, href, pad) in regions[index..]
                .iter()
                .take_while(|(r, _, _)| r.start < end)
            {
                let first = range.start.saturating_sub(start);
                let last = range.end.min(end) - start;
                if last <= first {
                    continue;
                }
                let mut rect = row.rect();
                rect.min.x += row.x_offset(first);
                rect.max.x =
                    row.pos.x + row.glyphs[last - 1].pos.x + row.glyphs[last - 1].advance_width;
                rect = rect.translate(response.rect.min.to_vec2());
                let center = top.y + row.pos.y + height * 0.5;
                if *pad > 0. {
                    let chip = Rect::from_center_size(
                        egui::pos2(rect.center().x, center),
                        vec2(rect.width() + pad * 2., size * 1.33),
                    );
                    chips.push(egui::Shape::rect_filled(chip, 4, self.theme.soft));
                    chips.push(egui::Shape::rect_stroke(
                        chip,
                        4,
                        Stroke::new(1_f32, self.theme.line),
                        egui::StrokeKind::Inside,
                    ));
                }
                if let Some(href) = href {
                    let hit = ui
                        .interact(rect, response.id.with((range.start, start)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(*href);
                    let (hover, press) = feedback(&hit);
                    let active = hover.max(press);
                    if active > 0. {
                        ui.painter().rect_filled(
                            rect,
                            4,
                            self.theme.tone.gamma_multiply(0.08 * active),
                        );
                    }
                    crate::window::focus_ring(ui, &hit, self.theme.tone);
                    if hit.clicked() {
                        self.clicked = Some((*href).to_owned())
                    }
                }
            }
            start += row.char_count_including_newline();
        }
        if !chips.is_empty() {
            ui.painter().set(background, egui::Shape::Vec(chips));
        }
    }

    pub(super) fn table(&mut self, ui: &mut Ui, rows: &[Vec<Runs>], layout: &mut Layout) {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let width = ((ui.available_width() - 2.) / columns as f32).max(102.);
        layout.prepare(
            Metrics {
                width,
                ..self.metrics
            },
            rows.len(),
        );
        ScrollArea::horizontal()
            .id_salt("columns")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                Frame::new()
                    .stroke(Stroke::new(1_f32, self.theme.line))
                    .corner_radius(9)
                    .show(ui, |ui| {
                        let mut top = ui.next_widget_position();
                        for (r, row) in rows.iter().enumerate() {
                            if self.cull && skip_offscreen(ui, top, layout.sizes[r]) {
                                top = ui.next_widget_position();
                                continue;
                            }
                            let fill = ui.painter().add(egui::Shape::Noop);
                            let response = ui
                                .horizontal_top(|ui| {
                                    for (c, cell) in row.iter().enumerate() {
                                        ui.push_id((r, c), |ui| {
                                            Frame::new()
                                                .inner_margin(egui::Margin::symmetric(15, 11))
                                                .show(ui, |ui| {
                                                    ui.set_width(width - 30.);
                                                    self.text(ui, cell, 6, width - 30., None);
                                                });
                                        });
                                    }
                                })
                                .response;
                            layout.sizes[r] = Some(response.rect.size());
                            if r == 0 {
                                let round = egui::CornerRadius {
                                    nw: 8,
                                    ne: 8,
                                    sw: 0,
                                    se: 0,
                                };
                                ui.painter().set(
                                    fill,
                                    egui::Shape::rect_filled(response.rect, round, self.theme.soft),
                                );
                            } else {
                                ui.painter().hline(
                                    top.x..=top.x + width * columns as f32,
                                    top.y,
                                    Stroke::new(1_f32, self.theme.line),
                                );
                            }
                            top = ui.next_widget_position();
                        }
                    });
            });
    }
}
