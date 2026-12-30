//! Shared motion for Reader, Editor and the project shelf. egui paints menus,
//! combo boxes and dialogs on separate foreground layers. Keep their existing
//! keyboard, focus and dismissal behavior, including nested menus.
use super::*;
use egui::{
    emath::TSTransform,
    epaint::{ClippedShape, Shape},
    Align, Context, Id, LayerId, Order, Ui,
};

#[derive(Clone, Copy, Default, PartialEq)]
enum Preference {
    #[default]
    System,
    On,
    Off,
}

fn path() -> Option<PathBuf> {
    Some(platform::data_dir()?.join("motion.txt"))
}

impl Preference {
    fn enabled(self) -> bool {
        match self {
            Self::System => platform::system_motion(),
            Self::On => true,
            Self::Off => false,
        }
    }
    fn load() -> Self {
        let text = path()
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_default();
        match text.trim() {
            "on" => Self::On,
            "off" => Self::Off,
            _ => Self::System,
        }
    }
    fn save(self) -> Result<()> {
        let p = path().ok_or("앱 데이터 폴더를 찾지 못했습니다.")?;
        fs::create_dir_all(p.parent().unwrap())?;
        fs::write(
            p,
            match self {
                Self::On => "on",
                Self::Off => "off",
                Self::System => "system",
            },
        )?;
        Ok(())
    }
}

pub(super) fn preference(ui: &mut Ui, lang: &str) {
    let id = Id::new("motion-preference");
    let old = ui
        .ctx()
        .data(|d| d.get_temp::<Preference>(id).unwrap_or_default());
    let mut value = old;
    let [title, auto, on, off] = match lang.split('-').next() {
        Some("en") => ["Motion", "Auto", "On", "Off"],
        Some("ja") => ["モーション", "自動", "オン", "オフ"],
        _ => ["애니메이션", "자동", "켬", "끔"],
    };
    ui.horizontal(|ui| {
        ui.set_height(36.);
        ui.add_space(6.);
        ui.label(
            RichText::new(title)
                .font(design::font(12., true))
                .color(design::colors(ui).muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().button_padding.x = 6.;
            ui.spacing_mut().item_spacing.x = 2.;
            for (option, caption) in [
                (Preference::Off, off),
                (Preference::On, on),
                (Preference::System, auto),
            ] {
                ui.selectable_value(&mut value, option, caption);
            }
        });
    });
    if old != value {
        let enabled = value.enabled();
        let ctx = ui.ctx();
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.style_mut_of(theme, |s| {
                s.animation_time = if enabled { 0.16 } else { 0. };
                s.scroll_animation = if enabled {
                    Default::default()
                } else {
                    egui::style::ScrollAnimation::none()
                };
            });
        }
        ctx.clear_animations();
        ctx.data_mut(|d| d.insert_temp(id, value));
        if !cfg!(test) && value.save().is_err() {
            ctx.data_mut(|d| d.insert_temp(id.with("unsaved"), true));
        }
        ctx.request_repaint();
    }
    if ui
        .ctx()
        .data(|d| d.get_temp::<bool>(id.with("unsaved")).unwrap_or(false))
    {
        ui.weak("현재 창에만 적용됩니다.");
    }
}

pub(super) fn install(ctx: &Context) -> bool {
    let preference = Preference::load();
    ctx.data_mut(|d| d.insert_temp(Id::new("motion-preference"), preference));
    let layers = Mutex::new(Overlays::default());
    ctx.on_end_pass(
        "Tora overlays",
        Arc::new(move |ctx| {
            if !ctx.will_discard() {
                layers.lock().unwrap().paint(ctx);
            }
        }),
    );
    preference.enabled()
}

// While opening, egui's Area supplies the opacity curve. Apply translation
// to the layer (including hit testing), leaving the full-window scrim fixed.
// A closing layer is paint only: no stale widgets or hidden keyboard focus.
struct Surface {
    layer: LayerId,
    start: f64,
    exit: Option<f64>,
    distance: f32,
    duration: f32,
    delta: f32,
    last: Vec<ClippedShape>,
}
#[derive(Default)]
struct Overlays {
    active: Vec<Surface>,
    size: Vec2,
    scale: f32,
}

fn backdrop(shape: &Shape, screen: egui::Rect) -> bool {
    matches!(shape, Shape::Rect(r) if r.rect == screen)
}

fn opacity(shape: &mut Shape, alpha: f32) {
    match shape {
        Shape::Text(text) => text.opacity_factor *= alpha,
        Shape::Vec(items) => items.iter_mut().for_each(|s| opacity(s, alpha)),
        _ => egui::epaint::shape_transform::adjust_colors(shape, move |color| {
            if *color != Color32::PLACEHOLDER {
                *color = color.gamma_multiply(alpha);
            }
        }),
    }
}

impl Overlays {
    fn paint(&mut self, ctx: &Context) {
        let screen = ctx.screen_rect();
        let enabled = ctx.style().animation_time > 0.;
        let scale = ctx.pixels_per_point();
        if !enabled || self.size != screen.size() || self.scale != scale {
            for entry in self.active.drain(..) {
                ctx.set_transform_layer(entry.layer, TSTransform::IDENTITY);
            }
            self.size = screen.size();
            self.scale = scale;
            if !enabled {
                return;
            }
        }
        let now = ctx.input(|i| i.time);
        let mut layers = ctx.memory(|m| {
            m.layer_ids()
                .filter(|id| id.order == Order::Foreground && m.areas().is_visible(id))
                .collect::<Vec<_>>()
        });
        ctx.graphics(|g| layers.retain(|&id| g.get(id).is_some_and(|p| !p.is_empty())));
        if self.active.is_empty() && layers.is_empty() {
            return;
        }
        for &layer in &layers {
            if self
                .active
                .iter()
                .any(|s| s.layer == layer && s.exit.is_none())
            {
                continue;
            }
            self.active.retain(|s| s.layer != layer);
            let Some(area) = egui::AreaState::load(ctx, layer.id) else {
                continue;
            };
            let (distance, duration) = match area.pivot.y() {
                Align::Center => (-18., 0.23),
                Align::Max => (12., 0.19),
                Align::Min => (-12., 0.19),
            };
            self.active.push(Surface {
                layer,
                start: now,
                exit: None,
                distance,
                duration,
                delta: 0.,
                last: Vec::new(),
            });
        }
        self.active.retain_mut(|s| {
            if layers.contains(&s.layer) {
                let t = ((now - s.start) as f32 / s.duration).clamp(0., 1.);
                s.delta = s.distance * (1. - t).powi(3);
                let transform = TSTransform::from_translation(egui::vec2(0., s.delta));
                ctx.set_transform_layer(s.layer, transform);
                ctx.graphics_mut(|g| {
                    let list = g.entry(s.layer);
                    s.last.clear();
                    // Do not snapshot an unbounded custom menu.
                    if list.all_entries().len() <= 768 {
                        s.last.extend(list.all_entries().cloned());
                    }
                    if t < 1. {
                        let bg = list.all_entries().position(|p| backdrop(&p.shape, screen));
                        if let Some(i) = bg {
                            list.mutate_shape(egui::layers::ShapeIdx(i), |p| {
                                p.shape.translate(-transform.translation);
                                p.clip_rect = p.clip_rect.translate(-transform.translation);
                            });
                        }
                    }
                });
                if t < 1. {
                    ctx.request_repaint();
                }
                true
            } else {
                ctx.set_transform_layer(s.layer, TSTransform::IDENTITY);
                let started = *s.exit.get_or_insert(now);
                let t = ((now - started) as f32 / 0.135).clamp(0., 1.);
                if t >= 1. || s.last.is_empty() {
                    return false;
                }
                let delta = egui::vec2(0., s.delta + (s.distance * 0.72 - s.delta) * t * t);
                let alpha = 1. - t * t * (3. - 2. * t);
                ctx.graphics_mut(|g| {
                    let list = g.entry(s.layer);
                    for p in &s.last {
                        let mut shape = p.shape.clone();
                        let mut clip = p.clip_rect;
                        if !backdrop(&shape, screen) {
                            shape.translate(delta);
                            clip = clip.translate(delta);
                        }
                        opacity(&mut shape, alpha);
                        list.add(clip.intersect(screen), shape);
                    }
                });
                ctx.request_repaint();
                true
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, RawInput, Rect};

    // Use the actual egui foreground layers and measure positions in the
    // resulting display list, not just the easing function.
    fn draw(ctx: &Context, t: f64, visible: bool, modal: bool) -> Option<f32> {
        let screen = Rect::from_min_size(pos2(0., 0.), vec2(1000., 680.));
        let mark = Color32::from_rgb(247, 4, 199);
        let mut top = None;
        let draw = |ui: &mut Ui| {
            let (r, _) = ui.allocate_exact_size(vec2(180., 79.), egui::Sense::click());
            ui.painter().rect_filled(r, 5, mark);
        };
        let out = ctx.run(
            RawInput {
                screen_rect: Some(screen),
                time: Some(t),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let button = ui.button("메뉴");
                    if visible && !modal {
                        egui::Popup::menu(&button).open(true).show(draw);
                    }
                });
                if visible && modal {
                    egui::Modal::new("test-search".into()).show(ctx, draw);
                }
            },
        );
        for p in out.shapes {
            if let Shape::Rect(r) = p.shape {
                if r.fill.r() > 15 && r.fill.g() < 12 && r.fill.b() > 11 {
                    top = Some(r.rect.top());
                }
                if r.rect.size() == screen.size() && r.fill.a() > 0 {
                    assert_eq!(r.rect, screen, "the backdrop must not move");
                }
            }
        }
        top
    }

    #[test]
    fn menu_and_dialog_travel_then_exit_without_an_interactive_layer() {
        for modal in [false, true] {
            let ctx = Context::default();
            install(&ctx);
            ctx.style_mut(|s| s.animation_time = 0.16);
            draw(&ctx, 0., false, modal);
            draw(&ctx, 0.01, true, modal);
            let a = draw(&ctx, 0.044, true, modal).unwrap();
            let b = draw(&ctx, 0.097, true, modal).unwrap();
            let c = draw(&ctx, 0.36, true, modal).unwrap();
            assert!(
                a < b && b < c && c - a > 3.,
                "modal={modal} {a:?} {b:?} {c:?}"
            );
            let exit = draw(&ctx, 0.38, false, modal).unwrap();
            assert!((exit - c).abs() < 0.6);
            assert!(draw(&ctx, 0.46, false, modal).unwrap() < exit);
            assert!(draw(&ctx, 0.55, false, modal).is_none());
            draw(&ctx, 0.56, true, modal);
            assert!(draw(&ctx, 0.6, true, modal).unwrap() < c);
            ctx.style_mut(|s| s.animation_time = 0.);
            assert!((draw(&ctx, 0.62, true, modal).unwrap() - c).abs() < 0.6);
            assert!(draw(&ctx, 0.65, false, modal).is_none());
        }
    }
}
