use super::*;
use egui::{Shape, UiBuilder};

fn format(tag: &str, ink: Color32) -> egui::TextFormat {
    let (face, height) = match tag {
        "h1" => (font(30., true), 39.6),
        "h2" => (font(23., true), 33.4),
        "h3" => (font(19., true), 27.5),
        "h4" | "h5" | "h6" => (font(17., true), 25.),
        "yaml" | "pre" | "figure" | "source" | "table" | "div" => (FontId::monospace(14.), 24.),
        _ => (font(15., false), 26.7),
    };
    egui::TextFormat {
        font_id: face,
        line_height: Some(height),
        color: ink,
        ..Default::default()
    }
}

fn paint_guide(ui: &Ui, rect: Rect, bg: egui::layers::ShapeIdx, hot: bool, focused: bool) {
    if !ui.is_rect_visible(rect.expand(10.)) {
        return;
    }
    let c = colors(ui);
    let t = motion(ui.ctx(), ui.id().with("hot"), hot || focused, 0.13);
    let h = motion(ui.ctx(), ui.id().with("focus"), focused, 0.14);
    if t > 0. {
        ui.painter().set(
            bg,
            Shape::rect_filled(
                rect.expand2(vec2(8., 4.)),
                7,
                c.paper.lerp_to_gamma(c.tint, (0.48 + 0.52 * h) * t),
            ),
        );
    }
}

impl Live {
    pub(super) fn toolbar(&self, ui: &mut Ui, bar: Rect, file: &str) -> Option<Command> {
        let c = colors(ui);
        widgets::line(ui, bar);
        let opacity = ui.opacity();
        enter(ui, "live-controls", self.active.is_some());
        let mut cmd = None;
        let mut x = bar.left() + 26.;
        let y = bar.center().y;
        let mut end = bar.right() - 12.;
        if self.active.is_some() {
            let rect = Rect::from_center_size(pos2(end - 34., y), vec2(68., 30.));
            let hit = ui
                .interact(rect, ui.id().with("finish-inline"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(shortcut!("편집 완료 (", "Enter 또는 Esc)"));
            let (hot, pressed) = feedback(&hit);
            ui.painter()
                .rect_filled(rect.shrink(pressed), 6, c.side.lerp_to_gamma(c.tint, hot));
            label(
                ui,
                rect.center(),
                Align2::CENTER_CENTER,
                "완료",
                13.,
                true,
                c.tone,
            );
            if hit.clicked() {
                cmd = Some(Command::Done)
            }
            end -= 82.;
        }
        if let Some(n) = self.blocks.iter().position(|b| b.tag == "yaml") {
            end -= 16.;
            if widgets::glyph(
                ui,
                "projects",
                "문서 속성 편집",
                pos2(end, y),
                self.active.as_ref().is_some_and(|a| a.index == n),
                true,
            ) {
                cmd = Some(Command::Open(n, Focus::Start))
            }
            end -= 26.;
        }
        if let Some(active) = &self.active {
            let enabled = !self.blocks[active.index].range.is_empty();
            for (name, tip) in [
                ("bold", shortcut!("굵게 (", "B)")),
                ("italic", shortcut!("기울임 (", "I)")),
                ("link", shortcut!("링크 삽입 (", "K)")),
                ("heading", "소제목"),
                ("list", "목록"),
                ("code", "코드 블록"),
                ("table", "표"),
                ("diagram", "다이어그램"),
            ] {
                if x + 16. > end {
                    break;
                }
                if widgets::glyph(ui, name, tip, pos2(x, y), false, enabled) {
                    cmd = Some(Command::Format(name));
                }
                x += 34.;
            }
        } else {
            icon(ui, "pen", pos2(x, y), 17., c.tone);
            if bar.width() > 620. {
                label(
                    ui,
                    pos2(end - 4., y),
                    Align2::RIGHT_CENTER,
                    "수정할 문단을 클릭하세요",
                    12.,
                    false,
                    c.muted,
                );
                end -= 166.;
            }
            widgets::clipped(
                ui,
                Rect::from_min_max(pos2(x + 16., bar.top()), pos2(end, bar.bottom())),
                file,
                13.,
                true,
                c.ink,
            );
        }
        ui.set_opacity(opacity);
        cmd
    }

    pub(super) fn show_block(
        &mut self,
        ui: &mut Ui,
        n: usize,
        load: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
    ) -> Option<Command> {
        let block = &mut self.blocks[n];
        let width = ui.available_width();
        let origin = ui.cursor().min;
        let c = colors(ui);
        let bg = ui.painter().add(Shape::Noop);
        let mut rendered = ui.new_child(
            UiBuilder::new()
                .max_rect(ui.available_rect_before_wrap())
                .layout(Layout::top_down(Align::Min)),
        );
        // Links, diagrams and code tools in the read-only preview should not
        // steal clicks that the author made to edit their underlying Markdown.
        // Interactive sections keep their native controls in Live mode.
        let interactive = block.tag == "section";
        if !interactive {
            rendered.disable();
        }
        rendered.set_opacity(ui.opacity());
        rendered.spacing_mut().item_spacing = Vec2::ZERO;
        if let Some(article) = &mut block.article {
            article.show(&mut rendered, None, load);
        }
        if rendered.min_rect().height() < 1. {
            let raw = &self.mapped[block.field(&self.mapped)];
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = width;
            job.append(raw, 0., format(&block.tag, c.ink));
            rendered.add(egui::Label::new(job).selectable(false));
        }
        let h = rendered.min_rect().height().max(24.);
        let rect = Rect::from_min_size(origin, vec2(width, h));
        ui.allocate_space(rect.size());
        if !ui.is_rect_visible(rect.expand(20.)) {
            return None;
        }
        let hit = ui
            .interact(
                if interactive {
                    Rect::from_min_size(rect.min, vec2((width - 106.).max(24.), 28.))
                } else {
                    rect.expand2(vec2(8., 4.))
                },
                ui.id().with("edit-block"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::Text);
        let plus =
            Rect::from_center_size(pos2(rect.left() - 23., rect.top() + 13.), Vec2::splat(24.));
        let add = ui
            .interact(plus, ui.id().with("after-block"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("아래에 문단 추가");
        let hot = hit.hovered() || hit.has_focus() || add.hovered() || add.has_focus();
        let t = motion(ui.ctx(), hit.id.with("plus"), hot, 0.14);
        paint_guide(ui, rect, bg, hot, false);
        if t > 0. {
            let (hover, pressed) = feedback(&add);
            ui.painter()
                .rect_filled(plus.shrink(pressed), 5, c.tint.gamma_multiply(hover * t));
            icon(
                ui,
                "plus",
                plus.center() + vec2(-2. * (1. - t), 0.),
                15. - pressed,
                c.muted.lerp_to_gamma(c.tone, hover).gamma_multiply(t),
            );
        }
        if add.clicked() {
            Some(Command::Add(Some(n)))
        } else if hit.clicked() {
            Some(Command::Open(
                n,
                hit.interact_pointer_pos()
                    .map_or(Focus::Start, Focus::Click),
            ))
        } else {
            None
        }
    }

    pub(super) fn field(&mut self, ui: &mut Ui, id: Id, source: &mut String) -> bool {
        let active = self.active.as_mut().unwrap();
        let field = active.field.clone();
        let c = colors(ui);
        let bg = ui.painter().add(Shape::Noop);
        let mut text = source[field.clone()].to_owned();
        let editing = id.with("inline");
        let style = format(&self.blocks[active.index].tag, c.ink);
        let mut layout = |ui: &Ui, s: &dyn egui::TextBuffer, width: f32| {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = width;
            job.append(s.as_str(), 0., style.clone());
            ui.fonts(|fonts| fonts.layout_job(job))
        };
        let reveal = matches!(active.focus, Some(Focus::Start));
        let opened = active.focus.is_some();
        if let Some(focus) = active.focus.take() {
            let range = match focus {
                Focus::Click(p) => {
                    let galley = layout(ui, &text, ui.available_width());
                    CCursorRange::one(galley.cursor_from_pos(p - ui.cursor().min))
                }
                Focus::Restore(range) => range,
                Focus::Start => CCursorRange::default(),
            };
            let mut state = TextEditState::default();
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), editing);
            ui.memory_mut(|m| m.request_focus(editing));
        }
        let before = cursor(ui.ctx(), editing);
        let output = TextEdit::multiline(&mut text)
            .id(editing)
            .frame(false)
            .margin(0)
            .font(style.font_id.clone())
            .desired_width(f32::INFINITY)
            .desired_rows(1)
            .lock_focus(true)
            .hint_text("새 문단")
            .layouter(&mut layout)
            .show(ui);
        let r = output.response.rect;
        paint_guide(ui, r, bg, true, true);
        if reveal && (r.top() < ui.clip_rect().top() || r.bottom() > ui.clip_rect().bottom()) {
            ui.scroll_to_rect(Rect::from_min_size(r.min, vec2(1., 34.)).expand(16.), None);
        }
        let changed = output.response.changed() && source[field.clone()] != text;
        if let Some(after) = output
            .cursor_range
            .filter(|after| changed || opened || before != *after)
        {
            let mut parent = TextEditState::load(ui.ctx(), id).unwrap_or_default();
            let mut base = cursor_at(source, field.start);
            if changed {
                let now = ui.input(|i| i.time);
                // TextEditState::undoer clones the entire document history.
                // Record a boundary once per burst, not once per syllable.
                // The undo command supplies the latest buffer for redo.
                let checkpoint = self.last_edit.is_none_or(|prev| {
                    !self.composing && (now - prev > 0.6 || now - self.burst_started >= 30.)
                });
                let undo = checkpoint.then(|| {
                    self.burst_started = now;
                    let mut undo = parent.undoer();
                    undo.add_undo(&(shift(before, base as isize, usize::MAX), source.clone()));
                    undo
                });
                self.last_edit = Some(now);
                let start = self.replace(source, &text);
                if start != field.start {
                    base = cursor_at(source, start);
                }
                if let Some(mut undo) = undo {
                    undo.feed_state(
                        now,
                        &(shift(after, base as isize, usize::MAX), source.clone()),
                    );
                    parent.set_undoer(undo);
                }
            }
            let global = shift(after, base as isize, usize::MAX);
            parent.cursor.set_char_range(Some(global));
            parent.store(ui.ctx(), id);
            if changed || before != after {
                let caret = output
                    .galley
                    .pos_from_cursor(after.primary)
                    .translate(output.galley_pos.to_vec2());
                ui.scroll_to_rect(caret.expand(12.), None);
            }
        }
        changed
    }
}
