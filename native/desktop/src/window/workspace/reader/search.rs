use super::*;
type Hit = (usize, Option<String>, String, String);
#[derive(Default)]
pub(super) struct Results {
    query: Option<String>,
    rows: Vec<Hit>,
}
impl Reader {
    // Pages are immutable within a Reader session. A new page, dialog, or
    // query invalidates this snapshot, pointer and focus updates do not.
    fn search(&self, query: &str, pages: &[Page], current: usize, article: &Article) -> Results {
        let kind = self.dialog;
        let term = query.to_lowercase();
        let terms = term.split_whitespace().collect::<Vec<_>>();
        let matches = |s: &str| {
            if terms.is_empty() {
                return true;
            }
            let val = s.to_lowercase();
            terms.iter().all(|t| val.contains(t))
        };
        let here = &pages[current];
        let mut results = Vec::new();
        if kind == Dialog::Find {
            for (id, title, _) in article.headings() {
                if matches(title) {
                    results.push((current, Some(id.clone()), title.clone(), here.title.clone()));
                }
            }
            if !term.is_empty() && matches(&here.text) {
                for part in here.text.lines().filter(|v| matches(v)).take(24) {
                    let idx = here.text.find(part).unwrap_or(0);
                    let section = article
                        .headings()
                        .iter()
                        .rev()
                        .find(|(_, h, _)| here.text[..idx].contains(h))
                        .map(|p| p.0.clone());
                    results.push((
                        current,
                        section,
                        part.chars().take(102).collect(),
                        here.title.clone(),
                    ));
                }
            }
        } else {
            for (i, p) in pages.iter().enumerate() {
                if kind == Dialog::Library {
                    if !self.saved.contains(&self.saved_key(p)) {
                        continue;
                    }
                } else if p.locale != here.locale || p.edition != here.edition {
                    continue;
                }
                if matches(&p.title) || matches(&p.text) || matches(&p.group) {
                    results.push((i, None, p.title.clone(), p.group.clone()));
                }
            }
            if !term.is_empty() {
                results.sort_by_key(|row| !matches(&row.2));
            }
        }

        Results {
            query: Some(query.to_owned()),
            rows: results,
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn dialog(
        &mut self,
        ctx: &egui::Context,
        query: &mut String,
        pages: &[Page],
        current: usize,
        c: Colors,
        link: &mut Option<String>,
        anchor: &mut Option<String>,
        article: &Article,
    ) -> Option<usize> {
        let kind = self.dialog;
        if kind == Dialog::None {
            return None;
        }
        if self.focus {
            query.clear();
        }
        let title = match kind {
            Dialog::Library => self
                .chrome
                .t("저장한 문서", "Saved pages", "保存したページ"),
            Dialog::Rail => self.chrome.t("문서 목록", "Pages", "ドキュメント一覧"),
            Dialog::Find => self
                .chrome
                .t("이 문서에서 찾기", "Find in page", "ページ内を検索"),
            _ => self.chrome.search.as_str(),
        }
        .to_owned();
        let mut chosen = None;
        let mut close = false;
        let reply = egui::Modal::new("reader-search".into())
            .frame(
                egui::Frame::popup(&ctx.style())
                    .corner_radius(16)
                    .inner_margin(18)
                    .fill(c.paper),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 80.).min(604.));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&title).font(font(17., true)).color(c.ink));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = icon_button(
                            ui,
                            "close",
                            self.chrome.t("닫기", "Close", "閉じる"),
                            false,
                        )
                        .clicked();
                    });
                });
                ui.add_space(8.);
                if kind == Dialog::Rail {
                    nav_panel(
                        ui,
                        self,
                        c,
                        false,
                        0.,
                        ctx.screen_rect().height() * 0.66,
                        link,
                    );
                    close |= link.is_some();
                    return;
                }
                let (box_rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
                let clear = self
                    .chrome
                    .t("검색어 지우기", "Clear search", "検索をクリア");
                let field = search_field(ui, box_rect, query, &title, clear, c);
                if self.focus {
                    field.request_focus();
                    self.focus = false;
                }
                if field.changed() {
                    self.active = 0;
                }
                if self.results.query.as_deref() != Some(query.as_str()) {
                    self.results = self.search(query, pages, current, article);
                }
                let results = &self.results.rows;
                // A keyboard activation of a clear or close button must not
                // also open the first result. Single-line edits blur on Enter.
                let submit = !field.changed() && (field.has_focus() || field.lost_focus());
                let keys = ui.input(|i| {
                    (
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::ArrowDown),
                        i.key_pressed(egui::Key::Enter) && submit,
                    )
                });
                if keys.0 {
                    self.active = self.active.saturating_sub(1);
                }
                if keys.1 {
                    self.active += 1;
                }
                self.active = self.active.min(results.len().saturating_sub(1));
                ui.add_space(8.);
                // A centered dialog must not bounce vertically as results change.
                let height = (ctx.screen_rect().height() * 0.51).min(450.);
                ui.set_min_height(ui.min_rect().height() + height);
                if results.is_empty() {
                    ui.weak(self.chrome.t(
                        "표시할 문서가 없습니다.",
                        "No pages found.",
                        "該当するページがありません。",
                    ));
                    return;
                }
                let mut pick = keys.2.then_some(self.active);
                let mut scroll = egui::ScrollArea::vertical().max_height(height);
                if field.changed() {
                    scroll = scroll.vertical_scroll_offset(0.);
                }
                const ROW: f32 = 48.;
                ui.spacing_mut().item_spacing.y = 4.;
                scroll.show_rows(ui, ROW, results.len(), |ui, range| {
                    if keys.0 || keys.1 {
                        let y = ui.cursor().top()
                            + (self.active as f32 - range.start as f32)
                                * (ROW + ui.spacing().item_spacing.y);
                        let target = Rect::from_min_size(
                            pos2(ui.cursor().left(), y),
                            vec2(ui.available_width(), ROW),
                        );
                        ui.scroll_to_rect(target, None);
                    }
                    for i in range {
                        let (_, _, title, hint) = &results[i];
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let hit = motion(
                            ui.ctx(),
                            resp.id.with("result"),
                            i == self.active || resp.hovered() || resp.has_focus(),
                            0.115,
                        );
                        if hit > 0. {
                            ui.painter().rect_filled(r, 8, c.tint.gamma_multiply(hit));
                        }
                        focus_ring(ui, &resp, c.tone);
                        icon(
                            ui,
                            "kd-file",
                            r.left_center() + vec2(18., 0.),
                            18.,
                            c.muted.lerp_to_gamma(c.tone, hit),
                        );
                        let line = |y| {
                            Rect::from_min_size(r.min + vec2(36., y), vec2(r.width() - 44., 20.))
                        };
                        clipped(
                            ui,
                            line(4.),
                            title,
                            14.,
                            true,
                            c.ink.lerp_to_gamma(c.tone, hit),
                        );
                        clipped(ui, line(24.), hint, 12., false, c.muted);
                        if resp.clicked() {
                            pick = Some(i);
                        }
                    }
                });
                if let Some((idx, section, _, _)) = pick.and_then(|i| results.get(i)) {
                    if let Some(id) = section {
                        *anchor = Some(id.clone());
                    } else {
                        chosen = Some(*idx);
                    }
                    close = true;
                }
            });
        if reply.should_close() || close {
            self.dialog = Dialog::None;
            ctx.request_repaint();
        }
        chosen
    }
}
