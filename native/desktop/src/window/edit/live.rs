//! Live preview edits one source span in place. The YAML/header, list, code
//! fence or paragraph's neighbours continue to use the native Article renderer.
//! The source editor and Live share the same document, selection and undo stack.
use super::super::workspace::local_url;
use super::*;
use egui::{text::CCursorRange, text_edit::TextEditState};
use std::ops::Range;

mod model;
mod pane;
#[cfg(test)]
mod tests;
use model::{cursor_at, shift, Block};

pub(super) struct Prepared {
    source: String,
    blocks: Vec<Block>,
}

impl Prepared {
    pub(super) fn new(source: String, data: &Value, doc: &scraper::Html) -> Self {
        use serde::Deserialize;
        let locations = Vec::<model::Location>::deserialize(&data["live"]).unwrap_or_default();
        let blocks = model::render(&source, locations, doc);
        Self { source, blocks }
    }
}

#[derive(Default)]
pub(super) struct Live {
    incoming: Option<Prepared>,
    deferred: Option<Vec<Block>>,
    mapped: String,
    blocks: Vec<Block>,
    active: Option<Editing>,
    composing: bool,
    last_edit: Option<f64>,
    burst_started: f64,
}
struct Editing {
    index: usize,
    field: Range<usize>,
    focus: Option<Focus>,
}
#[derive(Clone, Copy)]
enum Focus {
    Click(egui::Pos2),
    Start,
    Restore(CCursorRange),
}
#[derive(Clone, Copy)]
enum Command {
    Open(usize, Focus),
    Add(Option<usize>),
    Done,
    Format(&'static str),
    History(bool),
}

fn cursor(ctx: &egui::Context, id: Id) -> CCursorRange {
    TextEditState::load(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .unwrap_or_default()
}

impl Live {
    pub(super) fn receive(&mut self, prepared: Prepared) {
        self.incoming = Some(prepared);
    }

    fn restore(&mut self, ctx: &egui::Context, id: Id, source: &str) {
        // A format command, the link dialog, or an undo may have changed
        // the shared source. Only reuse the field if its neighbours match.
        let Some(index) = self.active.as_ref().map(|a| a.index) else {
            return;
        };
        if self.rebase(index, source) {
            let active = self.active.as_mut().unwrap();
            let base = cursor_at(source, active.field.start);
            active.focus = Some(Focus::Restore(shift(
                cursor(ctx, id),
                -(base as isize),
                source[active.field.clone()].chars().count(),
            )));
            self.last_edit = None;
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context, id: Id) -> Option<Command> {
        let focused = ctx.memory(|m| m.focused());
        if focused.is_some_and(|f| f != id.with("inline") && f != id) {
            return None;
        }
        let ime = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Ime(_))));
        if ime {
            ctx.input(|i| {
                for event in &i.events {
                    if let egui::Event::Ime(ev) = event {
                        self.composing =
                            matches!(ev, egui::ImeEvent::Enabled | egui::ImeEvent::Preedit(_));
                    }
                }
            });
        }
        if ime
            || self.composing
            || !ctx.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
            })
        {
            return None;
        }
        let caret = cursor(ctx, id.with("inline"));
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::COMMAND, Key::Y)
            {
                return Some(Command::History(true));
            }
            if i.consume_key(Modifiers::COMMAND, Key::Z) {
                return Some(Command::History(false));
            }
            if let Some(active) = &self.active {
                let n = active.index;
                if i.consume_key(Modifiers::NONE, Key::Escape)
                    || i.consume_key(Modifiers::COMMAND, Key::Enter)
                {
                    return Some(Command::Done);
                }
                if i.consume_key(Modifiers::SHIFT, Key::Tab) {
                    return Some(if n == 0 {
                        Command::Done
                    } else {
                        Command::Open(n - 1, Focus::Start)
                    });
                }
                if i.consume_key(Modifiers::NONE, Key::Tab) {
                    return Some(if n + 1 < self.blocks.len() {
                        Command::Open(n + 1, Focus::Start)
                    } else {
                        Command::Add(Some(n))
                    });
                }
                for (key, tool) in [(Key::B, "bold"), (Key::I, "italic"), (Key::K, "link")] {
                    if !self.blocks[n].range.is_empty() && i.consume_key(Modifiers::COMMAND, key) {
                        return Some(Command::Format(tool));
                    }
                }
                if (self.blocks[n].heading() || self.blocks[n].tag == "p")
                    && !self.blocks[n].range.is_empty()
                    && !i.modifiers.shift
                    && caret.is_empty()
                    && caret.primary.index == self.mapped[active.field.clone()].chars().count()
                    && i.consume_key(Modifiers::NONE, Key::Enter)
                {
                    return Some(Command::Add(Some(n)));
                }
            } else if i.consume_key(Modifiers::NONE, Key::F2) {
                return Some(if self.blocks.is_empty() {
                    Command::Add(None)
                } else {
                    Command::Open(
                        self.blocks
                            .iter()
                            .position(|b| b.tag != "yaml")
                            .unwrap_or(0),
                        Focus::Start,
                    )
                });
            }
            None
        })
    }

    fn history(&mut self, ctx: &egui::Context, id: Id, source: &mut String, redo: bool) -> bool {
        let mut state = TextEditState::load(ctx, id).unwrap_or_default();
        let mut undo = state.undoer();
        let mut current = (
            state.cursor.char_range().unwrap_or_default(),
            source.clone(),
        );
        // egui stores cursor and source together. Skip cursor-only steps.
        while let Some(step) = if redo {
            undo.redo(&current)
        } else {
            undo.undo(&current)
        } {
            current = step.clone();
            if current.1 != *source {
                break;
            }
        }
        state.cursor.set_char_range(Some(current.0));
        state.set_undoer(undo);
        state.store(ctx, id);
        if current.1 == *source {
            return false;
        }
        *source = current.1;
        self.restore(ctx, id, source);
        true
    }
}

impl Editor {
    pub(super) fn live_ui(&mut self, ui: &mut Ui, s: &Session, rect: Rect) -> Result<()> {
        let ctx = ui.ctx().clone();
        let id = self.source_id();
        if self.live.mapped != self.source {
            self.live.restore(&ctx, id, &self.source);
        }
        self.live.refresh(&self.source);
        let mut command = if self.modal_open() {
            None
        } else {
            self.live.shortcuts(&ctx, id)
        };
        let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 44.));
        if let Some(action) = self.live.toolbar(ui, bar, &self.file) {
            command = Some(action)
        }
        let body = Rect::from_min_max(bar.left_bottom(), rect.max);
        if self.live.incoming.is_none()
            && self.draft.is_null()
            && self.diagnostic.is_empty()
            && self.live.active.is_none()
            && (self.pending.is_some() || self.due.is_some())
        {
            widgets::child(ui, body, "live-loading").centered_and_justified(|ui| ui.spinner());
            return Ok(());
        }
        let file = self.draft["path"].as_str().unwrap_or_default();
        let media = &self.draft["media"];
        let mut load = |link: &str| {
            let (name, _) = local_url(file, link)?;
            let path = PathBuf::from(media[&name].as_str()?).canonicalize().ok()?;
            if !path.starts_with(s.root.canonicalize().ok()?)
                || !path.is_file()
                || path.metadata().ok()?.len() > 20 * 1024 * 1024
            {
                return None;
            }
            fs::read(path).ok()
        };
        let mut changed = false;
        let mut inner = widgets::child(ui, body, "live");
        let scroll = egui::ScrollArea::vertical()
            .id_salt(id.with("live-scroll"))
            .auto_shrink([false, false])
            .scroll_source(egui::scroll_area::ScrollSource {
                drag: false,
                ..egui::scroll_area::ScrollSource::ALL
            });
        scroll.show(&mut inner, |ui| {
            let bounds = widgets::document_bounds(ui.available_rect_before_wrap(), true);
            let mut page = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(id.with("live-page"))
                    .max_rect(bounds)
                    .layout(Layout::top_down(Align::Min)),
            );
            page.spacing_mut().item_spacing = Vec2::ZERO;
            // A measured, read-only block has stable geometry until its
            // source, available width or display scale changes. The focused
            // field must still process IME and caret events outside the clip.
            let width = page.available_width();
            let scale = page.ctx().pixels_per_point();
            let clip = page.clip_rect().expand(36.);
            for n in 0..self.live.blocks.len() {
                let active = self.live.active.as_ref().is_some_and(|a| a.index == n);
                let block = &self.live.blocks[n];
                if !active && block.tag == "yaml" && block.article.is_none() {
                    continue;
                }
                if !active && block.range.is_empty() {
                    continue;
                }
                if page.min_rect().height() > 0. {
                    page.add_space(if block.heading() {
                        24.
                    } else if n > 0 && self.live.blocks[n - 1].heading() {
                        8.
                    } else {
                        12.
                    });
                }
                if !active {
                    if let Some((w, dpi, h)) = block.measured {
                        let top = page.cursor().top();
                        if w == width
                            && dpi == scale
                            && (top > clip.bottom() || top + h < clip.top())
                        {
                            page.add_space(h);
                            continue;
                        }
                    }
                }
                let rendered = page.push_id(n, |page| {
                    if active {
                        changed = self.live.field(page, id, &mut self.source);
                    } else if let Some(action) = self.live.show_block(page, n, &mut load) {
                        command = Some(action);
                    }
                });
                if !active {
                    self.live.blocks[n].measured =
                        Some((width, scale, rendered.response.rect.height()));
                }
            }
            page.add_space(16.);
            if widgets::button(&mut page, "문단 추가", "plus", false, true) {
                command = Some(Command::Add(self.live.blocks.len().checked_sub(1)));
            }
            ui.allocate_space(vec2(1., page.min_rect().height() + 72.));
        });
        if !self.modal_open() {
            // Clicking into the page margin finishes an edit. Keep the
            // selection intact for toolbar buttons and for the link dialog.
            if command.is_none()
                && self.live.active.is_some()
                && ctx.input(|i| {
                    i.pointer.primary_clicked()
                        && i.pointer.interact_pos().is_some_and(|p| body.contains(p))
                })
                && !ctx.memory(|m| m.has_focus(id.with("inline")))
            {
                command = Some(Command::Done);
            }
            match command {
                Some(Command::Format(name)) => {
                    self.tool(&ctx, name);
                    self.live.restore(&ctx, id, &self.source);
                }
                Some(Command::History(redo)) => {
                    changed |= self.live.history(&ctx, id, &mut self.source, redo)
                }
                Some(Command::Open(n, focus)) => self.live.activate(n, focus),
                Some(Command::Add(after)) => self.live.add_after(after),
                Some(Command::Done) => {
                    ctx.memory_mut(|m| m.surrender_focus(id.with("inline")));
                    self.live.blur();
                }
                None => {}
            }
        }
        if changed {
            self.changed(false);
        }
        if changed || command.is_some() {
            ctx.request_repaint();
        }
        Ok(())
    }
}
