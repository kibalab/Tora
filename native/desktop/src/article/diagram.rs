//! Native counterpart of .kd-diagram in web/diagrams.css.
use super::*;
use egui::{vec2, Align2, Rect, StrokeKind};

pub(super) struct Diagram {
    pub title: String,
    pub svg: Arc<str>,
    size: Option<egui::Vec2>,
    pub code: Option<Snippet>,
    pub source_label: String,
    chart_label: String,
    expand_label: String,
}
impl Diagram {
    pub fn parse(el: ElementRef<'_>) -> Self {
        let text = |css: &str, default: &str| {
            el.select(&select(css))
                .next()
                .map(plain)
                .unwrap_or_else(|| default.to_owned())
        };
        let svg = el.select(&select("svg.md-svg")).next();
        let size = svg.and_then(|svg| {
            let dimension = |key| {
                svg.attr(key)?
                    .parse::<f32>()
                    .ok()
                    .filter(|n| n.is_finite() && *n > 0. && *n <= 65536.)
            };
            Some(vec2(dimension("width")?, dimension("height")?))
        });
        Self {
            title: text("figcaption", "Diagram"),
            size,
            svg: svg.map(|svg| svg.html()).unwrap_or_default().into(),
            code: el.select(&select("pre")).next().map(Snippet::parse),
            source_label: text(".md-show-code", "Source"),
            chart_label: text(".md-show-diagram", "Chart"),
            expand_label: el
                .select(&select("[data-diagram-expand]"))
                .next()
                .map(|btn| attr(btn, "title"))
                .unwrap_or_else(|| "Expand diagram".into()),
        }
    }
}
impl View<'_> {
    pub(super) fn diagram(&mut self, ui: &mut Ui, d: &Diagram) {
        self.record(&d.title);
        let t = &self.theme;
        let id = ui.id().with("diagram");
        let (mut source, mut zoom) =
            ui.data(|v| v.get_temp::<(bool, bool)>(id).unwrap_or_default());
        let (_, bar) = ui.allocate_space(vec2(ui.available_width(), 46.));
        let painter = ui.painter().clone();
        let corners = egui::CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        };
        let line = Stroke::new(1_f32, t.line);
        painter.rect_filled(bar, corners, t.soft);
        let p = bar.left_center() + vec2(25., 0.);
        let ink = Stroke::new(1.3_f32, t.tone);
        for center in [p - vec2(0., 5.), p + vec2(-5., 5.), p + vec2(5., 5.)] {
            painter.rect_stroke(
                Rect::from_center_size(center, vec2(5.4, 4.5)),
                1,
                ink,
                StrokeKind::Middle,
            );
        }
        painter.hline(p.x - 5. ..=p.x + 5., p.y, ink);
        painter.vline(p.x, p.y - 3. ..=p.y, ink);
        for dx in [-5., 5.] {
            painter.vline(p.x + dx, p.y..=p.y + 3., ink);
        }
        let mut right = bar.right() - 9.;
        if d.code.is_some() {
            let text = if source {
                &d.chart_label
            } else {
                &d.source_label
            };
            let font = t.font(13., false);
            let w = painter
                .layout_no_wrap(text.clone(), font.clone(), t.sub)
                .size()
                .x
                + 16.;
            let area = Rect::from_center_size(egui::pos2(right - w / 2., p.y), vec2(w, 34.));
            let hit = ui
                .interact(area, id.with("source"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if hit.hovered() {
                painter.rect_filled(area, 6, t.tint());
            }
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                text,
                font,
                if hit.hovered() { t.tone } else { t.sub },
            );
            right = area.left() - 5.;
            painter.vline(right, p.y - 8.5..=p.y + 8.5, line);
            if hit.clicked() {
                source = !source
            }
        }
        if !source {
            let center = egui::pos2(right - 22., p.y);
            let area = Rect::from_center_size(center, vec2(34., 34.));
            let hit = ui
                .interact(area, id.with("expand"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(&d.expand_label);
            if hit.hovered() {
                painter.rect_filled(area, 6, t.tint());
            }
            let stroke = Stroke::new(1.4_f32, if hit.hovered() { t.tone } else { t.sub });
            for x in [1., -1.] {
                for y in [1., -1.] {
                    painter.add(egui::Shape::line(
                        [
                            vec2(2. * x, 6. * y),
                            vec2(6. * x, 6. * y),
                            vec2(6. * x, 2. * y),
                        ]
                        .map(|v| center + v)
                        .to_vec(),
                        stroke,
                    ));
                }
            }
            if hit.clicked() {
                zoom = true
            }
            right = area.left();
        }
        let title = Rect::from_min_max(
            bar.min + vec2(43., 0.),
            egui::pos2(right - 5., bar.bottom()),
        );
        if title.width() > 1. {
            painter.with_clip_rect(title).text(
                title.left_center(),
                Align2::LEFT_CENTER,
                &d.title,
                t.font(13.28, true),
                t.ink,
            );
        }
        painter.hline(bar.x_range(), bar.bottom() - 0.5, line);
        if let Some(code) = d.code.as_ref().filter(|_| source) {
            self.code(ui, code);
        } else {
            let dark = ui.visuals().dark_mode;
            let key = id.with(dark);
            // Tora writes exact unscaled SVG width and height. Reserve that
            // geometry now, rasterizing only diagrams near the visible area.
            let max_height = (self.metrics.viewport.y * 0.7).min(780.);
            let scaled = |s: egui::Vec2| s * (bar.width() / s.x).clamp(0.83, 1.);
            let in_view = zoom
                || d.size.is_none_or(|s| {
                    let h = scaled(s).y.min(max_height);
                    let rect = Rect::from_min_size(bar.left_bottom(), vec2(bar.width(), h));
                    rect.intersects(ui.clip_rect().expand(128.))
                });
            if in_view && !self.diagrams.contains_key(&key) {
                if let Some(render) = start_render(ui.ctx(), d, dark) {
                    self.diagrams.insert(key, render);
                }
            }
            let ready = self.diagrams.get(&key).and_then(|image| image.get());
            let photo = ready.and_then(Option::as_ref);
            let intrinsic = match ready {
                Some(_) => photo.map(|p| p.size),
                None => d.size,
            };
            if let Some(intrinsic) = intrinsic {
                let size = scaled(intrinsic);
                ScrollArea::both()
                    .auto_shrink([false, true])
                    .max_height(size.y.min(max_height))
                    .show(ui, |ui| {
                        ui.set_min_width(bar.width());
                        ui.vertical_centered(|ui| {
                            if let Some(photo) = photo {
                                ui.image((photo.texture.id(), size));
                            } else {
                                ui.allocate_space(size);
                            }
                        });
                    });
                if let Some(photo) = photo.filter(|_| zoom) {
                    self.needs_frame = true;

                    egui::Window::new(&d.title)
                        .id(id.with("zoom"))
                        .open(&mut zoom)
                        .default_size(ui.ctx().screen_rect().size() - vec2(80., 100.))
                        .show(ui.ctx(), |ui| {
                            let mut scale =
                                ui.data(|v| v.get_temp::<f32>(id.with("scale")).unwrap_or(1.));
                            ui.horizontal(|ui| {
                                if ui.button("−").clicked() {
                                    scale = (scale / 1.25).max(0.1);
                                }
                                if ui.button(format!("{:.0}%", scale * 100.)).clicked() {
                                    scale = 1.;
                                }
                                if ui.button("+").clicked() {
                                    scale = (scale * 1.25).min(4.);
                                }
                            });
                            ui.data_mut(|v| v.insert_temp(id.with("scale"), scale));
                            ScrollArea::both()
                                .auto_shrink([false, false])
                                .show(ui, |ui| ui.image((photo.texture.id(), photo.size * scale)));
                        });
                }
            } else if let Some(code) = &d.code {
                self.code(ui, code);
            }
        }
        self.needs_frame |= zoom;
        let bounds = Rect::from_min_max(
            bar.min,
            egui::pos2(bar.right(), ui.next_widget_position().y),
        );
        painter.rect_stroke(bounds, 10, line, StrokeKind::Inside);
        ui.data_mut(|v| v.insert_temp(id, (source, zoom)));
    }
}

// One bounded worker shares the SVG font database. Dropping the article
// cancels queued work; a full queue retries on a later paint without blocking.
type Raster = Arc<OnceLock<Option<Picture>>>;
pub(super) type Rasters = HashMap<egui::Id, Raster>;
type Job = Box<dyn FnOnce() + Send>;

fn start_render(ctx: &egui::Context, d: &Diagram, dark: bool) -> Option<Raster> {
    use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
    static QUEUE: OnceLock<SyncSender<Job>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (tx, rx) = sync_channel::<Job>(4);
        let _ = std::thread::Builder::new()
            .name("Tora SVG".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    job();
                }
            });
        tx
    });
    let result: Raster = Arc::default();
    let weak = Arc::downgrade(&result);
    let svg = d.svg.clone();
    let notify = ctx.clone();
    let job = move || {
        if weak.strong_count() == 0 {
            return;
        }
        let rendered = svg_image(&svg, Some(dark));
        if let Some(slot) = weak.upgrade() {
            let _ = slot.set(rendered.map(|(pixels, size)| Picture {
                texture: notify.load_texture("diagram", pixels, egui::TextureOptions::LINEAR),
                size,
            }));
            notify.request_repaint();
        }
    };
    if d.size.is_none() {
        // Only non-standard SVGs without intrinsic measurements need a
        // synchronous size lookup before scroll and anchor layout can run.
        job();
    } else if let Err(error) = queue.try_send(Box::new(job)) {
        match error {
            TrySendError::Full(_) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(32));
                return None;
            }
            TrySendError::Disconnected(fallback) => fallback(),
        }
    }
    Some(result)
}
