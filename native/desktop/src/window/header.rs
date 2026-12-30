//! Shared Studio header geometry from web/editor.css and web/studio.css.
use super::{design::*, edit::Editor, workspace::Action, *};
use egui::{vec2, Align2, Rect, Sense, Ui};

fn bar_height(screen: Rect) -> f32 {
    if screen.width() <= 780. || screen.height() <= 540. {
        60.
    } else {
        71.
    }
}

fn hit(ui: &Ui, rect: Rect, key: &str) -> egui::Response {
    ui.interact(rect, ui.id().with(key), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
pub(super) fn surface(ui: &Ui, rect: Rect, response: &egui::Response) -> Color32 {
    let c = colors(ui);
    let (hover, press) = feedback(response);
    if hover > 0. || press > 0. {
        ui.painter().rect_filled(
            rect.shrink(press),
            6,
            c.hover
                .lerp_to_gamma(c.tint, press)
                .gamma_multiply(hover.max(press)),
        );
    }
    focus_ring(ui, response, c.tone);
    c.muted
        .lerp_to_gamma(c.ink, hover)
        .lerp_to_gamma(c.tone, press)
}
fn bar(
    ui: &mut Ui,
    edit: &mut Editor,
    s: &Session,
    sidebar: &mut bool,
    action: &mut Action,
) -> Result<()> {
    let c = colors(ui);
    let w = ui.available_width();
    let height = bar_height(ui.ctx().screen_rect());
    let (area, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    frame::bar(ui, area);
    let w = w - frame::WIDTH;
    let origin = area.left_top() + vec2(0., (height - 60.) * 0.5);
    let at = |x, y| origin + vec2(x, y);
    let row = |x, y, width, h| Rect::from_min_size(at(x, y), vec2(width, h));
    let small = w <= 940.;
    let compact = w < 745.;
    if !edit.modal_open() {
        for (key, layout) in [
            (egui::Key::Num1, 1),
            (egui::Key::Num2, 0),
            (egui::Key::Num3, 3),
            (egui::Key::Num4, 2),
        ] {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)) {
                edit.layout = layout;
            }
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Backslash)) {
            *sidebar = !*sidebar;
        }
    }
    ui.painter().rect_filled(
        Rect::from_min_size(area.left_bottom() - vec2(0., 1.), vec2(area.width(), 1.)),
        0,
        c.line,
    );
    let toggle = row(if compact { 7. } else { 12. }, 15., 31., 30.);
    let btn = hit(ui, toggle, "panel").on_hover_text(shortcut!("문서 목록  ", "\\"));
    if btn.clicked() {
        *sidebar = !*sidebar;
    }
    let panel_ink = surface(ui, toggle, &btn);
    let shown = motion(ui.ctx(), btn.id.with("expanded"), *sidebar, 0.18);
    icon(
        ui,
        "panel",
        toggle.center(),
        17.,
        panel_ink.lerp_to_gamma(c.tone, 0.45 * shown),
    );
    let h = if compact { 26. } else { 32. };
    let mark = row(
        if compact { 41. } else { 51. },
        30. - h * 0.5,
        h * 1495. / 544.,
        h,
    );
    let home = hit(ui, mark, "wordmark").on_hover_text("내 위키");
    surface(
        ui,
        mark.expand2(vec2(if compact { 1. } else { 4. }, 3.)),
        &home,
    );
    wordmark(ui, mark);
    if home.clicked() {
        *action = Action::Home;
    }
    let name = edit.project_label();
    let name_w = text_width(ui, name, 13., false).min((w * 0.5 - 392.).clamp(62., 196.));
    let shelf = row(
        mark.right() - origin.x + if compact { 6. } else { 12. },
        15.,
        if small { 31. } else { name_w + 59. },
        30.,
    );
    let response = hit(ui, shelf, "shelf").on_hover_text("내 위키");
    let project_ink = surface(ui, shelf, &response);
    if response.clicked() {
        *action = Action::Home;
    }
    icon(
        ui,
        "folder",
        shelf.left_center() + vec2(15.5, 0.),
        17.,
        project_ink,
    );
    if !small {
        edit::widgets::clipped(
            ui,
            Rect::from_min_max(shelf.min + vec2(30., 0.), shelf.max - vec2(24., 0.)),
            name,
            13.,
            false,
            project_ink,
        );
        icon(
            ui,
            "down",
            shelf.right_center() - vec2(14., 0.),
            14.,
            project_ink,
        );
    }
    let save_w = if compact { 36. } else { 88. };
    let width = if small { 31. } else { 124. };
    let save = row(w - save_w - 11., 13., save_w, 34.);
    let project = row(
        save.left() - origin.x - width - if compact { 3. } else { 8. },
        13.,
        width,
        34.,
    );
    let choices = [
        (1, "편집", "pen", 73., 51.),
        (0, "나란히", "split", 86., 64.),
        (3, "라이브", "live", 86., 64.),
        (2, "미리보기", "eye", 99., 77.),
    ];
    let total = if compact { 276. } else { 364. };
    let margin = shelf.right() - origin.x + 8.;
    let theme = row(project.left() - origin.x - 38., 15., 30., 30.);
    let actions_left = if theme.left() - origin.x >= margin + total + 8. {
        theme_button(&mut ui.new_child(egui::UiBuilder::new().max_rect(theme)));
        theme.left() - origin.x
    } else {
        project.left() - origin.x
    };
    let mut left = ((area.width() - total) * 0.5)
        .min(actions_left - total - 8.)
        .max(margin);
    let views = row(left, 10., total, 40.);
    ui.painter().rect_filled(views, 9, c.side);
    outline(ui, views, 9, c.line);
    left += 4.;
    let slots = choices.map(|(i, title, glyph, span, slim)| {
        let width = if compact { slim } else { span };
        let rect = row(left, 14., width, 32.);
        left += width + 4.;
        (i, title, glyph, rect)
    });
    let mut focused = None;
    for (idx, (i, title, glyph, rect)) in slots.iter().enumerate() {
        let response = hit(ui, *rect, glyph).on_hover_text(format!(
            "{title}  {}{}",
            shortcut!("", ""),
            idx + 1
        ));
        if response.clicked() {
            edit.layout = *i;
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                true,
                edit.layout == *i,
                title,
            )
        });
        let (hover, press) = feedback(&response);
        ui.painter().rect_filled(
            rect.shrink(press),
            6,
            c.tone.gamma_multiply(hover * 0.06 + press * 0.10),
        );
        if response.has_focus() {
            focused = Some(response);
        }
    }
    let target = slots.iter().find(|entry| entry.0 == edit.layout).unwrap().3;
    let key = ui.make_persistent_id(("view-switch", compact));
    let slide = |value, slot| {
        if ui.style().animation_time > 0. {
            ui.ctx()
                .animate_value_with_time(key.with(slot), value, 0.14)
        } else {
            value
        }
    };
    let active = Rect::from_min_size(
        egui::pos2(
            views.left() + slide(target.left() - views.left(), 0),
            target.top(),
        ),
        vec2(slide(target.width(), 1), target.height()),
    );
    ui.painter().rect_filled(active, 6, c.paper);
    if let Some(response) = focused {
        focus_ring(ui, &response, c.tone);
    }
    for (i, title, glyph, rect) in slots {
        let color = c.muted.lerp_to_gamma(
            c.tone,
            motion(ui.ctx(), key.with(("active", i)), edit.layout == i, 0.125),
        );
        if !compact {
            icon(ui, glyph, rect.left_center() + vec2(20., 0.), 17., color);
        }
        label(
            ui,
            rect.center() + vec2(if compact { 0. } else { 11.5 }, 0.),
            Align2::CENTER_CENTER,
            title,
            13.,
            edit.layout == i,
            color,
        );
    }
    let active = edit.dirty() && !edit.saving();
    let response = if active {
        hit(ui, save, "save")
    } else {
        ui.interact(save, ui.id().with("save"), Sense::hover())
    };
    let response = response.on_hover_text(if active {
        shortcut!("지금 저장  ", "S")
    } else {
        edit.save_status()
    });
    if active && response.clicked() {
        edit.save(s)?;
    }
    let t = motion(ui.ctx(), response.id.with("save-mode"), active, 0.13);
    let ink = c.muted.lerp_to_gamma(Color32::WHITE, t);
    let (hover, press) = feedback(&response);
    let fill = BLUE
        .lerp_to_gamma(rgb(0x164b9f), hover)
        .lerp_to_gamma(rgb(0x113d85), press);
    if t > 0. {
        ui.painter()
            .rect_filled(save.shrink(press), 6, fill.gamma_multiply(t));
    }
    let point = if compact {
        save.center()
    } else {
        save.left_center() + vec2(17.5, 0.)
    };
    let checked = motion(
        ui.ctx(),
        response.id.with("saved"),
        !active && !edit.saving(),
        0.16,
    );
    if edit.saving() && ui.style().animation_time > 0. {
        ui.put(
            Rect::from_center_size(point, Vec2::splat(14.)),
            egui::Spinner::new().size(14.).color(c.tone),
        );
    } else if active || edit.saving() {
        icon(ui, "save", point, 17., ink);
    } else if checked > 0. {
        // Trace the two strokes at the same speed, with no movement of the label.
        let start = point + vec2(-6., 0.);
        let turn = point + vec2(-2., 4.);
        let end = point + vec2(6., -4.);
        let points = if checked < 1. / 3. {
            vec![start, start.lerp(turn, 3. * checked)]
        } else {
            vec![start, turn, turn.lerp(end, (3. * checked - 1.) * 0.5)]
        };
        ui.painter()
            .add(egui::Shape::line(points, egui::Stroke::new(1.65_f32, c.ok)));
    }
    if !compact {
        label(
            ui,
            save.center() + vec2(9., 0.),
            Align2::CENTER_CENTER,
            if active {
                "저장"
            } else if edit.saving() {
                "저장 중"
            } else {
                "저장됨"
            },
            13.,
            active,
            ink,
        );
    }
    let menu = hit(ui, project, "project-menu").on_hover_text("원본 폴더 열기 및 내보내기");
    menu.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "프로젝트"));
    let popup = egui::Popup::menu(&menu);
    let (hover, press) = feedback(&menu);
    let open = motion(ui.ctx(), menu.id.with("open"), popup.is_open(), 0.14);
    let heat = hover.max(open).max(press);
    let pressed = project.shrink(press);
    if heat > 0. {
        ui.painter().rect_filled(
            pressed,
            6,
            c.hover
                .lerp_to_gamma(c.tint, open.max(press))
                .gamma_multiply(heat),
        );
    }
    if !small {
        outline(ui, pressed, 6, c.line.lerp_to_gamma(c.tone, 0.35 * heat));
        label(
            ui,
            project.left_center() + vec2(35., 0.),
            Align2::LEFT_CENTER,
            "프로젝트",
            13.,
            true,
            c.ink,
        );
        icon(
            ui,
            "down",
            project.right_center() - vec2(16., 0.),
            14.,
            c.muted,
        );
    }
    icon(
        ui,
        "projects",
        project.left_center() + vec2(if small { 15.5 } else { 20.5 }, press + open),
        17.,
        c.ink.lerp_to_gamma(c.tone, heat),
    );
    let mut reveal = false;
    focus_ring(ui, &menu, c.tone);
    let mut compare = false;
    let mut export = None;
    popup.show(|ui| {
        ui.set_min_width(173.);
        if ui
            .button("원본 폴더 열기")
            .on_hover_text(clean_path(&s.root))
            .clicked()
        {
            reveal = true;
            ui.close();
        }
        if ui.button("번역 및 버전 관리").clicked() {
            compare = true;
            ui.close();
        }
        ui.separator();
        for (label, web) in [("프로젝트 ZIP", false), ("웹 사이트 ZIP", true)] {
            if ui.button(label).clicked() {
                export = Some(web);
                ui.close();
            }
        }
    });
    if compare {
        edit.compare(s, ui.ctx())?;
    }
    if reveal {
        if vault::local(&s.root)? != s.root {
            return fail("프로젝트 폴더가 변경되었습니다. 다시 열어 주세요.");
        }
        #[cfg(windows)]
        platform::open(clean_path(&s.root))?;
        #[cfg(unix)]
        platform::open(&s.root)?;
    }
    if let Some(web) = export {
        edit.export(s, web)?;
    }
    Ok(())
}
pub(super) fn show(
    ctx: &egui::Context,
    edit: &mut Editor,
    s: &Session,
    sidebar: &mut bool,
    query: &mut String,
    action: &mut Action,
    error: &mut String,
) -> Result<()> {
    let screen = ctx.screen_rect();
    let overlay = screen.width() <= 1023.;
    let id = egui::Id::new("editor-overlay");
    {
        // The desktop panel and the narrow overlay have separate open states.
        let key = id.with("breakpoint");
        if ctx
            .data(|d| d.get_temp::<bool>(key))
            .is_some_and(|prev| prev != overlay)
        {
            *sidebar = !overlay;
        }
        ctx.data_mut(|d| d.insert_temp(key, overlay));
    }
    let panel = egui::TopBottomPanel::top("studio-header")
        .exact_height(bar_height(screen))
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill));
    if let Err(e) = panel
        .show(ctx, |ui| bar(ui, edit, s, sidebar, action))
        .inner
    {
        *error = e.to_string();
    }
    let width = (screen.width() * 0.17).clamp(224., 284.).round();
    let c = palette(ctx.style().visuals.dark_mode);
    let reveal = motion(ctx, id.with(("drawer", overlay)), *sidebar, 0.19);
    if reveal > 0. && !overlay {
        egui::SidePanel::left("studio-library")
            .exact_width((width * reveal).max(1.))
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(c.paper))
            .show(ctx, |ui| {
                ui.painter().vline(
                    ui.max_rect().right() - 0.5,
                    ui.max_rect().y_range(),
                    (1_f32, c.line),
                );
                let visible = ui.max_rect();
                let full = Rect::from_min_size(
                    visible.right_top() - vec2(width, 0.),
                    vec2(width, visible.height()),
                );
                let mut rail = ui.new_child(egui::UiBuilder::new().max_rect(full));
                rail.set_clip_rect(visible);
                edit.sidebar(&mut rail, s, query)
            })
            .inner?;
    }
    edit.body(ctx, s, error)?;
    if reveal > 0. && overlay {
        if !edit.modal_open() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            *sidebar = false;
        }
        let bounds = Rect::from_min_max(screen.min + vec2(0., bar_height(screen)), screen.max);
        let side_width = 300_f32.min(screen.width() * 0.85);
        let before = edit.file.clone();
        egui::Area::new(id)
            .order(egui::Order::Middle)
            .fade_in(false)
            .fixed_pos(bounds.min)
            .movable(false)
            .show(ctx, |ui| {
                ui.set_min_size(bounds.size());
                let side = Rect::from_min_size(
                    bounds.min - vec2((1. - reveal) * side_width, 0.),
                    vec2(side_width, bounds.height()),
                );
                ui.painter().rect_filled(
                    bounds,
                    0,
                    Color32::from_black_alpha((reveal * 78.) as u8),
                );
                ui.painter().rect_filled(side, 0, c.paper);
                if hit(
                    ui,
                    Rect::from_min_max(side.right_top(), bounds.max),
                    "shade",
                )
                .clicked()
                {
                    *sidebar = false;
                }
                ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
                    edit.sidebar(ui, s, query)
                })
                .inner
            })
            .inner?;
        if edit.file != before || edit.modal_open() {
            *sidebar = false;
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn live_tab_and_keyboard_work_on_both_sides_of_the_breakpoint() -> Result<()> {
    use egui::{pos2, Event, Key, Modifiers, PointerButton, RawInput};
    let root = crate::test_folder()?;
    create(root.path(), "blank", "탭 테스트", "ko")?;
    let session = Session::open(Mode::Editor, root.path())?;
    let ctx = egui::Context::default();
    setup(&ctx);
    let mut edit = Editor::new(&session, &ctx)?;
    for (width, x, theme_x) in [
        (1290., 690., 1036. - frame::WIDTH),
        (760., 400., if cfg!(windows) { 524. } else { 599. }),
    ] {
        let mut open = false;
        let mut draw = |events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 600.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::TopBottomPanel::top("studio-header")
                    .frame(egui::Frame::new())
                    .exact_height(60.)
                    .show(ctx, |ui| {
                        bar(ui, &mut edit, &session, &mut open, &mut Action::Stay).unwrap();
                    });
            });
            (edit.layout, open)
        };
        draw(vec![]);
        let pos = pos2(x, 30.);
        for pressed in [true, false] {
            draw(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        assert_eq!(draw(vec![]), (3, false));
        let mut shortcut = |key| {
            draw(
                [true, false]
                    .map(|pressed| Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Modifiers::COMMAND,
                    })
                    .to_vec(),
            )
        };
        assert_eq!(shortcut(Key::Num4), (2, false));
        assert_eq!(shortcut(Key::Num1), (1, false));
        assert_eq!(shortcut(Key::Num3), (3, false));
        assert_eq!(shortcut(Key::Num2), (0, false));
        assert_eq!(shortcut(Key::Backslash), (0, true));
        let pos = pos2(theme_x, 30.);
        for pressed in [true, false] {
            draw(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        assert!(egui::Popup::is_any_open(&ctx));
        egui::Popup::close_all(&ctx);
    }
    Ok(())
}
