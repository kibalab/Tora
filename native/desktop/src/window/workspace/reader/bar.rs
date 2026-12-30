use super::*;
use egui::Popup;
fn toggle(ui: &Ui, response: &Response, rect: Rect, c: Colors) -> f32 {
    let (hot, press) = feedback(response);
    let open = motion(
        ui.ctx(),
        response.id.with("reveal"),
        Popup::menu(response).is_open(),
        0.18,
    );
    let t = open.max(hot).max(press);
    if t > 0. {
        ui.painter().rect_filled(
            rect.shrink(press),
            7,
            c.hover
                .lerp_to_gamma(c.tint, open.max(press))
                .gamma_multiply(t),
        );
    }
    focus_ring(ui, response, c.tone);
    open
}
fn chevron(ui: &Ui, center: egui::Pos2, c: Colors, open: f32) {
    let rotate = egui::emath::Rot2::from_angle(std::f32::consts::PI * open);
    let points = [vec2(-3.7, -1.8), vec2(0., 1.9), vec2(3.7, -1.8)].map(|v| center + rotate * v);
    ui.painter().add(egui::Shape::line(
        points.to_vec(),
        egui::Stroke::new(1.25_f32, c.ink.lerp_to_gamma(c.tone, open)),
    ));
}
fn menu(response: &Response, c: Colors, width: f32, draw: impl FnOnce(&mut Ui)) {
    let frame = egui::Frame::popup(&response.ctx.style())
        .fill(if response.ctx.style().visuals.dark_mode {
            c.side
        } else {
            c.paper
        })
        .inner_margin(6)
        .stroke((1_f32, c.line))
        .corner_radius(10);
    Popup::menu(response)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(7.)
        .frame(frame)
        .width(width)
        .show(|ui| {
            ui.set_width(width - 14.);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            draw(ui)
        });
}
fn menu_row(ui: &mut Ui, c: Colors, name: &str, glyph: &str, active: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
    let (hot, down) = feedback(&response);
    if active || hot.max(down) > 0. {
        ui.painter().rect_filled(
            r.shrink(down),
            6,
            if active {
                c.tint
            } else {
                c.hover
                    .lerp_to_gamma(c.tint, down)
                    .gamma_multiply(hot.max(down))
            },
        );
    }
    focus_ring(ui, &response, c.tone);
    let color = if active {
        c.tone
    } else {
        c.ink.lerp_to_gamma(c.tone, hot)
    };
    let mut x = 10.;
    if !glyph.is_empty() {
        icon(ui, glyph, r.left_center() + vec2(19., 0.), 18., color);
        x = 38.;
    }
    clipped(
        ui,
        Rect::from_min_max(
            r.min + vec2(x, 0.),
            r.max - vec2(if active { 32. } else { 10. }, 0.),
        ),
        name,
        14.,
        false,
        color,
    );
    if active {
        icon(ui, "kd-check", r.right_center() - vec2(17., 0.), 15., color);
    }
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        ui.close();
        true
    } else {
        false
    }
}
fn options(
    ui: &Ui,
    rect: Rect,
    id: &str,
    name: &str,
    rows: &[Link],
    c: Colors,
    link: &mut Option<String>,
) {
    let resp = hit(ui, rect, id).on_hover_text(name);
    let open = toggle(ui, &resp, rect, c);
    clipped(
        ui,
        Rect::from_min_max(rect.min + vec2(6., 0.), rect.max - vec2(26., 0.)),
        name,
        14.,
        true,
        c.ink,
    );
    chevron(ui, rect.right_center() - vec2(13., 0.), c, open);
    menu(&resp, c, 196., |ui| {
        egui::ScrollArea::vertical()
            .max_height(380.)
            .show(ui, |ui| {
                for row in rows {
                    if row.href.is_empty() {
                        let (r, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
                        clipped(ui, r.shrink2(vec2(10., 0.)), &row.title, 12., true, c.muted);
                    } else if menu_row(ui, c, &row.title, "", row.current) {
                        *link = Some(row.href.clone())
                    }
                }
            });
    });
}
impl Reader {
    fn tools(&mut self, ui: &Ui, rect: Rect, c: Colors, page: &Page, action: &mut Action) {
        let resp = hit(ui, rect, "tools").on_hover_text(self.chrome.t("더보기", "More", "その他"));
        let open = toggle(ui, &resp, rect, c);
        icon(
            ui,
            "kd-more",
            rect.center(),
            18. + open * 2.,
            c.ink.lerp_to_gamma(c.tone, open),
        );
        menu(&resp, c, 232., |ui| {
            let saved = self.saved_key(page);
            for (i, (glyph, def)) in [
                ("kd-find", "이 문서에서 찾기"),
                ("kd-link", "문서 링크 복사"),
                ("kd-save", "문서 저장"),
                ("kd-library", "저장한 문서"),
            ]
            .iter()
            .enumerate()
            {
                let active = i == 2 && self.saved.contains(&saved);
                let name = self.chrome.words.get(i).map(String::as_str).unwrap_or(def);
                if menu_row(ui, c, name, glyph, active) {
                    match i {
                        0 => self.set_dialog(Dialog::Find),
                        1 => {
                            ui.ctx().copy_text(if self.chrome.link.is_empty() {
                                page.url.clone()
                            } else {
                                self.chrome.link.clone()
                            });
                            self.notice = Some((
                                self.chrome
                                    .t(
                                        "링크를 복사했습니다",
                                        "Link copied",
                                        "リンクをコピーしました",
                                    )
                                    .into(),
                                Instant::now(),
                            ));
                        }
                        2 => {
                            if !self.saved.remove(&saved) {
                                self.saved.insert(saved.clone());
                            }
                            if let Some(store) = &self.storage {
                                if let Ok(bytes) = serde_json::to_vec(&self.saved) {
                                    if store.parent().is_none_or(|folder| {
                                        fs::create_dir_all(folder)
                                            .and_then(|_| fs::write(store, bytes))
                                            .is_err()
                                    }) {
                                        self.notice = Some((
                                            "저장 목록을 기록하지 못했습니다.".into(),
                                            Instant::now(),
                                        ));
                                    }
                                }
                            }
                        }
                        _ => self.set_dialog(Dialog::Library),
                    }
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.set_height(40.);
                ui.add_space(10.);
                ui.label(
                    RichText::new(self.chrome.t("화면 테마", "Theme", "テーマ"))
                        .font(font(12., true))
                        .color(c.muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (mode, glyph, tip) in [
                        (egui::ThemePreference::Dark, "kd-dark", "다크"),
                        (egui::ThemePreference::Light, "kd-light", "라이트"),
                        (egui::ThemePreference::System, "kd-system", "시스템 설정"),
                    ] {
                        if icon_button(
                            ui,
                            glyph,
                            tip,
                            ui.ctx().options(|o| o.theme_preference == mode),
                        )
                        .clicked()
                        {
                            ui.ctx().set_theme(mode);
                            ui.close();
                        }
                    }
                });
            });
            crate::window::motion::preference(ui, &self.chrome.label);
            ui.separator();
            if menu_row(
                ui,
                c,
                self.chrome.t("새로고침", "Reload", "再読み込み"),
                "refresh",
                false,
            ) {
                *action = Action::Reload;
            }
        });
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bar(
        &mut self,
        ui: &mut Ui,
        g: &Grid,
        c: Colors,
        page: &Page,
        article: &Article,
        anchor: &mut Option<String>,
        link: &mut Option<String>,
        action: &mut Action,
    ) {
        let w = ui.available_width();
        let height = if g.compact { 59. } else { 70. };
        let mid = height * 0.5;
        let block = |x: f32, width: f32| Rect::from_min_size(pos2(x, mid - 19.), vec2(width, 38.));
        let line = |y| {
            ui.painter()
                .rect_filled(Rect::from_min_size(pos2(0., y), vec2(w, 1.)), 0, c.line)
        };
        ui.painter().rect_filled(
            Rect::from_min_size(egui::Pos2::ZERO, vec2(w, g.head)),
            0,
            c.paper,
        );
        line(g.head - 1.);
        frame::bar(ui, Rect::from_min_size(egui::Pos2::ZERO, vec2(w, height)));
        let mut x = g.left;
        let logo_width = if w <= 450. {
            60.
        } else if g.compact {
            72.
        } else {
            92.
        };
        let brand_gap = if w <= 450. {
            8.
        } else if g.compact {
            12.
        } else {
            19.
        };
        if g.compact && !self.chrome.rail.is_empty() {
            let list = block(x - 10., 36.);
            let resp = hit(ui, list, "drawer");
            focus_ring(ui, &resp, c.tone);
            let (hover, press) = feedback(&resp);
            icon(
                ui,
                "kd-menu",
                list.center(),
                18. - press,
                c.ink.lerp_to_gamma(c.tone, hover),
            );
            if resp.clicked() {
                self.set_dialog(Dialog::Rail)
            }
            x += 31.;
        }
        let gap = if w <= 1120. { 4. } else { 8. };
        let mut end = (g.right + 8.).min(w - frame::WIDTH - 12.) - 36.;
        self.tools(ui, block(end, 36.), c, page, action);
        if !self.chrome.lang.is_empty() {
            let room = (end - x - logo_width - 50.).clamp(36., 192.);
            let len = (text_width(ui, &self.chrome.lang, 14., true) + 32.).clamp(36., room);
            end -= len + gap;
            options(
                ui,
                block(end, len),
                "language",
                &self.chrome.lang,
                &self.chrome.switches,
                c,
                link,
            );
        }
        if !self.chrome.projects.is_empty() && !g.compact {
            let len = (text_width(ui, &self.chrome.project, 14., true) + 32.).clamp(36., 155.);
            end -= len + gap;
            options(
                ui,
                block(end, len),
                "project",
                &self.chrome.project,
                &self.chrome.projects,
                c,
                link,
            );
        }
        let room = end - gap - 6. - x - logo_width - 14.;
        let icon_only = g.compact || room < 168.;
        let search_w = if icon_only {
            36.
        } else {
            (w * 0.23).min(270.).min(room)
        };
        let search = block(
            end - gap - if g.compact { 0. } else { 6. } - search_w,
            search_w,
        );
        let response = hit(ui, search, "search");
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &self.chrome.search)
        });
        let (hot, down) = feedback(&response);
        let focused = motion(
            ui.ctx(),
            response.id.with("search-active"),
            self.dialog == Dialog::Search,
            0.16,
        );
        if response.clicked() {
            self.set_dialog(Dialog::Search)
        }
        if !icon_only {
            ui.painter()
                .rect_filled(search.shrink(down), 7, c.side.lerp_to_gamma(c.hover, hot));
            outline(
                ui,
                search,
                7,
                c.line
                    .lerp_to_gamma(c.muted, hot)
                    .lerp_to_gamma(c.tone, down.max(focused)),
            );
            icon(
                ui,
                "kd-search",
                search.left_center() + vec2(22., 0.),
                18.,
                c.muted,
            );
            clipped(
                ui,
                Rect::from_min_max(search.min + vec2(41., 0.), search.max - vec2(76., 0.)),
                &self.chrome.search,
                13.,
                false,
                c.muted,
            );
            let key = Rect::from_center_size(search.right_center() - vec2(41., 0.), vec2(56., 21.));
            ui.painter().rect_filled(key, 4, c.paper);
            outline(ui, key, 4, c.line);
            ui.painter().text(
                key.center(),
                Align2::CENTER_CENTER,
                if cfg!(target_os = "macos") {
                    "Cmd K"
                } else {
                    "Ctrl K"
                },
                FontId::monospace(12.),
                c.muted,
            );
        } else {
            icon(
                ui,
                "kd-search",
                search.center(),
                20. - down,
                c.muted.lerp_to_gamma(c.tone, hot.max(focused)),
            );
        }
        focus_ring(ui, &response, c.tone);
        let mark = self.chrome.brand.is_empty();
        let brand_font = if g.compact { 18. } else { 22. };
        let width = if mark {
            logo_width
        } else {
            (38. + text_width(ui, &self.chrome.brand, brand_font, true))
                .min((search.left() - x - 14.).max(38.))
        };
        let brand = block(x, width);
        let home = hit(ui, brand.expand(4.), "brand");
        focus_ring(ui, &home, c.tone);
        if home.clicked() {
            *link = Some(self.chrome.home.clone())
        }
        if mark {
            wordmark(
                ui,
                Rect::from_center_size(brand.center(), vec2(width, width * 544. / 1495.)),
            );
        } else {
            let image =
                Rect::from_center_size(brand.left_center() + vec2(15., 0.), Vec2::splat(30.));
            if let Some(bytes) = self.logo_bytes.clone() {
                egui::Image::from_bytes(
                    format!(
                        "bytes://brand-{:016x}/{}",
                        egui::Id::new((&self.file_path, &page.url)).value(),
                        self.chrome.logo
                    ),
                    bytes,
                )
                .fit_to_exact_size(image.size())
                .paint_at(ui, image);
            } else {
                paint_svg(
                    ui,
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32" fill="white"><path d="M2 6.5Q2 5 3.5 5l10.8 3v20L3.4 25Q2 24.6 2 23zM17 9 26 2V21L17 28Z"/><path d="M28.2 7.5 30 7v17l-10 3.8 8.2-6z" opacity=".52"/></svg>"#,
                    image,
                    c.tone,
                );
            }
            clipped(
                ui,
                Rect::from_min_max(brand.min + vec2(38., 0.), brand.max),
                &self.chrome.brand,
                brand_font,
                true,
                c.ink,
            );
        }
        x += width + brand_gap;
        for (i, area) in self.chrome.areas.iter().enumerate() {
            let width = text_width(ui, &area.title, 14., true) + 16.;
            if x + width + 8. > search.left() {
                break;
            }
            let r = block(x, width);
            let resp = hit(ui, r, ("area", i));
            let current = motion(ui.ctx(), resp.id.with("current"), area.current, 0.16);
            let (hover, press) = feedback(&resp);
            if current.max(hover).max(press) > 0. {
                ui.painter().rect_filled(
                    r.shrink2(vec2(press, 2. + press)),
                    6,
                    c.paper
                        .lerp_to_gamma(c.hover, hover)
                        .lerp_to_gamma(c.tint, current.max(press)),
                );
            }
            focus_ring(ui, &resp, c.tone);
            label(
                ui,
                r.center(),
                Align2::CENTER_CENTER,
                &area.title,
                14.,
                area.current,
                c.muted
                    .lerp_to_gamma(c.ink, hover)
                    .lerp_to_gamma(c.tone, current),
            );
            if resp.clicked() {
                *link = Some(area.href.clone())
            }
            x += width
                + if i + 1 == self.chrome.areas.len() {
                    brand_gap
                } else {
                    4.
                };
        }
        if !self.chrome.docs.is_empty() && x + brand_gap + 42. < search.left() {
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(x, mid - 10.), vec2(1., 20.)),
                0,
                c.paper.lerp_to_gamma(c.muted, 0.25),
            );
            clipped(
                ui,
                block(x + brand_gap, search.left() - x - brand_gap - 8.),
                &self.chrome.docs,
                if w <= 450. {
                    13.
                } else if g.compact {
                    14.
                } else {
                    16.
                },
                true,
                c.ink,
            );
        }
        if g.head > height + 1. {
            line(height);
            let mobile = Rect::from_min_size(pos2(0., height + 1.), vec2(w, 43.));
            let a = mobile.left_center() + vec2(g.left, 0.);
            let caption = text_width(ui, &self.chrome.toc, 13., false).min(mobile.width() * 0.38);
            let title =
                |x, width| Rect::from_min_size(pos2(x, mobile.top()), vec2(width, mobile.height()));
            clipped(ui, title(a.x, caption), &self.chrome.toc, 13., false, c.ink);
            let current = article
                .active_heading()
                .and_then(|id| article.headings().iter().find(|p| p.0 == id))
                .or(article.headings().first());
            if let Some((_, name, _)) = current {
                let x = a.x + caption + 10.;
                clipped(ui, title(x, g.right - x - 24.), name, 13., true, c.tone);
            }
            let button = hit(ui, mobile, "mobile-toc");
            focus_ring(ui, &button, c.tone);
            let open = motion(
                ui.ctx(),
                button.id.with("reveal"),
                Popup::menu(&button).is_open(),
                0.18,
            );
            chevron(ui, pos2(g.right - 8., a.y), c, open);
            Popup::menu(&button).width(w).show(|ui| {
                ui.set_width(w - 24.);
                egui::ScrollArea::vertical()
                    .max_height(ui.ctx().screen_rect().height() * 0.56)
                    .show(ui, |ui| {
                        if outline_items(ui, article, c, anchor, &mut self.chrome.outline_layout) {
                            ui.close()
                        }
                    });
            });
        }
        ui.painter().rect_filled(
            Rect::from_min_size(pos2(0., g.head - 2.), vec2(self.progress * w, 2.)),
            0,
            c.tone,
        );
        if let Some((notice, at)) = &self.notice {
            let elapsed = at.elapsed().as_secs_f32();
            if elapsed >= 1.7 {
                self.notice = None;
                return;
            }
            let ctx = ui.ctx();
            let fade = if ui.style().animation_time > 0. {
                0.16
            } else {
                0.
            };
            let t = if elapsed < fade || elapsed > 1.7 - fade {
                ctx.request_repaint();
                1. - (1. - elapsed.min(1.7 - elapsed) / fade).powi(3)
            } else {
                ctx.request_repaint_after(Duration::from_secs_f32(1.7 - fade - elapsed));
                1.
            };
            let center = ctx.screen_rect().center_bottom() - vec2(0., 32. + 9. * t);
            let size = vec2(text_width(ui, notice, 13., true) + 32., 36.);
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                ui.id().with("notice"),
            ));
            painter.rect_filled(
                Rect::from_center_size(center, size),
                9,
                c.ink.gamma_multiply(t),
            );
            painter.text(
                center,
                Align2::CENTER_CENTER,
                notice,
                font(13., true),
                c.paper.gamma_multiply(t),
            );
        }
    }
}
