//! Common window controls for the editor, start screen, manual and load states.
//! Only the empty parts of the top bar drag. The system performs the actual
//! move/resize and tracks maximized state, including Windows snap and Alt+F4.
use super::{design::*, *};
use egui::{
    pos2, vec2, CursorIcon, Id, PointerButton, Pos2, Rect, ResizeDirection as Edge, Sense, Stroke,
    StrokeKind, Ui, ViewportCommand as Window,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::{
        Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND},
        Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn},
    },
};

pub(super) const WIDTH: f32 = 132.;
const BUTTON: f32 = 39.;
const BORDER: f32 = 5.;
// Match Windows 11 top-level windows. DWM draws the native edge, and the
// inner stroke and the fallback region follow the same radius at every DPI.
const CORNER_DIP: f32 = 8.;

// The compositor owns edge antialiasing and the transitions to snapped,
// maximized and restored windows. Never install a GDI region over DWM corners.
#[derive(Default)]
pub(super) struct Corners {
    native: Option<bool>,
    clip: Option<[i32; 3]>,
}

fn request_native_corners(hwnd: HWND) -> bool {
    let preference = DWMWCP_ROUND;
    // SAFETY: The calling UI thread owns this window. DWM copies the enum
    // synchronously, and its size matches DWM_WINDOW_CORNER_PREFERENCE.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            std::ptr::addr_of!(preference).cast(),
            std::mem::size_of_val(&preference) as u32,
        ) >= 0
    }
}

fn set_clip(hwnd: HWND, clip: Option<[i32; 3]>) -> bool {
    // SAFETY: Use a fresh region on the window's owning thread. Windows owns
    // it after a successful call. On failure the caller must release it.
    unsafe {
        let Some([width, height, diameter]) = clip else {
            return SetWindowRgn(hwnd, std::ptr::null_mut(), 1) != 0;
        };
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter);
        if region.is_null() {
            return false;
        }
        if SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
            return false;
        }
        true
    }
}

impl Corners {
    fn update(&mut self, window: &impl HasWindowHandle, clip: Option<[i32; 3]>) -> bool {
        if self.native == Some(true) || (self.native.is_some() && self.clip == clip) {
            return true;
        }
        let Ok(handle) = window.window_handle() else {
            return false;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return false;
        };
        let hwnd = win.hwnd.get() as HWND;
        if *self
            .native
            .get_or_insert_with(|| request_native_corners(hwnd))
        {
            return true;
        }
        // Older Windows versions need a replacement region after a resize
        // or a DPI change. Clear the region for a maximized/fullscreen app.
        if self.clip != clip {
            if !set_clip(hwnd, clip) {
                return false;
            }
            self.clip = clip;
        }
        true
    }
}

pub(super) fn system_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut enabled = 1i32;
    // SAFETY: this read-only SPI query writes one BOOL to the supplied buffer.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            std::ptr::addr_of_mut!(enabled).cast(),
            0,
        )
    };
    result == 0 || enabled != 0
}

pub(super) fn bar(ui: &Ui, rect: Rect) {
    let c = colors(ui);
    let ctx = ui.ctx();
    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let x = rect.right() - WIDTH;
    let mid = rect.center().y;
    let area = Rect::from_min_max(rect.min, pos2(x, rect.bottom() - 1.));
    // Registered first: controls, links and menus drawn over this region keep
    // their pointer actions. Empty space remains a normal window caption.
    let drag = ui.interact(
        area,
        ui.make_persistent_id("caption"),
        Sense::click_and_drag(),
    );
    if drag.double_clicked_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(Window::Maximized(!max));
    } else if drag.drag_started_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(Window::StartDrag);
    }
    let p = ui.painter();
    p.vline(x, mid - 10. ..=mid + 10., (1., c.line));
    for (i, title) in [
        "최소화",
        if max {
            "이전 크기로 복원"
        } else {
            "최대화"
        },
        "닫기",
    ]
    .into_iter()
    .enumerate()
    {
        let center = pos2(x + 7. + BUTTON * (0.5 + i as f32), mid);
        let hit = Rect::from_center_size(center, vec2(BUTTON, 34.));
        let response = ui
            .interact(
                hit,
                ui.make_persistent_id(("caption-control", i)),
                Sense::click(),
            )
            .on_hover_text(title);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
        let hot = motion(
            ctx,
            response.id,
            response.hovered() || response.has_focus(),
            0.105,
        );
        let background = if i == 2 { rgb(0xc42b3b) } else { c.hover };
        if hot > 0. {
            p.rect_filled(hit.shrink2(vec2(1., 0.)), 7, background.gamma_multiply(hot));
        }
        let ink = c
            .muted
            .lerp_to_gamma(if i == 2 { Color32::WHITE } else { c.ink }, hot);
        let size = if response.is_pointer_button_down_on() {
            4.25
        } else {
            5.
        };
        let stroke = Stroke::new(1.3_f32, ink);
        let shape = Rect::from_center_size(center, Vec2::splat(size * 2.));
        match i {
            0 => {
                p.line_segment([shape.left_center(), shape.right_center()], stroke);
            }
            1 if max => {
                let front = shape.shrink(1.).translate(vec2(-1., 1.));
                let back = front.translate(vec2(2., -2.));
                p.add(egui::Shape::line(
                    vec![
                        pos2(back.left(), front.top()),
                        back.left_top(),
                        back.right_top(),
                        back.right_bottom(),
                        pos2(front.right(), back.bottom()),
                    ],
                    stroke,
                ));
                p.rect_stroke(front, 1, stroke, StrokeKind::Middle);
            }
            1 => {
                p.rect_stroke(shape, 1, stroke, StrokeKind::Middle);
            }
            _ => {
                p.line_segment([shape.left_top(), shape.right_bottom()], stroke);
                p.line_segment([shape.right_top(), shape.left_bottom()], stroke);
            }
        }
        if response.clicked() {
            match i {
                0 => ctx.send_viewport_cmd(Window::Minimized(true)),
                1 => ctx.send_viewport_cmd(Window::Maximized(!max)),
                _ => ctx.data_mut(|d| d.insert_temp(Id::new("window-close"), true)),
            }
        }
    }
}

pub(super) fn close_pressed(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(Id::new("window-close")))
        .unwrap_or(false)
}

fn edge(r: Rect, pos: Pos2) -> Option<Edge> {
    if !r.contains(pos) {
        return None;
    }
    let (left, right, top, bottom) = (
        pos.x - r.left(),
        r.right() - pos.x,
        pos.y - r.top(),
        r.bottom() - pos.y,
    );
    if left.min(right).min(top).min(bottom) > BORDER {
        return None;
    }
    let corner = 12.;
    Some(if top < corner && left < corner {
        Edge::NorthWest
    } else if top < corner && right < corner {
        Edge::NorthEast
    } else if bottom < corner && left < corner {
        Edge::SouthWest
    } else if bottom < corner && right < corner {
        Edge::SouthEast
    } else if left <= BORDER {
        Edge::West
    } else if right <= BORDER {
        Edge::East
    } else if top <= BORDER {
        Edge::North
    } else {
        Edge::South
    })
}
pub(super) fn intercept(input: &mut egui::RawInput) -> Option<Edge> {
    let view = input.viewport();
    if view.maximized == Some(true) || view.fullscreen == Some(true) {
        return None;
    }
    let bounds = input.screen_rect?;
    let mut side_to_resize = None;
    input.events.retain(|event| {
        if let egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            ..
        } = event
        {
            if let Some(side) = edge(bounds, *pos) {
                side_to_resize = Some(side);
                return false;
            }
        }
        true
    });
    side_to_resize
}
pub(super) fn border(ctx: &egui::Context, frame: &eframe::Frame, corners: &mut Corners) {
    let (max, pointer, scale) = ctx.input(|i| {
        (
            i.viewport().maximized == Some(true) || i.viewport().fullscreen == Some(true),
            i.pointer.hover_pos(),
            i.viewport().native_pixels_per_point.unwrap_or(1.),
        )
    });
    let r = ctx.screen_rect();
    let ppp = ctx.pixels_per_point();
    let radius = CORNER_DIP * scale;
    let clip = (!max).then(|| {
        [
            (r.width() * ppp).round() as i32,
            (r.height() * ppp).round() as i32,
            (2. * radius).round() as i32,
        ]
    });
    let rounded = corners.update(frame, clip);
    if max {
        return;
    }
    let radius = if rounded {
        (radius / ppp).round() as u8
    } else {
        0
    };
    let c = palette(ctx.style().visuals.dark_mode);
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::new("window-border"),
    ))
    .rect_stroke(r, radius, (1., c.line), StrokeKind::Inside);
    if let Some(side) = pointer.and_then(|pos| edge(r, pos)) {
        if !ctx.is_using_pointer() {
            ctx.set_cursor_icon(match side {
                Edge::North | Edge::South => CursorIcon::ResizeVertical,
                Edge::West | Edge::East => CursorIcon::ResizeHorizontal,
                Edge::SouthEast | Edge::NorthWest => CursorIcon::ResizeNwSe,
                Edge::NorthEast | Edge::SouthWest => CursorIcon::ResizeNeSw,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rounding_uses_native_corners_or_regions() {
        use raw_window_handle::{Win32WindowHandle, WindowHandle};
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::{
            Graphics::{
                Dwm::DwmGetWindowAttribute,
                Gdi::{CreateRectRgn, GetWindowRgn, PtInRegion, COMPLEXREGION, RGN_ERROR},
            },
            UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP},
        };
        // SAFETY: an invisible popup confined to this test thread. Borrow the
        // handle only until the final update, then free both test objects.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                100,
                80,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            let win = Win32WindowHandle::new(std::num::NonZeroIsize::new(hwnd as isize).unwrap());
            let window = WindowHandle::borrow_raw(RawWindowHandle::Win32(win));
            let mut corners = Corners::default();
            let clip = Some([100, 80, (2. * CORNER_DIP) as i32]);
            assert!(corners.update(&window, clip));
            if corners.native == Some(true) {
                let mut preference = 0i32;
                assert_eq!(
                    DwmGetWindowAttribute(
                        hwnd,
                        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                        std::ptr::addr_of_mut!(preference).cast(),
                        std::mem::size_of_val(&preference) as u32,
                    ),
                    0
                );
                assert_eq!(preference, DWMWCP_ROUND);
            }
            // Also exercise the older Windows path on machines with DWM.
            corners.native = Some(false);
            let region = CreateRectRgn(0, 0, 0, 0);
            for (scale, diameter) in [(1., 16), (1.25, 20), (1.5, 24), (2., 32)] {
                let size = [
                    (100. * scale) as i32,
                    (80. * scale) as i32,
                    (2. * CORNER_DIP * scale).round() as i32,
                ];
                assert_eq!(size[2], diameter);
                assert!(corners.update(&window, Some(size)));
                assert_eq!(GetWindowRgn(hwnd, region), COMPLEXREGION);
                // The standard radius cuts deeper than the old 4-DIP corners,
                // while leaving the top edge available for resizing.
                assert_eq!(PtInRegion(region, 1, 1), 0);
                assert_ne!(PtInRegion(region, diameter / 2, 0), 0);
                for x in [0, size[0] - 1] {
                    for y in [0, size[1] - 1] {
                        assert_eq!(PtInRegion(region, x, y), 0);
                    }
                    assert_ne!(PtInRegion(region, x, 40), 0);
                }
                assert_eq!(PtInRegion(region, size[0], 40), 0);
            }
            assert!(corners.update(&window, None));
            assert_eq!(GetWindowRgn(hwnd, region), RGN_ERROR);
            DeleteObject(region);
            DestroyWindow(hwnd);
        }
    }

    fn pointer(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }
    fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
            events,
            ..Default::default()
        }
    }
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<Window> {
        let mut output = ctx.run(input(events), |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    bar(ui, Rect::from_min_size(Pos2::ZERO, vec2(1000., 60.)));
                });
        });
        std::mem::take(
            &mut output
                .viewport_output
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .commands,
        )
    }
    #[test]
    fn caption_buttons_and_drags_issue_native_commands() {
        let ctx = egui::Context::default();
        frame(&ctx, vec![]);
        let click = |x| {
            let pos = pos2(x, 30.);
            frame(
                &ctx,
                vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
            );
            frame(&ctx, vec![pointer(pos, false)])
        };
        assert!(click(895.).contains(&Window::Minimized(true)));
        assert!(click(934.).contains(&Window::Maximized(true)));
        // Close is handed to the app to flush pending edits before exiting.
        assert!(!click(973.).contains(&Window::Close));
        assert!(close_pressed(&ctx));
        assert!(!close_pressed(&ctx));
        let pos = pos2(388., 30.);
        frame(
            &ctx,
            vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
        );
        let moved = frame(&ctx, vec![egui::Event::PointerMoved(pos + vec2(20., 0.))]);
        assert!(moved.contains(&Window::StartDrag));
    }
    #[test]
    fn resizing_consumes_only_an_unmaximized_edge_press() {
        let mut raw = input(vec![
            pointer(pos2(1., 2.), true),
            pointer(pos2(37., 31.), true),
        ]);
        assert_eq!(intercept(&mut raw), Some(Edge::NorthWest));
        assert_eq!(raw.events.len(), 1);
        let mut max = input(vec![pointer(pos2(1., 2.), true)]);
        max.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .maximized = Some(true);
        assert_eq!(intercept(&mut max), None);
        assert_eq!(max.events.len(), 1);
    }
    #[test]
    fn resize_hit_testing_is_limited_to_the_outer_edge() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(850., 530.));
        for (p, d) in [
            (screen.left_top(), Edge::NorthWest),
            (screen.left_bottom(), Edge::SouthWest),
            (screen.right_top(), Edge::NorthEast),
            (screen.right_bottom(), Edge::SouthEast),
            (screen.left_center(), Edge::West),
            (screen.right_center(), Edge::East),
            (screen.center_top(), Edge::North),
            (screen.center_bottom(), Edge::South),
        ] {
            assert_eq!(edge(screen, p), Some(d));
        }
        assert_eq!(edge(screen, pos2(7., 7.)), None);
        assert_eq!(edge(screen, pos2(-1., 0.)), None);
        assert_eq!(edge(screen, screen.center()), None);
    }
}
