use super::*;
use egui::{Align2, Pos2, Rect, Response, Sense, Stroke, StrokeKind};
include!(concat!(env!("OUT_DIR"), "/icons.rs"));

#[derive(Copy, Clone)]
pub struct Colors {
    pub ink: Color32,
    pub muted: Color32,
    pub paper: Color32,
    pub side: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub tone: Color32,
    pub tint: Color32,
    pub ok: Color32,
    pub alert: Color32,
}
pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
pub fn palette(dark: bool) -> Colors {
    let c = |l, u| rgb(if dark { u } else { l });
    Colors {
        ink: c(0x18191c, 0xecf0f6),
        muted: c(0x5f626b, 0xabb6c8),
        paper: c(0xffffff, 0x11141a),
        side: c(0xf6f7f9, 0x1b1f28),
        hover: c(0xf6f7f9, 0x1b1f28),
        line: c(0xe7e8eb, 0x303541),
        tone: c(0x2059ba, 0x99baff),
        tint: c(0xe8effc, 0x203252),
        ok: c(0x157451, 0x7fddbb),
        alert: c(0xa03920, 0xffae91),
    }
}
pub fn colors(ui: &egui::Ui) -> Colors {
    palette(ui.visuals().dark_mode)
}
pub fn feedback(response: &Response) -> (f32, f32) {
    let ctx = &response.ctx;
    (
        motion(
            ctx,
            response.id.with("hot"),
            response.hovered() || response.has_focus(),
            0.14,
        ),
        motion(
            ctx,
            response.id.with("down"),
            response.is_pointer_button_down_on(),
            0.08,
        ),
    )
}
/// Custom-painted controls need a keyboard cue distinct from their selected
/// background. Keep it inside the hit area so popup and scroll clips retain it.
pub fn focus_ring(ui: &egui::Ui, response: &Response, tone: Color32) {
    if response.enabled() && response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.shrink(1.),
            6,
            Stroke::new(2_f32, tone),
            StrokeKind::Inside,
        );
    }
}
pub fn motion(ctx: &egui::Context, id: egui::Id, on: bool, seconds: f32) -> f32 {
    if ctx.style().animation_time == 0. {
        return if on { 1. } else { 0. };
    }
    let t = ctx.animate_bool_with_time(id, on, seconds);
    t * t * (3. - 2. * t)
}

/// Fade only when a document or view changes, never during typing and scrolling.
pub fn enter(ui: &mut egui::Ui, slot: &str, key: impl std::hash::Hash) {
    if ui.style().animation_time == 0. {
        return;
    }
    let ctx = ui.ctx();
    let id = ui.make_persistent_id(slot);
    let now = ctx.input(|i| i.time);
    let key = egui::Id::new(key);
    let start = ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(id, || (key, now - 1.));
        if state.0 != key {
            *state = (key, now)
        }
        state.1
    });
    let t = ((now - start) / 0.16).clamp(0., 1.) as f32;
    if t < 1. {
        ctx.request_repaint();
        ui.set_opacity(1. - 0.38 * (1. - t).powi(3));
    }
}
pub fn font(size: f32, bold: bool) -> FontId {
    FontId::new(
        size,
        if bold {
            FontFamily::Name("bold".into())
        } else {
            FontFamily::Proportional
        },
    )
}
pub fn label(
    ui: &egui::Ui,
    pos: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    bold: bool,
    color: Color32,
) {
    ui.painter().text(pos, align, text, font(size, bold), color);
}
pub fn text_width(ui: &egui::Ui, text: &str, size: f32, bold: bool) -> f32 {
    ui.painter()
        .layout_no_wrap(text.into(), font(size, bold), Color32::WHITE)
        .size()
        .x
}
pub fn paint_svg(ui: &egui::Ui, svg: &str, rect: Rect, color: Color32) {
    use std::hash::{Hash, Hasher};
    let mut id = std::collections::hash_map::DefaultHasher::new();
    svg.hash(&mut id);
    egui::Image::from_bytes(
        format!("bytes://tora-{:x}.svg", id.finish()),
        svg.as_bytes().to_vec(),
    )
    .fit_to_exact_size(rect.size())
    .tint(color)
    .paint_at(ui, rect);
}
pub fn wordmark(ui: &egui::Ui, rect: Rect) {
    let data = include_str!("../../../../design/brand/tora-logo.svg").replace("#111317", "#ffffff");
    paint_svg(
        ui,
        &data,
        rect,
        rgb(if ui.visuals().dark_mode {
            0xf6f7f8
        } else {
            0x111317
        }),
    );
}
pub fn icon(ui: &egui::Ui, name: &str, center: Pos2, size: f32, color: Color32) {
    let path = path_for(name);
    if path.is_empty() {
        return;
    }
    let stroke = match name {
        "bold" => 2.5,
        "kd-more" => 3.,
        "kd-menu" => 2.2,
        _ => 1.7,
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="white" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"><path d="{path}"/></svg>"#
    );
    paint_svg(
        ui,
        &svg,
        Rect::from_center_size(center, Vec2::splat(size)),
        color,
    )
}
pub fn icon_button(ui: &mut egui::Ui, name: &str, tip: &str, active: bool) -> Response {
    let c = colors(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
    let response = response
        .on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), tip)
    });
    let (hover, press) = feedback(&response);
    let selected = motion(ui.ctx(), response.id.with("selected"), active, 0.15);
    let tint = selected.max(press);
    if tint > 0. || hover > 0. {
        ui.painter().rect_filled(
            rect.shrink(press),
            6,
            c.hover
                .lerp_to_gamma(c.tint, tint)
                .lerp_to_gamma(c.tone, 0.12 * press)
                .gamma_multiply(hover.max(tint)),
        );
    }
    focus_ring(ui, &response, c.tone);
    icon(
        ui,
        name,
        rect.center(),
        17. - press,
        c.muted
            .lerp_to_gamma(c.ink, hover)
            .lerp_to_gamma(c.tone, tint),
    );
    response
}
pub fn theme_button(ui: &mut egui::Ui) {
    let name = if ui.visuals().dark_mode {
        "kd-dark"
    } else {
        "kd-light"
    };
    let response = icon_button(ui, name, "화면 테마", false);
    egui::Popup::menu(&response).show(|ui| {
        ui.set_min_width(188.);
        for (mode, name) in [
            (egui::ThemePreference::System, "시스템 설정"),
            (egui::ThemePreference::Light, "라이트"),
            (egui::ThemePreference::Dark, "다크"),
        ] {
            if ui
                .selectable_label(ui.ctx().options(|o| o.theme_preference == mode), name)
                .clicked()
            {
                ui.ctx().set_theme(mode);
                ui.close();
            }
        }
        ui.separator();
        super::motion::preference(ui, "ko");
    });
}
pub fn outline(ui: &egui::Ui, rect: Rect, radius: u8, color: Color32) {
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(1.0f32, color), StrokeKind::Inside);
}
