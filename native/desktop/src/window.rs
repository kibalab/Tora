//! Native GPU presentation. No web runtime, browser bridge or network listener.
use super::*;
use crate::article::Article;
use eframe::egui::{self, Align, Color32, FontFamily, FontId, Layout, RichText, TextEdit, Vec2};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use serde_json::json;
use std::sync::mpsc::{self, Receiver};

// egui's COMMAND modifier already maps to the platform's primary shortcut.
macro_rules! shortcut {
    ($label:literal, $key:literal) => {
        if cfg!(target_os = "macos") {
            concat!($label, "Cmd+", $key)
        } else {
            concat!($label, "Ctrl+", $key)
        }
    };
}

mod design;
mod edit;
#[cfg(windows)]
mod frame;
#[cfg(unix)]
mod frame {
    // The compositor owns the title bar and all non-client hit testing.
    pub(super) const WIDTH: f32 = 0.;
    pub(super) fn bar(_: &super::egui::Ui, _: super::egui::Rect) {}
}
mod header;
mod motion;
mod navigation;
mod platform;
mod projects;
mod shelf;
mod workspace;
pub(crate) use design::{feedback, focus_ring, motion};
use workspace::Workspace;

type Background<T> = Receiver<std::result::Result<T, String>>;
fn background<T: Send + 'static>(
    ctx: &egui::Context,
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Background<T> {
    let (send, recv) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let _ = send.send(work().map_err(|e| e.to_string()));
        ctx.request_repaint();
    });
    recv
}
fn poll<T>(rx: &mut Option<Background<T>>) -> Option<std::result::Result<T, String>> {
    let result = match rx.as_ref()?.try_recv() {
        Ok(v) => v,
        Err(mpsc::TryRecvError::Empty) => return None,
        Err(_) => Err("작업이 중단됐습니다.".to_owned()),
    };
    rx.take();
    Some(result)
}

const BLUE: Color32 = Color32::from_rgb(32, 89, 186);
const TEMPLATES: [(&str, &str); 7] = [
    ("blank", "빈 문서"),
    ("plain", "일반 안내서"),
    ("web", "웹 서비스"),
    ("game", "게임 플러그인"),
    ("desktop", "데스크톱 앱"),
    ("sdk", "SDK"),
    ("interactive", "인터랙티브 실습"),
];
fn confirm(msg: &str) -> bool {
    MessageDialog::new()
        .set_title("Tora")
        .set_description(msg)
        .set_buttons(MessageButtons::OkCancel)
        .show()
        == MessageDialogResult::Ok
}
fn setup(ctx: &egui::Context) {
    let animations = motion::install(ctx);
    egui_extras::install_image_loaders(ctx);
    ctx.set_fonts(crate::fonts::ui());
    ctx.set_theme(match std::env::var("TORA_CHECK_THEME").as_deref() {
        Ok("light") => egui::ThemePreference::Light,
        Ok("dark") => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    });
    for dark in [false, true] {
        let theme = if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.style_mut_of(theme, |s| {
            let c = design::palette(dark);
            let (bg, faint, line) = (c.paper, c.side, c.line);
            s.animation_time = if animations { 0.16 } else { 0. };
            if !animations {
                s.scroll_animation = egui::style::ScrollAnimation::none();
            }
            s.visuals.panel_fill = bg;
            s.visuals.error_fg_color = c.alert;
            s.visuals.widgets.noninteractive.fg_stroke.color = c.ink;
            s.visuals.widgets.inactive.fg_stroke.color = c.ink;
            s.visuals.widgets.hovered.fg_stroke.color = c.ink;
            s.visuals.widgets.hovered.weak_bg_fill = c.hover;
            s.visuals.window_corner_radius = 10.into();
            s.spacing.scroll = egui::style::ScrollStyle::thin();
            s.spacing.scroll.dormant_handle_opacity = 0.;
            s.spacing.scroll.floating = true;
            s.spacing.scroll.floating_allocated_width = 0.;
            s.visuals.window_fill = bg;
            s.visuals.faint_bg_color = faint;
            s.visuals.extreme_bg_color = faint;
            s.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1_f32, line);

            s.visuals.widgets.inactive.weak_bg_fill = faint;
            s.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1_f32, line);
            s.visuals.selection.bg_fill = c.tint;
            s.visuals.selection.stroke = egui::Stroke::new(1_f32, c.tone);
            s.visuals.hyperlink_color = c.tone;
            for w in [
                &mut s.visuals.widgets.inactive,
                &mut s.visuals.widgets.hovered,
                &mut s.visuals.widgets.active,
                &mut s.visuals.widgets.open,
            ] {
                w.corner_radius = 7.into();
            }
            s.spacing.item_spacing = Vec2::new(8., 6.);
            s.spacing.button_padding = Vec2::new(11., 6.);
            s.spacing.interact_size.y = 29.;
            s.text_styles
                .insert(egui::TextStyle::Body, design::font(14., false));
            s.text_styles
                .insert(egui::TextStyle::Button, design::font(13., false));
            s.text_styles
                .insert(egui::TextStyle::Monospace, FontId::monospace(14.));
        });
    }
}
#[derive(Default)]
struct Starter {
    name: String,
    template: usize,
    locale: usize,
}
struct App {
    mode: Mode,
    ws: Option<Workspace>,
    recent: Vec<PathBuf>,
    cache: Option<PathBuf>,
    starter: Starter,
    opening: Option<Background<Workspace>>,
    error: String,
    check: bool,
    closing: bool,
    #[cfg(windows)]
    pending_resize: Option<egui::ResizeDirection>,
    #[cfg(windows)]
    corners: frame::Corners,
    requested: bool,
    ready_frames: u8,
    begin: Instant,
    sidebar: bool,
}
impl App {
    // Every Reader entry point, including F5 and error recovery, resolves the
    // same folder. Never consult the process CWD, argv or recent projects.
    fn read_manual(&mut self, ctx: &egui::Context) {
        if self.mode != Mode::Reader || self.opening.is_some() {
            return;
        }
        let previous = self.ws.take();
        self.error.clear();
        let ui = ctx.clone();
        self.opening = Some(background(ctx, move || {
            // Removing a compiled guide may involve hundreds of files.
            drop(previous);
            let docs = std::env::current_exe()?.with_file_name("docs");
            let session = Session::open(Mode::Reader, &docs)?;
            Workspace::new(Mode::Reader, docs, session, &ui)
        }));
    }

    fn open_editor(&mut self, ctx: &egui::Context, path: PathBuf, new: bool) {
        if self.mode != Mode::Editor || self.opening.is_some() {
            return;
        }
        let title = self.starter.name.trim().to_owned();
        let locale = ["ko", "en", "ja"][self.starter.locale];
        let template = TEMPLATES[self.starter.template].0;
        self.error.clear();
        let ui = ctx.clone();
        self.opening = Some(background(ctx, move || {
            if new {
                create(&path, template, &title, locale)?
            }
            let session = Session::open(Mode::Editor, &path)?;
            // Project discovery, the file list and initial read all use the
            // same worker. The loading window remains interactive throughout.
            Workspace::new(Mode::Editor, path, session, &ui)
        }));
    }
    fn choose(&mut self, ctx: &egui::Context, new: bool) {
        if let Some(p) = FileDialog::new()
            .set_title(if new {
                "새 위키를 만들 폴더 선택"
            } else {
                "tora.yml이 있는 프로젝트 폴더 열기"
            })
            .pick_folder()
        {
            self.open_editor(ctx, p, new)
        }
    }
    fn tick(&mut self, ctx: &egui::Context) -> Result<()> {
        if let Some(result) = poll(&mut self.opening) {
            let ws = result?;
            let path = ws.path.clone();
            self.sidebar = ctx.screen_rect().width() >= 1024.;
            self.ws = Some(ws);
            self.starter = Starter::default();
            if self.mode == Mode::Editor && !self.check {
                self.recent.retain(|p| p != &path);
                self.recent.insert(0, path);
                self.recent.truncate(12);
                if let Some(cache) = &self.cache {
                    if let Some(folder) = cache.parent() {
                        fs::create_dir_all(folder)?;
                    }
                    fs::write(cache, serde_json::to_vec(&self.recent)?)?;
                }
            }
        }
        let busy = self.opening.is_some();
        if self.mode == Mode::Editor && !busy && self.ws.is_none() {
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                self.open_editor(ctx, path, false)
            }
        }
        if self.mode == Mode::Reader && !busy && self.ws.is_none() {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill))
                .show(ctx, |ui| self.manual_error(ui));
            return Ok(());
        }
        if !self.error.is_empty() {
            egui::TopBottomPanel::bottom("notice").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("닫기").clicked() {
                        self.error.clear()
                    }
                    ui.colored_label(ui.visuals().error_fg_color, &self.error);
                });
            });
        }
        if busy {
            egui::CentralPanel::default().show(ctx, |ui| {
                let r = ctx.screen_rect();
                frame::bar(
                    ui,
                    egui::Rect::from_min_size(r.min, Vec2::new(r.width(), 60.)),
                );
                ui.centered_and_justified(|ui| {
                    ui.spinner();
                });
            });
        } else if let Some(ws) = &mut self.ws {
            let action = ws.view(ctx, &mut self.sidebar, &mut self.error)?;
            match action {
                workspace::Action::Home if self.mode == Mode::Editor && ws.can_leave() => {
                    let previous = self.ws.take();
                    // can_leave already flushed edits. Drop the previous
                    // project's scratch tree away from the UI thread.
                    thread::spawn(move || drop(previous));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
                        "Tora {}",
                        self.mode.name()
                    )));
                }
                workspace::Action::Reload => self.read_manual(ctx),
                _ => {}
            }
        } else {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill))
                .show(ctx, |ui| self.home(ui));
        }
        Ok(())
    }
    fn verify(&mut self, ctx: &egui::Context) {
        if std::env::var_os("TORA_CHECK_CJK").is_some()
            && !ctx
                .fonts(|fonts| fonts.has_glyphs(&FontId::proportional(14.), "사용 설명서 日本語"))
        {
            self.error =
                "Install Korean and Japanese system fonts before running this check.".into();
        }
        if let Some(ws) = &self.ws {
            if let (Some(title), Ok(expected)) =
                (ws.reader_title(), std::env::var("TORA_CHECK_READER_TITLE"))
            {
                if title != expected {
                    self.error =
                        format!("Reader title mismatch. Expected {expected:?}, got {title:?}");
                }
            }
        }
        // Read pixels back from the real GPU after the document has been painted.
        if !self.error.is_empty() || self.begin.elapsed().as_secs() > 50 {
            if self.error.is_empty() {
                self.error = "Timed out waiting for the desktop to render.".into();
            }
            if let Some(log) = std::env::var_os("TORA_CHECK_LOG") {
                let _ = fs::write(log, &self.error);
            }
            self.ws.take();
            std::process::exit(1);
        }
        if self.begin.elapsed().as_millis() < 240 {
            if let Some(w) = std::env::var("TORA_CHECK_WIDTH")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                    w,
                    std::env::var("TORA_CHECK_HEIGHT")
                        .ok()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(838.),
                )));
            }
        }
        if self.requested {
            let screenshot = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(image) = screenshot {
                let colors = image
                    .pixels
                    .iter()
                    .step_by(7)
                    .collect::<std::collections::HashSet<_>>();
                if colors.len() < 8 {
                    self.error = "빈 화면".to_owned();
                    return;
                }
                if let Some(path) = std::env::var_os("TORA_CHECK_PNG") {
                    let pixels: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    let _ = image::save_buffer(
                        path,
                        &pixels,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    );
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else if self.opening.is_none()
            && self
                .ws
                .as_ref()
                .map_or(self.mode == Mode::Editor, Workspace::ready)
            && self.begin.elapsed().as_millis() > 450
        {
            self.ready_frames += 1;
            if self.ready_frames < 3 {
                ctx.request_repaint();
                return;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            self.requested = true;
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}
impl eframe::App for App {
    #[cfg(windows)]
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        self.pending_resize = frame::intercept(input);
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.closing {
            return;
        }
        #[cfg(windows)]
        if let Some(edge) = self.pending_resize.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(edge));
        }
        if let Err(e) = self.tick(ctx) {
            self.error = e.to_string();
            // A failed background load ends the spinner. Paint the retry
            // screen even if the user hasn't moved the mouse yet.
            ctx.request_repaint();
        }
        #[cfg(windows)]
        let button = {
            frame::border(ctx, _frame, &mut self.corners);
            frame::close_pressed(ctx)
        };
        #[cfg(unix)]
        let button = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::W));
        if button || ctx.input(|i| i.viewport().close_requested()) {
            if !self.check && self.ws.as_mut().is_some_and(|ws| !ws.can_leave()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else {
                self.closing = true;
                if button {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if self.check {
            self.verify(ctx)
        }
    }
}
pub fn start(mode: Mode) -> Result<()> {
    let check = std::env::var_os("TORA_APP_CHECK").is_some();
    let cache = if !check && mode == Mode::Editor {
        platform::data_dir().map(|dir| dir.join("Editor/recent.json"))
    } else {
        None
    };
    let recent = cache
        .as_ref()
        .and_then(|path| fs::read(path).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let name = format!("Tora {}", mode.name());
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icons/32x32.png"))?;
    let mut viewport = egui::ViewportBuilder::default()
        .with_decorations(!cfg!(windows))
        .with_inner_size([1290., 838.])
        .with_min_inner_size([760., 540.])
        .with_drag_and_drop(mode == Mode::Editor)
        .with_icon(icon);
    if check {
        if let Some(width) = std::env::var("TORA_CHECK_WIDTH")
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
        {
            viewport = viewport.with_inner_size([
                width,
                std::env::var("TORA_CHECK_HEIGHT")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(720.),
            ]);
        }
        #[cfg(windows)]
        {
            viewport = viewport.with_position([-6000., -6000.]);
        }
        viewport = viewport
            .with_active(false)
            .with_clamp_size_to_monitor_size(false);
    }
    eframe::run_native(
        &name,
        eframe::NativeOptions {
            viewport,
            renderer: eframe::Renderer::Glow,
            ..Default::default()
        },
        Box::new(move |cc| {
            setup(&cc.egui_ctx);
            let mut app = App {
                mode,
                ws: None,
                recent,
                cache,
                starter: Starter::default(),
                opening: None,
                error: String::new(),
                check,
                closing: false,
                #[cfg(windows)]
                pending_resize: None,
                #[cfg(windows)]
                corners: Default::default(),
                requested: false,
                ready_frames: 0,
                begin: Instant::now(),
                sidebar: true,
            };
            match mode {
                Mode::Reader => app.read_manual(&cc.egui_ctx),
                Mode::Editor => {
                    if let Some(p) = std::env::args_os().nth(1) {
                        app.open_editor(&cc.egui_ctx, PathBuf::from(p), false);
                    }
                }
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("GPU 창을 열지 못했습니다. {e}"))?;
    Ok(())
}
