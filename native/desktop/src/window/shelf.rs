//! Native counterpart to web/studio.html and web/studio.css.
use super::design::*;
use super::header::surface;
use super::*;
use egui::{pos2, vec2, Align2, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder};

// Web order is independent of the desktop command's template indices.
const CARDS: [(&str, &str, &str); 7] = [
    ("blank", "file", "위키 이름과 빈 페이지 한 장"),
    ("plain", "list", "한 장으로 끝나는 이용 안내"),
    ("web", "web", "구성원 초대와 권한 관리"),
    ("desktop", "desktop", "운영체제와 CPU별 설치 안내"),
    ("game", "game", "플레이어와 서버 운영자별 명령어"),
    ("sdk", "code", "JavaScript와 Python 코드 예제"),
    ("interactive", "tune", "프레임 설정을 조작하고 결과 확인"),
];

fn row(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_space(vec2(ui.available_width(), height)).1
}

fn button(ui: &Ui, rect: Rect, id: impl std::hash::Hash, name: &str) -> Response {
    let response = ui
        .interact(rect, ui.make_persistent_id(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    let ring = motion(
        ui.ctx(),
        response.id.with("focus-ring"),
        response.has_focus() && !response.hovered(),
        0.11,
    );
    if ring > 0. {
        ui.painter().rect_stroke(
            rect.expand(1. + ring),
            9.,
            (2., colors(ui).tone.gamma_multiply(ring)),
            StrokeKind::Outside,
        );
    }
    response
}

fn title(ui: &mut Ui, text: &str) {
    let area = row(ui, 33.6);
    label(
        ui,
        area.left_center(),
        Align2::LEFT_CENTER,
        text,
        24.,
        true,
        colors(ui).ink,
    );
}

fn top_link(ui: &Ui, rect: Rect, glyph: &str, name: &str, trailing: bool) -> bool {
    let response = ui
        .interact(
            rect,
            ui.make_persistent_id(("shelf-link", glyph)),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    let color = surface(ui, rect, &response);
    let y = rect.center().y;
    icon(
        ui,
        glyph,
        pos2(
            if trailing {
                rect.right() - 15.5
            } else {
                rect.left() + 15.5
            },
            y,
        ),
        17.,
        color,
    );
    label(
        ui,
        pos2(rect.left() + if trailing { 7. } else { 30. }, y),
        Align2::LEFT_CENTER,
        name,
        13.,
        false,
        color,
    );
    response.clicked()
}

fn card(ui: &Ui, rect: Rect, glyph: &str, name: &str, note: &str, checked: bool) -> bool {
    let c = colors(ui);
    let response = button(ui, rect, ("shelf-card", glyph), name);
    let (hover, press) = feedback(&response);
    let t = motion(ui.ctx(), response.id.with("selected"), checked, 0.16);
    let base = c.paper.lerp_to_gamma(c.side, hover);
    let edge = c
        .line
        .lerp_to_gamma(c.tone, 0.28 * hover)
        .lerp_to_gamma(c.tone, t);
    // Animate the surface only. Text and the hit rectangle stay put.
    ui.painter().rect(
        rect.shrink(press),
        10.,
        base.lerp_to_gamma(c.tint, 0.55 * t + 0.35 * press),
        Stroke::new(1. + 0.5 * t, edge),
        StrokeKind::Inside,
    );
    let origin = rect.min;
    let wide = rect.height() < 100.;
    icon(
        ui,
        glyph,
        origin + vec2(27.5, if wide { rect.height() / 2. } else { 27.5 }),
        21.,
        c.muted
            .lerp_to_gamma(c.tone, hover * 0.65)
            .lerp_to_gamma(c.tone, t),
    );
    {
        let center = rect.right_top() + vec2(-24.5, if wide { rect.height() / 2. } else { 24.5 });
        let (base, edge) = if ui.visuals().dark_mode {
            (Color32::from_gray(59), Color32::from_gray(132))
        } else {
            (Color32::WHITE, Color32::from_gray(122))
        };
        ui.painter().circle(
            center,
            7. - 0.6 * press,
            base,
            (1., edge.lerp_to_gamma(c.tone, t.max(0.55 * hover))),
        );
        if t > 0. {
            ui.painter()
                .circle_filled(center, 4.5 * t, c.tone.gamma_multiply(t));
        }
    }
    label(
        ui,
        origin
            + if wide {
                vec2(50., 23.)
            } else {
                vec2(17., 66.25)
            },
        Align2::LEFT_CENTER,
        name,
        15.,
        true,
        c.ink.lerp_to_gamma(c.tone, t),
    );
    label(
        ui,
        origin
            + if wide {
                vec2(50., 47.)
            } else {
                vec2(17., 91.8)
            },
        Align2::LEFT_CENTER,
        note,
        12.,
        false,
        c.muted,
    );
    response.clicked()
}

fn templates(ui: &mut Ui, starter: &mut Starter) {
    let legend = row(ui, 19.5);
    label(
        ui,
        legend.left_center(),
        Align2::LEFT_CENTER,
        "템플릿",
        13.,
        true,
        colors(ui).ink,
    );
    ui.add_space(9.);
    let grid = row(ui, 2. * 128.1 + 70.);
    let width = (grid.width() - 20.) / 3.;
    for (n, (slug, glyph, note)) in CARDS.into_iter().enumerate() {
        let Some(index) = TEMPLATES.iter().position(|(id, _)| *id == slug) else {
            continue;
        };
        let offset = vec2((n % 3) as f32 * (width + 10.), (n / 3) as f32 * 128.1);
        let size = if slug == "interactive" {
            vec2(grid.width(), 70.)
        } else {
            vec2(width, 118.1)
        };
        let rect = Rect::from_min_size(grid.min + offset, size);
        if card(
            ui,
            rect,
            glyph,
            TEMPLATES[index].1,
            note,
            index == starter.template,
        ) {
            starter.template = index;
        }
    }
}

fn locale_select(ui: &Ui, area: Rect, selected: &mut usize) {
    const LOCALES: [&str; 3] = ["한국어", "English", "日本語"];
    let c = colors(ui);
    let response = button(ui, area, "shelf-language", "문서 언어");
    let popup = egui::Popup::menu(&response).width(area.width());
    let (hover, press) = feedback(&response);
    let open = motion(ui.ctx(), response.id.with("open"), popup.is_open(), 0.13);
    let outline = c.line.lerp_to_gamma(c.tone, hover.max(open));
    ui.painter()
        .rect_stroke(area, 8., (1. + 0.5 * open, outline), StrokeKind::Inside);
    label(
        ui,
        area.left_center() + vec2(15., 0.),
        Align2::LEFT_CENTER,
        LOCALES[*selected],
        14.,
        false,
        c.ink,
    );
    icon(
        ui,
        "down",
        area.right_center() + vec2(-10., press + open),
        15.,
        c.ink.lerp_to_gamma(c.tone, open),
    );
    popup.show(|ui| {
        for (i, language) in LOCALES.into_iter().enumerate() {
            if ui.selectable_value(selected, i, language).clicked() {
                ui.close();
            }
        }
    });
}

fn create_form(ui: &mut Ui, starter: &mut Starter) -> bool {
    let c = colors(ui);
    title(ui, "새 위키 만들기");
    ui.add_space(24.);
    templates(ui, starter);
    ui.add_space(28.);
    let captions = row(ui, 19.5);
    ui.add_space(8.);
    let fields = row(ui, 42.);
    let submit = Rect::from_min_size(fields.right_top() - vec2(138., 0.), vec2(138., 42.));
    let locale = Rect::from_min_size(submit.min - vec2(144., 0.), vec2(132., 42.));
    let input = Rect::from_min_max(fields.min, locale.left_bottom() - vec2(12., 0.));
    label(
        ui,
        captions.left_center(),
        Align2::LEFT_CENTER,
        "위키 이름",
        13.,
        true,
        c.ink,
    );
    label(
        ui,
        pos2(locale.left(), captions.center().y),
        Align2::LEFT_CENTER,
        "문서 언어",
        13.,
        true,
        c.ink,
    );

    let name = ui.place(
        input,
        TextEdit::singleline(&mut starter.name)
            .id_salt("shelf-title")
            .font(font(14., false))
            .text_color(c.ink)
            .hint_text(
                RichText::new("프로젝트 이름")
                    .font(font(14., false))
                    .color(c.muted),
            )
            .frame(false)
            .char_limit(120)
            .margin(egui::Margin::symmetric(12, 0))
            .vertical_align(Align::Center)
            .min_size(input.size()),
    );
    let focus = motion(
        ui.ctx(),
        name.id.with("field-focus"),
        name.has_focus(),
        0.14,
    );
    let hover = motion(ui.ctx(), name.id.with("field-hover"), name.hovered(), 0.11);
    let outline = c.line.lerp_to_gamma(c.tone, focus.max(0.35 * hover));
    ui.painter()
        .rect_stroke(input, 8., (1. + 0.5 * focus, outline), StrokeKind::Inside);
    locale_select(ui, locale, &mut starter.locale);

    let create = button(ui, submit, "shelf-create", "위키 만들기");
    let (hover, press) = feedback(&create);
    let blue = BLUE
        .lerp_to_gamma(rgb(0x164b9f), hover)
        .lerp_to_gamma(rgb(0x113d85), press);
    ui.painter().rect_filled(submit.shrink(press), 8., blue);
    icon(
        ui,
        "plus",
        submit.left_center() + vec2(28.5, 0.),
        17.,
        Color32::WHITE,
    );
    label(
        ui,
        submit.left_center() + vec2(43., 0.),
        Align2::LEFT_CENTER,
        "위키 만들기",
        14.,
        true,
        Color32::WHITE,
    );
    if create.clicked() || (name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
        if !starter.name.trim().is_empty() {
            return true;
        }
        name.request_focus();
    }
    false
}

fn recent_text(ui: &Ui, pos: egui::Pos2, width: f32, text: String, bold: bool, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text,
        font(if bold { 14. } else { 12. }, bold),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(pos - vec2(0., galley.size().y * 0.5), galley, color);
}

fn shelf_note(ui: &mut Ui) {
    let note = row(ui, 22.1);
    let muted = colors(ui).muted;
    let content =
        "선택한 폴더에 tora.yml과 docs/를 만듭니다. 기존 위키는 폴더를 이 창에 끌어다 놓으세요.";
    icon(ui, "save", note.left_center() + vec2(8.5, 0.), 17., muted);
    label(
        ui,
        note.left_center() + vec2(26., 0.),
        Align2::LEFT_CENTER,
        content,
        13.,
        false,
        muted,
    );
}

impl App {
    fn shelf_bar(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let bar = row(ui, 69.);
        frame::bar(ui, bar);
        let inset = (bar.width() * 0.04).clamp(16., 56.);
        let y = bar.center().y - 0.5;
        let logo = Rect::from_center_size(pos2(bar.left() + inset + 39.85, y), vec2(79.7, 29.));
        wordmark(ui, logo);
        let x = logo.right() + 16.;
        ui.painter().vline(x, y - 10. ..=y + 10., (1., c.line));

        label(
            ui,
            pos2(x + 17., y),
            Align2::LEFT_CENTER,
            "데스크톱 편집기",
            15.,
            true,
            c.ink,
        );
        let guide =
            Rect::from_center_size(pos2(bar.right() - frame::WIDTH - 66., y), vec2(104., 30.));
        let right = guide.left() - 16.;
        let open = Rect::from_center_size(pos2(right - 49., y), vec2(98., 30.));
        if top_link(ui, open, "folder", "폴더 열기", false) {
            self.choose(ui.ctx(), false);
        }
        let right = open.left() - 12.;
        let theme = Rect::from_center_size(pos2(right - 15., y), vec2(30., 30.));
        theme_button(&mut ui.new_child(UiBuilder::new().max_rect(theme)));
        if top_link(ui, guide, "external", "사용 안내서", true) {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab("https://tora.kiba.red/docs/apps/"));
        }
        ui.painter()
            .hline(bar.x_range(), bar.bottom() - 0.5, (1., c.line));
    }

    fn recent_items(&mut self, ui: &mut Ui, height: f32) {
        if self.recent.is_empty() {
            return;
        }
        let c = colors(ui);
        title(ui, "내 위키");
        ui.add_space(12.);
        let mut forget = None;
        let mut open = None;
        egui::ScrollArea::vertical()
            .id_salt("shelf-recent")
            .max_height((height * 0.28).min(260.))
            .show(ui, |ui| {
                for (i, path) in self.recent.iter().enumerate() {
                    let line = row(ui, 50.).shrink2(vec2(3., 0.));
                    ui.painter()
                        .hline(line.x_range(), line.top() + 0.5, (1., c.line));
                    let area =
                        Rect::from_min_max(line.min + vec2(0., 5.), line.max - vec2(42., 4.));
                    let text = clean_path(path);
                    let name = path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| text.clone());
                    let response =
                        button(ui, area, ("shelf-recent", path), &name).on_hover_text(&text);
                    let folder = surface(ui, area, &response);
                    if response.clicked() {
                        open = Some(path.clone());
                    }
                    icon(
                        ui,
                        "folder",
                        area.left_center() + vec2(18.5, 0.),
                        17.,
                        folder,
                    );
                    let width = area.width() - 50.;
                    let left = area.left_center() + vec2(39., 0.);
                    recent_text(ui, left, width * 0.42 - 12., name, true, c.ink);
                    recent_text(
                        ui,
                        left + vec2(width * 0.42, 0.),
                        width * 0.58,
                        text,
                        false,
                        c.muted,
                    );
                    let remove =
                        Rect::from_center_size(line.right_center() - vec2(15., 0.), vec2(30., 30.));
                    if icon_button(
                        &mut ui.new_child(UiBuilder::new().max_rect(remove)),
                        "close",
                        "최근 목록에서만 제거",
                        false,
                    )
                    .clicked()
                    {
                        forget = Some(i);
                    }
                }
            });
        if let Some(i) = forget {
            let mut updated = self.recent.clone();
            updated.remove(i);
            match serde_json::to_vec(&updated)
                .map_err(std::io::Error::other)
                .and_then(|data| {
                    self.cache
                        .as_ref()
                        .map_or(Ok(()), |path| fs::write(path, data))
                }) {
                Ok(()) => self.recent = updated,
                Err(err) => self.error = format!("최근 목록을 저장할 수 없습니다. {err}"),
            }
        }
        if let Some(path) = open {
            self.open_editor(ui.ctx(), path, false)
        }
        ui.add_space(38.);
    }

    pub(super) fn manual_error(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let bounds = ui.available_rect_before_wrap();
        frame::bar(
            ui,
            Rect::from_min_size(bounds.min, vec2(bounds.width(), 60.)),
        );
        let inset = ((bounds.width() - 560.) * 0.5).max(24.);
        let mut retry = platform::refresh_pressed(ui.ctx());
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space((bounds.height() * 0.23).clamp(34., 180.));
            let area = ui.available_rect_before_wrap().shrink2(vec2(inset, 0.));
            ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                let header = row(ui, 29.);
                wordmark(ui, Rect::from_min_size(header.left_top(), vec2(79.7, 29.)));
                ui.add_space(22.);
                title(ui, "설명서를 열 수 없습니다");
                ui.add_space(6.);
                ui.label(
                    RichText::new("실행 파일 옆의 docs 폴더에서 첫 페이지를 확인하세요.")
                        .color(c.muted),
                );
                if let Ok(exe) = std::env::current_exe() {
                    ui.add_space(6.);
                    ui.monospace(clean_path(&exe.with_file_name("docs").join("index.md")));
                }
                ui.add_space(8.);
                ui.colored_label(c.alert, &self.error);
                ui.add_space(16.);
                retry |= ui
                    .add(
                        egui::Button::new(
                            RichText::new(if cfg!(target_os = "macos") {
                                "다시 읽기   Cmd+R"
                            } else {
                                "다시 읽기   F5"
                            })
                            .font(font(14., true))
                            .color(c.tone),
                        )
                        .fill(c.tint)
                        .min_size(vec2(124., 38.)),
                    )
                    .clicked();
            });
        });
        if retry {
            self.read_manual(ui.ctx());
        }
    }

    pub(super) fn home(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let height = ui.available_height();
        let bounds = ui.available_rect_before_wrap();
        ui.painter().rect_filled(bounds, 0., c.paper);
        self.shelf_bar(ui);

        egui::ScrollArea::vertical()
            .id_salt("shelf")
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ui.add_space((height * 0.09).clamp(36., 96.));
                let area = ui.available_rect_before_wrap();
                let inset = ((area.width() - 760.) * 0.5).max(20.);
                ui.scope_builder(
                    UiBuilder::new().max_rect(area.shrink2(vec2(inset, 0.))),
                    |ui| {
                        self.recent_items(ui, height);
                        if create_form(ui, &mut self.starter) {
                            self.choose(ui.ctx(), true);
                        }
                        ui.add_space(24.);
                        shelf_note(ui);
                        ui.add_space(40.);
                    },
                );
            });
        let drag = motion(
            ui.ctx(),
            ui.make_persistent_id("drop-project"),
            ui.input(|i| !i.raw.hovered_files.is_empty()),
            0.14,
        );
        if drag > 0. {
            ui.painter().rect_stroke(
                bounds.shrink(4. + 4. * drag),
                10.,
                (2., c.tone.gamma_multiply(drag)),
                StrokeKind::Inside,
            );
        }
    }
}
