//! Shared measurements and controls for the editor and its dialogs.
use super::*;

// Mirror editor-frame.css. Only live mode needs space to the left for
// the 24 px add-paragraph button and 11 px of clearance.
pub fn document_bounds(frame: Rect, live: bool) -> Rect {
    let width = frame.width();
    let gutter = (width * 0.05)
        .clamp(if live { 36. } else { 18. }, 40.)
        .max((width - 740.) * 0.5);
    let mut page = frame.shrink2(vec2(gutter, 0.));
    page.min.y += if width <= 480. { 16. } else { 24. };
    page
}

pub fn child(ui: &mut Ui, rect: Rect, salt: impl std::hash::Hash) -> Ui {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(salt)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    child.shrink_clip_rect(rect);
    child.spacing_mut().item_spacing = Vec2::ZERO;
    child
}

pub fn clipped(ui: &Ui, rect: Rect, text: &str, size: f32, bold: bool, ink: Color32) {
    if rect.width() < 1. || !ui.is_rect_visible(rect) {
        return;
    }
    // Let the painter tint the cached glyphs without laying out the label
    // again for every intermediate color in a transition.
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        font(size, bold),
        Color32::PLACEHOLDER,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let galley = ui.fonts(|fonts| fonts.layout_job(job));
    let pos = pos2(rect.left(), rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(pos, galley, ink);
}

pub fn line(ui: &Ui, row: Rect) {
    ui.painter().hline(
        row.x_range(),
        row.bottom() - 0.5,
        Stroke::new(1.0_f32, colors(ui).line),
    );
}

pub fn glyph(
    ui: &mut Ui,
    name: &str,
    tip: &str,
    center: egui::Pos2,
    active: bool,
    enabled: bool,
) -> bool {
    let mut slot = child(
        ui,
        Rect::from_center_size(center, vec2(30., 30.)),
        ("icon", name),
    );
    if !enabled {
        slot.disable();
    }
    icon_button(&mut slot, name, tip, active).clicked()
}

pub fn dialog(ctx: &egui::Context, salt: &str, pad: i8) -> egui::Modal {
    egui::Modal::new(Id::new(salt))
        .backdrop_color(Color32::from_rgba_unmultiplied(8, 14, 28, 102))
        .frame(
            egui::Frame::window(&ctx.style())
                .corner_radius(13)
                .inner_margin(pad),
        )
}

pub fn field_title(ui: &mut Ui, title: &str) {
    let c = colors(ui);
    ui.add_space(16.);
    ui.label(RichText::new(title).color(c.ink).font(font(13., true)));
    ui.add_space(5.);
}

pub fn input(ui: &mut Ui, text: &mut String, hint: &str, limit: usize) -> egui::Response {
    let c = colors(ui);
    let id = ui.next_auto_id().with("field");
    let field = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(10, 8))
        .fill(c.paper)
        .stroke(Stroke::new(1.0_f32, Color32::TRANSPARENT))
        .corner_radius(6)
        .show(ui, |ui| {
            ui.add(
                TextEdit::singleline(text)
                    .font(font(14., false))
                    .margin(0)
                    .id(id)
                    .frame(false)
                    .text_color(c.ink)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY)
                    .char_limit(limit),
            )
        });
    input_border(ui, &field.inner, field.response.rect, 6, c);
    field.inner
}

fn input_border(ui: &Ui, field: &egui::Response, rect: Rect, radius: u8, c: Colors) -> f32 {
    if !ui.is_rect_visible(rect) {
        return 0.;
    }
    let hover = motion(
        ui.ctx(),
        field.id.with("border-hover"),
        ui.rect_contains_pointer(rect),
        0.1,
    );
    let focus = motion(
        ui.ctx(),
        field.id.with("border-focus"),
        field.has_focus(),
        0.14,
    );
    outline(
        ui,
        rect,
        radius,
        c.line
            .lerp_to_gamma(c.muted, 0.34 * hover)
            .lerp_to_gamma(c.tone, focus),
    );
    focus
}

/// Keep the clear button out of the text edit's hit area. Clicking it resets
/// filtering and scroll position just like deleting the query by hand.
pub fn search_field(
    ui: &mut Ui,
    rect: Rect,
    query: &mut String,
    hint: &str,
    clear: &str,
    c: Colors,
) -> egui::Response {
    ui.painter().rect_filled(rect, 7, c.paper);
    let large = rect.height() >= 40.;
    let id = ui.id().with("search-field");
    let mut bounds = rect;
    if !query.is_empty() {
        bounds.max.x -= rect.height();
    }
    let mut input = child(ui, bounds, "search-input");
    let mut field = input.add(
        TextEdit::singleline(query)
            .id(id)
            .hint_text(hint)
            .font(font(if large { 15. } else { 13. }, false))
            .desired_width(f32::INFINITY)
            .min_size(bounds.size())
            .vertical_align(Align::Center)
            .frame(false)
            .text_color(c.ink)
            .margin(egui::Margin {
                left: if large { 40 } else { 34 },
                right: 4,
                top: 0,
                bottom: 0,
            }),
    );
    if !query.is_empty() {
        let center = rect.right_center() - vec2(rect.height() * 0.5, 0.);
        let mut slot = child(
            ui,
            Rect::from_center_size(center, Vec2::splat(30.)),
            "clear-search",
        );
        if icon_button(&mut slot, "close", clear, false).clicked() {
            query.clear();
            field.mark_changed();
            field.request_focus();
            ui.ctx().request_repaint();
        }
    }
    let focus = input_border(ui, &field, rect, 7, c);
    icon(
        ui,
        "search",
        rect.left_center() + vec2(rect.height() * 0.5, 0.),
        17.,
        c.muted.lerp_to_gamma(c.tone, focus),
    );
    field
}

/// Keep the platform's keyboard focus and selection styling on popup rows.
pub(super) fn option_feedback(ui: &Ui, row: &egui::Response) {
    if !row.enabled() || !ui.is_rect_visible(row.rect) {
        return;
    }
    let (hot, pressed) = feedback(row);
    if hot > 0. || pressed > 0. {
        ui.painter().rect_filled(
            row.rect,
            6,
            colors(ui).tone.gamma_multiply(0.06 * hot + 0.08 * pressed),
        );
    }
}

pub fn button(ui: &mut Ui, name: &str, glyph: &str, main: bool, enabled: bool) -> bool {
    let c = colors(ui);
    let text = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font(14., main), Color32::PLACEHOLDER);
    let glyph_width = if glyph.is_empty() { 0. } else { 23. };
    let width = text.size().x + glyph_width + if main { 28. } else { 14. };
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, 34.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if !ui.is_rect_visible(rect) {
        return enabled && response.clicked();
    }
    let (hover, press) = if enabled {
        feedback(&response)
    } else {
        (0., 0.)
    };
    let available = motion(ui.ctx(), response.id.with("enabled"), enabled, 0.13);
    let ink = if main {
        Color32::WHITE
    } else {
        c.muted
            .lerp_to_gamma(c.ink, hover)
            .lerp_to_gamma(c.tone, press)
    };
    if main || hover > 0. || press > 0. {
        let fill = if main {
            let (rest, hot) = if name == "목록에서 삭제" {
                (rgb(0xad3728), rgb(0x922619))
            } else {
                (BLUE, rgb(0x164b9f))
            };
            rest.lerp_to_gamma(hot, hover)
                .lerp_to_gamma(Color32::BLACK, 0.1 * press)
                .gamma_multiply(0.55 + 0.45 * available)
        } else {
            c.hover
                .lerp_to_gamma(c.tint, press)
                .gamma_multiply(hover.max(press))
        };
        ui.painter().rect_filled(rect.shrink(0.75 * press), 6, fill);
    }
    if !glyph.is_empty() {
        icon(
            ui,
            glyph,
            rect.left_center() + vec2(if main { 22.5 } else { 15.5 }, 0.),
            17.,
            ink,
        );
    }
    ui.painter().galley(
        rect.center() + vec2(glyph_width * 0.5, 0.) - text.size() * 0.5,
        text,
        ink,
    );
    if enabled {
        focus_ring(ui, &response, if main { Color32::WHITE } else { c.tone });
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    } else {
        false
    }
}

pub fn actions(ui: &mut Ui, name: &str, enabled: bool) -> (bool, bool) {
    ui.add_space(24.);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 34.),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            (
                button(ui, name, "", true, enabled),
                button(ui, "취소", "", false, true),
            )
        },
    )
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};

    #[test]
    fn search_clear_restores_focus_and_notifies_filters() {
        for (width, height) in [(188., 36.), (604., 44.)] {
            let ctx = egui::Context::default();
            setup(&ctx);
            ctx.style_mut(|s| s.animation_time = 0.);
            let bounds = Rect::from_min_size(pos2(16., 16.), vec2(width, height));
            let pos = bounds.right_center() - vec2(height / 2., 0.);
            let frame = |query: &mut String, events| {
                let mut changed = false;
                let _ = ctx.run(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let c = colors(ui);
                            let field = search_field(ui, bounds, query, "Find", "Clear", c);
                            changed |= field.changed();
                        });
                    },
                );
                changed
            };
            let mut query = "파일 이름".to_owned();
            frame(&mut query, vec![]);
            for pressed in [true, false] {
                let changed = frame(
                    &mut query,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                assert_eq!(changed, !pressed);
            }
            assert!(query.is_empty());
            assert!(frame(&mut query, vec![Event::Text("next".into())]));
            assert_eq!(query, "next");
        }
    }
}
