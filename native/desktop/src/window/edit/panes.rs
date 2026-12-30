use super::super::workspace::{local_url, open_web};
use super::widgets::*;
use super::*;
use egui::scroll_area::ScrollSource;

#[derive(Default)]
pub(super) struct SourceLayout {
    chunks: Vec<Arc<egui::Galley>>,
    merged: Option<Arc<egui::Galley>>,
}

impl SourceLayout {
    fn job(ui: &Ui, text: &str, width: f32) -> egui::text::LayoutJob {
        let size = if ui.ctx().screen_rect().width() <= 700. {
            16.
        } else {
            14.
        };
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width;
        job.append(
            text,
            0.,
            egui::TextFormat {
                font_id: FontId::monospace(size),
                color: colors(ui).ink,
                line_height: Some(size * 1.85),
                ..Default::default()
            },
        );
        job
    }

    fn layout(&mut self, ui: &Ui, text: &str, width: f32) -> Arc<egui::Galley> {
        // egui caches paragraphs, but each edit rebuilds their layout jobs and
        // stitches every paragraph mesh back together. On long documents reuse
        // larger groups of complete lines. Galley::concat restores the newline
        // at each boundary, keeping one contiguous selection / undo buffer.
        let mut start = 0;
        let mut chunks = Vec::new();
        if text.len() >= 4096 {
            for (end, _) in text.match_indices('\n').skip(31).step_by(32) {
                if end + 1 == text.len() {
                    break;
                }
                let job = Self::job(ui, &text[start..end], width);
                chunks.push(ui.fonts(|f| f.layout_job(job)));
                start = end + 1;
            }
        }
        let job = Self::job(ui, &text[start..], width);
        let end = ui.fonts(|f| f.layout_job(job));
        if chunks.is_empty() {
            *self = Self::default();
            return end;
        }
        chunks.push(end);
        // Never reuse stale glyphs when egui resets the atlas or the monitor
        // changes. Each chunk must still come from the current font cache.
        if let Some(galley) = &self.merged {
            if chunks.len() == self.chunks.len()
                && chunks
                    .iter()
                    .zip(&self.chunks)
                    .all(|(a, b)| Arc::ptr_eq(a, b))
            {
                return galley.clone();
            }
        }
        let job = Self::job(ui, text, width);
        let galley = Arc::new(egui::Galley::concat(
            Arc::new(job),
            &chunks,
            ui.ctx().pixels_per_point(),
        ));
        self.chunks = chunks;
        self.merged = Some(galley.clone());
        galley
    }
}

impl Editor {
    fn source_ui(&mut self, ui: &mut Ui, s: &Session, rect: Rect) -> Result<()> {
        let c = colors(ui);
        let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 44.));
        line(ui, bar);
        let focus = motion(
            ui.ctx(),
            ui.id().with("source-focus"),
            ui.memory(|m| m.has_focus(self.source_id())),
            0.14,
        );
        clipped(
            ui,
            Rect::from_min_max(bar.min + vec2(18., 0.), bar.max - vec2(55., 0.)),
            &self.file,
            13.,
            true,
            c.ink.lerp_to_gamma(c.tone, focus),
        );
        if glyph(
            ui,
            "refresh",
            "디스크에서 다시 열기",
            bar.right_center() - vec2(27.5, 0.),
            false,
            !self.detached(),
        ) {
            self.read(s, &self.file.clone())?;
        }
        let tools = Rect::from_min_size(bar.left_bottom(), vec2(rect.width(), 43.));
        self.toolbar(ui, tools);
        let mut body = Rect::from_min_max(tools.left_bottom(), rect.max);
        if self.layout == 1 && body.width() > 1000. {
            body = Rect::from_center_size(body.center(), vec2(1000., body.height()));
        }
        let mut edit = child(ui, body, "source");
        let id = self.source_id();
        let padding = if ui.ctx().screen_rect().width() <= 700. {
            egui::Margin::same(14)
        } else {
            egui::Margin {
                left: 22,
                right: 22,
                top: 24,
                bottom: 36,
            }
        };
        let output = egui::ScrollArea::vertical()
            .id_salt(id.with("source-scroll"))
            .auto_shrink([false, false])
            .scroll_source(ScrollSource {
                drag: false,
                ..ScrollSource::ALL
            })
            .show(&mut edit, |ui| {
                let response = TextEdit::multiline(&mut self.source)
                    .id(id)
                    .frame(false)
                    .cursor_at_end(false)
                    .margin(padding)
                    .desired_width(f32::INFINITY)
                    .min_size(vec2(0., (body.height() - 60.).max(28.)))
                    .font(FontId::monospace(14.))
                    .layouter(&mut |ui, buffer, width| {
                        self.source_layout.layout(ui, buffer.as_str(), width)
                    })
                    .desired_rows(1)
                    .lock_focus(true)
                    .show(ui);
                if response.response.changed() {
                    self.changed(false);
                    ui.ctx().request_repaint_after(Duration::from_millis(230));
                }
                if let Some(offset) = response
                    .cursor_range
                    .map(|c| c.as_sorted_char_range().start)
                    .filter(|offset| self.last_position != Some(*offset))
                {
                    self.last_position = Some(offset);
                    let (mut row, mut col) = (1, 1);
                    for ch in self.source.chars().take(offset) {
                        if ch == '\n' {
                            row += 1;
                            col = 1;
                        } else {
                            col += ch.len_utf16();
                        }
                    }
                    self.position = format!("{row}행 {col}열");
                }
            });
        let extent = output.content_size.y - output.inner_rect.height();
        let y = output.state.offset.y;
        if extent > 0. && (y - self.source_scroll).abs() > 0.05 {
            self.follow = true;
        }
        self.source_scroll = y;
        self.source_ratio = if extent > 0. {
            (y / extent).clamp(0., 1.)
        } else {
            0.
        };
        Ok(())
    }

    fn preview_ui(&mut self, ui: &mut Ui, s: &Session, rect: Rect) -> Result<()> {
        let c = colors(ui);
        let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 44.));
        line(ui, bar);
        icon(ui, "eye", bar.left_center() + vec2(26.5, 0.), 17., c.ink);
        label(
            ui,
            bar.left_center() + vec2(42., 0.),
            Align2::LEFT_CENTER,
            "미리보기",
            13.,
            true,
            c.ink,
        );
        let mut at = bar.right_center() - vec2(27.5, 0.);
        if ui.ctx().screen_rect().width() > 700. {
            if glyph(ui, "phone", "모바일 너비", at, self.phone, true) {
                self.phone = !self.phone;
            }
            at.x -= 39.;
        }
        if self.layout == 0 {
            if glyph(ui, "sync", "원본 스크롤 따라가기", at, self.sync, true) {
                self.sync = !self.sync;
                self.follow = self.sync;
            }
            at.x -= 39.;
        }
        let activity = if self.pending.is_some() || self.due.is_some() {
            "갱신 중"
        } else if !self.diagnostic.is_empty() {
            "수정 필요"
        } else {
            ""
        };
        if at.x - bar.left() > 144. {
            label(
                ui,
                at + vec2(15., 0.),
                Align2::RIGHT_CENTER,
                activity,
                12.,
                false,
                c.muted,
            );
        }
        let mut frame = Rect::from_min_max(bar.left_bottom(), rect.max);
        if self.phone && frame.width() > 390. {
            ui.painter().rect_filled(frame, 0, c.side);
            frame = Rect::from_center_size(frame.center(), vec2(390., frame.height()));
            outline(ui, frame.expand(1.), 0, c.line);
        }
        ui.painter().rect_filled(frame, 0, c.paper);
        let mut inner = child(ui, frame, "preview");
        let Some(article) = &mut self.preview else {
            if self.diagnostic.is_empty() {
                inner.centered_and_justified(|ui| ui.spinner());
            }
            return Ok(());
        };
        let file = self.draft["path"].as_str().unwrap_or_default();
        let media = &self.draft["media"];
        let mut load = |link: &str| {
            let (name, _) = local_url(file, link)?;
            let path = PathBuf::from(media[&name].as_str()?).canonicalize().ok()?;
            if !path.starts_with(s.root.canonicalize().ok()?)
                || !path.is_file()
                || path.metadata().ok()?.len() > 20 * 1024 * 1024
            {
                return None;
            }
            fs::read(path).ok()
        };
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(("preview", self.document))
            .auto_shrink([false, false]);
        let following = std::mem::take(&mut self.follow)
            && self.layout == 0
            && self.sync
            && self.anchor.is_none();
        if following {
            scroll = scroll.vertical_scroll_offset(self.preview_extent * self.source_ratio);
        }
        let result = scroll.show(&mut inner, |ui| {
            let bounds = document_bounds(ui.available_rect_before_wrap(), false);
            let y = bounds.top() - ui.cursor().top();
            let mut page = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("preview-text")
                    .max_rect(bounds)
                    .layout(Layout::top_down(Align::Min)),
            );
            let clicked = article.show(&mut page, self.anchor.take().as_deref(), &mut load);
            ui.allocate_space(vec2(1., page.min_rect().height() + y + 50.));
            clicked
        });
        let extent = (result.content_size.y - result.inner_rect.height()).max(0.);
        if following && (extent - self.preview_extent).abs() > 0.5 {
            self.follow = true;
            ui.ctx().request_repaint();
        }
        self.preview_extent = extent;
        if let Some(link) = result.inner {
            if let Some((target, anchor)) = local_url(file, &link) {
                if target != file {
                    let name = self.draft["pages"][&target]
                        .as_str()
                        .ok_or("연결된 문서를 찾지 못했습니다.")?
                        .to_owned();
                    if !self.read(s, &name)? {
                        return Ok(());
                    }
                }
                self.anchor = anchor;
                ui.ctx().request_repaint();
            } else {
                open_web(&link);
            }
        }
        Ok(())
    }

    fn footer(&self, ui: &Ui, rect: Rect) {
        let c = colors(ui);
        let compact = ui.ctx().screen_rect().width() <= 700.;
        let space = if compact { 10. } else { 17. };
        let size = if compact { 11. } else { 12. };
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0_f32, c.line),
        );
        let center = rect.left_center() + vec2(space + 3.5, 0.);
        let status = if !self.dirty() && !self.detached() && self.conflict.is_empty() {
            if self.layout == 3 {
                "라이브 편집"
            } else if self.layout == 2 {
                "미리보기"
            } else {
                "원본 자동 저장"
            }
        } else {
            self.save_status()
        };
        let dirty = motion(ui.ctx(), ui.id().with("editing"), self.dirty(), 0.15);
        let warning = motion(
            ui.ctx(),
            ui.id().with("conflict"),
            self.detached() || !self.conflict.is_empty(),
            0.12,
        );
        let state_color =
            c.ok.lerp_to_gamma(c.tone, dirty)
                .lerp_to_gamma(c.alert, warning);
        let pulse = 4. * dirty * (1. - dirty);
        if pulse > 0. {
            ui.painter().circle_filled(
                center,
                4. + pulse * 3.,
                state_color.gamma_multiply(0.18 * pulse),
            );
        }
        ui.painter().circle_filled(center, 3.5, state_color);
        let mut pos = rect.right_center() - vec2(space, 0.);
        for item in ["UTF-8", &self.count, &self.position] {
            if (item == "UTF-8" && rect.width() <= 400.)
                || (self.layout >= 2 && item == self.position)
            {
                continue;
            }
            label(ui, pos, Align2::RIGHT_CENTER, item, size, false, c.muted);
            pos.x -= text_width(ui, item, size, false) + if compact { 10. } else { 18. };
        }
        clipped(
            ui,
            Rect::from_min_max(
                pos2(center.x + 10.5, rect.top()),
                pos2(pos.x, rect.bottom()),
            ),
            status,
            size,
            false,
            c.muted,
        );
    }

    fn notice(&self, ui: &mut Ui, area: &mut Rect) {
        let text = if self.detached() {
            "프로젝트 연결이 해제되었습니다. 기존 폴더를 다시 연결하거나 초안을 복사하세요."
        } else if !self.conflict.is_empty() {
            &self.conflict
        } else if !self.diagnostic.is_empty() {
            &self.diagnostic
        } else if self.saved.starts_with("---\n# Generated by tora api ") {
            "자동 생성한 문서입니다. 수정하면 자동 저장되어 다음 자동 갱신에서 제외됩니다."
        } else {
            return;
        };
        let c = colors(ui);
        let gap = if self.dirty() { 114. } else { 32. };
        let galley = ui.painter().layout(
            text.to_owned(),
            font(13., false),
            c.alert,
            (area.width() - gap).max(1.),
        );
        let height = (galley.size().y + 20.).clamp(44., (area.height() * 0.2).max(44.));
        let mut row = *area;
        area.max.y -= height;
        row.min.y = area.max.y;
        ui.painter()
            .rect_filled(row, 0, c.alert.gamma_multiply(0.05));
        ui.painter()
            .hline(row.x_range(), row.top(), Stroke::new(1.0_f32, c.line));
        let mut notice = child(
            ui,
            Rect::from_min_max(row.min + vec2(16., 9.), row.max - vec2(gap - 16., 9.)),
            "notice",
        );
        egui::ScrollArea::vertical().show(&mut notice, |ui| {
            ui.label(galley);
        });
        if self.dirty() {
            let mut controls = child(
                ui,
                Rect::from_center_size(row.right_center() - vec2(54., 0.), vec2(80., 34.)),
                "copy-draft",
            );
            if button(&mut controls, "초안 복사", "", false, true) {
                ui.ctx().copy_text(self.source.clone());
            }
        }
    }

    pub(super) fn panes(&mut self, ui: &mut Ui, s: &Session) -> Result<()> {
        let c = colors(ui);
        let mut rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, c.paper);
        rect.max.y -= 30.;
        enter(ui, "view-transition", (self.layout, self.document));
        self.notice(ui, &mut rect);
        if self.layout != 3 {
            self.live.blur();
        }
        if rect.height() > 90. {
            if self.layout == 1 || (rect.width() < 569. && self.layout == 0) {
                self.source_ui(ui, s, rect)?;
            } else if self.layout == 3 {
                self.live_ui(ui, s, rect)?;
            } else if self.layout == 2 {
                self.preview_ui(ui, s, rect)?;
            } else {
                let x = rect.left() + (self.split * rect.width()).clamp(282., rect.width() - 287.);
                let grip = Rect::from_min_size(pos2(x, rect.top()), vec2(5., rect.height()));
                let drag = ui
                    .interact(grip, ui.id().with("width"), Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                if drag.clicked() || drag.drag_started() {
                    drag.request_focus();
                }
                if drag.double_clicked() {
                    self.split = 0.5;
                } else if drag.dragged() {
                    if let Some(pos) = drag.interact_pointer_pos() {
                        self.split = (((pos.x - rect.left()) / rect.width()) * 100.)
                            .round()
                            .clamp(25., 75.)
                            / 100.;
                    }
                }
                if drag.has_focus() {
                    for (key, step) in [(Key::ArrowLeft, -0.05), (Key::ArrowRight, 0.05)] {
                        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                            self.split = (self.split + step).clamp(0.25, 0.75);
                        }
                    }
                }
                let mix = motion(
                    ui.ctx(),
                    drag.id.with("grip"),
                    drag.hovered() || drag.dragged() || drag.has_focus(),
                    0.13,
                );
                ui.painter().vline(
                    grip.center().x,
                    rect.y_range(),
                    Stroke::new(1.0_f32, c.line.gamma_multiply(1. - mix)),
                );
                if mix > 0. {
                    let handle = grip.shrink2(vec2(2. * (1. - mix), 0.));
                    ui.painter()
                        .rect_filled(handle, 0, c.tint.gamma_multiply(mix));
                    outline(ui, handle, 0, c.tone.gamma_multiply(mix));
                }
                self.source_ui(ui, s, Rect::from_min_max(rect.min, grip.left_bottom()))?;
                self.preview_ui(ui, s, Rect::from_min_max(grip.right_top(), rect.max))?;
            }
        }
        let mut footer = ui.max_rect();
        footer.min.y = footer.max.y - 30.;
        self.footer(ui, footer);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_has_one_gutter_and_live_keeps_room_for_insert() {
        let bounds =
            |w, live| document_bounds(Rect::from_min_size(pos2(0., 0.), vec2(w, 800.)), live);
        assert_eq!(bounds(390., false).width(), 351.);
        assert_eq!(bounds(390., true).left(), 36.);
        assert_eq!(bounds(760., true).width(), 684.);
        assert_eq!(bounds(1200., false).width(), 740.);
    }

    #[test]
    fn grouped_layout_preserves_newlines_selection_and_wrapping_at_different_widths() {
        let ctx = egui::Context::default();
        let mut cache = SourceLayout::default();
        let mut text =
            "a very long source line with wrapping text 🌱 and repeated spaces\n\n한글\n\n"
                .repeat(64);
        for (scale, width) in [(1., 342.), (1.25, 420.), (1.5, 248.)] {
            ctx.set_pixels_per_point(scale);
            text.insert_str(0, "# 新規 문서\n");
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let grouped = cache.layout(ui, &text, width);
                    let repeated = cache.layout(ui, &text, width);
                    assert!(Arc::ptr_eq(&grouped, &repeated));
                    let job = SourceLayout::job(ui, &text, width);
                    let original = ui.fonts(|f| f.layout_job(job));
                    assert_eq!(grouped.text(), text);
                    assert_eq!(grouped.end(), original.end());
                    assert_eq!(grouped.rows.len(), original.rows.len());
                    for (a, b) in grouped.rows.iter().zip(&original.rows) {
                        assert_eq!(
                            a.char_count_including_newline(),
                            b.char_count_including_newline()
                        );
                        assert_eq!(a.ends_with_newline, b.ends_with_newline);
                        assert!((a.pos.y - b.pos.y).abs() < 0.1);
                    }
                    let tail = cache.chunks.last().unwrap().clone();
                    let changed = text.replacen('a', "extended", 1);
                    let _ = cache.layout(ui, &changed, width);
                    assert!(Arc::ptr_eq(&tail, cache.chunks.last().unwrap()));
                });
            });
        }
    }
}
