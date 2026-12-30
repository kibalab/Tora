//! Native presentation of the static content produced by Tora.
//! Keep the document data independent of egui; no DOM or scripting runtime.
use eframe::egui::{
    self,
    text::{LayoutJob, TextFormat},
    Color32, FontId, Frame, Label, ScrollArea, Sense, Stroke, Ui,
};
use resvg::{tiny_skia, usvg};
use scraper::{ElementRef, Html, Selector};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

pub struct Article {
    title: String,
    header: Option<Header>,
    editor: bool,
    select_all: bool,
    headings: Vec<(String, String, u8)>,
    active: Option<String>,
    choices: Choices,
    blocks: Vec<Block>,
    id: egui::Id,
    pictures: HashMap<egui::Id, Option<Picture>>,
    layout: Layout,
    diagrams: diagram::Rasters,
}
struct Picture {
    texture: egui::TextureHandle,
    size: egui::Vec2,
}
type Runs = Vec<(String, Style)>;
#[derive(Default, Clone)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    quiet: bool,
    href: Option<String>,
}
enum Block {
    Panel(Box<panel::Panel>),
    Practice(String, String, Option<Arc<std::sync::atomic::AtomicBool>>),
    Diagram(diagram::Diagram),
    Directory(Vec<DirectoryLink>),
    Anchor(String),
    Text(u8, Runs),
    Code(Snippet),
    Variants(String, Vec<(String, Vec<Block>)>),
    Quote(Vec<Block>),
    Item(String, Vec<Block>),
    Table(Vec<Vec<Runs>>, Layout),
    Details(String, Vec<Block>),
    Image {
        src: String,
        alt: String,
        href: Option<String>,
    },
    Rule,
}
struct DirectoryLink {
    href: String,
    title: String,
    note: String,
    icon: String,
}
fn select(query: &str) -> Selector {
    Selector::parse(query).expect("built-in article selector")
}
fn plain(el: ElementRef<'_>) -> String {
    el.text().collect::<String>().trim().to_owned()
}
fn attr(el: ElementRef<'_>, name: &str) -> String {
    el.attr(name).unwrap_or_default().to_owned()
}

mod choices;
mod code;
mod diagram;
mod panel;
mod prose;
use self::{choices::Choices, code::Snippet, prose::Theme};

#[derive(Default)]
struct Header {
    group: Vec<(String, String, Option<String>)>,
    summary: String,
}
impl Header {
    fn parse(el: ElementRef<'_>) -> Self {
        let mut group = vec![];
        if let Some(nav) = el.select(&select(".kd-group")).next() {
            for part in nav.child_elements() {
                group.push((
                    plain(part),
                    attr(part, "class"),
                    part.attr("href").map(str::to_owned),
                ));
            }
        }
        Header {
            group,
            summary: el
                .select(&select("p"))
                .next()
                .map(plain)
                .unwrap_or_default(),
        }
    }
}
impl Article {
    #[cfg(test)]
    pub fn parse(html: &str) -> Self {
        let doc = Html::parse_document(html);
        Self::from_document(&doc, html)
    }
    pub(crate) fn from_document(doc: &Html, source: &str) -> Self {
        let first = |query: &str| doc.select(&select(query)).next();
        let title = first(".kd-page-head h1, #kd-content h1")
            .map(plain)
            .unwrap_or_default();
        let mut blocks = vec![];
        let header = first(".kd-page-head").map(Header::parse);
        if let Some(body) = first("#kd-content") {
            parse_children(body, 0, &mut blocks);
            // Keep the end-of-page summary in sync even when the viewport
            // culls an off-screen panel. The flags belong to one document.
            fn connect(
                blocks: &mut [Block],
                map: &mut HashMap<String, Arc<std::sync::atomic::AtomicBool>>,
            ) {
                for block in blocks {
                    match block {
                        Block::Panel(panel) => panel.bind_summary(map),
                        Block::Practice(id, _, flag) => *flag = map.get(id).cloned(),
                        Block::Variants(_, cases) => {
                            for (_, body) in cases {
                                connect(body, map)
                            }
                        }
                        Block::Item(_, body) | Block::Details(_, body) | Block::Quote(body) => {
                            connect(body, map)
                        }
                        _ => {}
                    }
                }
            }
            connect(&mut blocks, &mut HashMap::new());
        }
        let headings = doc
            .select(&select("#kd-content h2[id], #kd-content h3[id]"))
            .map(|h| {
                (
                    attr(h, "id"),
                    plain(h),
                    if h.value().name() == "h2" { 2 } else { 3 },
                )
            })
            .collect();
        let choices = Choices::parse(doc);
        Self {
            title,
            header,
            blocks,
            headings,
            active: None,
            choices,
            editor: false,
            select_all: false,
            id: egui::Id::new(source),
            pictures: HashMap::new(),
            layout: Layout::default(),
            diagrams: diagram::Rasters::default(),
        }
    }

    // Each Live block is already a node of one validated preview document.
    // Keep only the native representation, never the borrowed scraper tree.
    pub(crate) fn from_element(doc: &Html, el: ElementRef<'_>, id: egui::Id) -> Self {
        let mut blocks = vec![];
        let mut title = String::new();
        let mut header = None;
        if el.value().classes().any(|class| class == "kd-page-head") {
            title = el
                .select(&select("h1"))
                .next()
                .map(plain)
                .unwrap_or_default();
            header = Some(Header::parse(el));
        } else if visible_element(el) {
            if let Some(id) = el.attr("id") {
                blocks.push(Block::Anchor(id.to_owned()));
            }
            push_block(el, 0, &Style::default(), None, &mut blocks);
        }
        let choices = if blocks.iter().any(|b| matches!(b, Block::Variants(..))) {
            let mut choices = Choices::parse(doc);
            // The Live toolbar edits page controls separately.
            choices.clear_page_controls();
            choices
        } else {
            Choices::default()
        };
        Self {
            title,
            header,
            blocks,
            choices,
            editor: true,
            select_all: false,
            active: None,
            headings: Vec::new(),
            id,
            pictures: HashMap::new(),
            layout: Layout::default(),
            diagrams: diagram::Rasters::default(),
        }
    }
    pub(crate) fn prepare_for_cache(&mut self) {
        self.pictures.clear();
        self.diagrams.clear();
        self.layout = Layout::default();
        self.active = None;
        self.select_all = false;
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn editor_mode(&mut self, active: bool) {
        self.editor = active
    }
    pub fn headings(&self) -> &[(String, String, u8)] {
        &self.headings
    }
    pub fn active_heading(&self) -> Option<&str> {
        self.active.as_deref()
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        anchor: Option<&str>,
        image: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
    ) -> Option<String> {
        // Label::selectable handles drags, shift+arrows and copy of individual
        // paragraphs. Select-all must also include text outside the viewport.
        if ui.input(|i| i.pointer.any_pressed() || i.key_pressed(egui::Key::Escape))
            || ui.memory(|m| m.focused().is_some())
        {
            self.select_all = false;
        }
        if !self.editor
            && ui.memory(|m| m.focused().is_none())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A))
        {
            self.select_all = true;
        }
        let copy = self.select_all && ui.input(|i| i.events.contains(&egui::Event::Copy));
        let theme = Theme::new(ui, self.editor, self.select_all);
        let metrics = Metrics {
            width: ui.available_width(),
            viewport: egui::vec2(theme.viewport, ui.ctx().screen_rect().height()),
            pixels_per_point: ui.ctx().pixels_per_point(),
            dark: ui.visuals().dark_mode,
            editor: self.editor,
        };
        self.layout.prepare(metrics, self.blocks.len());
        let mut view = View {
            anchor: anchor.map(|s| s.trim_start_matches('#')),
            clicked: None,
            pictures: &mut self.pictures,
            diagrams: &mut self.diagrams,
            image,
            theme,
            metrics,
            needs_frame: false,
            cull: !copy && !ui.ctx().options(|o| o.screen_reader),
            choices: &mut self.choices,
            active: None,
            copy: copy.then(String::new),
        };
        ui.push_id(self.id, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            if let Some(header) = &self.header {
                view.header(
                    ui,
                    header,
                    &self.title,
                    !matches!(self.blocks.first(), Some(Block::Directory(_))),
                )
            }
            view.blocks(ui, &mut self.blocks, &mut self.layout.sizes);
        });
        self.active = view
            .active
            .or_else(|| self.headings.first().map(|(id, _, _)| id.clone()));
        if let Some(text) = view.copy {
            ui.ctx().copy_text(text.trim_end().to_owned());
        }
        view.clicked
    }
}
fn flush(runs: &mut Runs, level: u8, blocks: &mut Vec<Block>) {
    if runs.iter().any(|(text, _)| !text.trim().is_empty()) {
        blocks.push(Block::Text(level, std::mem::take(runs)));
    } else {
        runs.clear()
    }
}
fn parse_children(el: ElementRef<'_>, depth: usize, blocks: &mut Vec<Block>) {
    let level = match el.value().name() {
        "h1" => 1,
        "h2" => 2,
        "h3" => 3,
        "h4" | "h5" | "h6" => 4,
        _ => 0,
    };
    let mut runs = Runs::new();
    walk(el, depth, level, &Style::default(), &mut runs, blocks);
    flush(&mut runs, level, blocks);
}

fn walk(
    el: ElementRef<'_>,
    depth: usize,
    level: u8,
    style: &Style,
    runs: &mut Runs,
    blocks: &mut Vec<Block>,
) {
    if depth > 64 {
        return;
    }
    let ordered = el.value().name() == "ol";
    let mut number = el
        .attr("start")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1);
    for node in el.children() {
        if let Some(text) = node.value().as_text() {
            if runs.is_empty() && text.trim().is_empty() {
                continue;
            }
            runs.push((text.replace(['\n', '\t'], " "), style.clone()));
            continue;
        }
        let Some(child) = ElementRef::wrap(node) else {
            continue;
        };
        let name = child.value().name();
        if !visible_element(child) {
            continue;
        }
        if let Some(id) = child.attr("id") {
            blocks.push(Block::Anchor(id.to_owned()))
        }
        match name {
            "br" => runs.push(("\n".into(), style.clone())),
            "input" if child.attr("type") == Some("checkbox") => runs.push((
                (if child.attr("checked").is_some() {
                    "[x] "
                } else {
                    "[ ] "
                })
                .into(),
                style.clone(),
            )),
            "strong" | "b" | "i" | "em" | "small" | "a" | "code" | "kbd" | "span" | "s" | "del"
            | "mark" | "u" | "sup" | "sub" => {
                let mut s = style.clone();
                match name {
                    "strong" | "b" | "mark" => s.bold = true,
                    "em" | "i" => s.italic = true,
                    "small" => s.quiet = true,
                    "s" | "del" => s.strike = true,
                    "a" => s.href = child.attr("href").map(str::to_owned),
                    "code" | "kbd" => s.code = true,
                    _ => {}
                }
                walk(child, depth + 1, level, &s, runs, blocks)
            }
            _ => {
                flush(runs, level, blocks);
                push_block(child, depth, style, ordered.then_some(number), blocks);
                if name == "li" {
                    number = number.saturating_add(1);
                }
            }
        }
    }
}

fn visible_element(child: ElementRef<'_>) -> bool {
    let name = child.value().name();
    !(child.attr("class") == Some("kd-fallback")
        || child.attr("hidden").is_some()
        || child.attr("aria-hidden") == Some("true")
        || matches!(
            name,
            "style" | "script" | "button" | "noscript" | "template" | "svg" | "select" | "summary"
        ))
}
fn push_block(
    child: ElementRef<'_>,
    depth: usize,
    style: &Style,
    number: Option<u32>,
    blocks: &mut Vec<Block>,
) {
    let name = child.value().name();
    match name {
        "section" if child.attr("data-tora-panel").is_some() => {
            if let Some(panel) = panel::Panel::parse(&attr(child, "data-tora-panel")) {
                blocks.push(Block::Panel(Box::new(panel)));
            } else {
                blocks.push(Block::Text(
                    0,
                    vec![("Invalid component".into(), Style::default())],
                ))
            }
        }
        "li" if child.attr("data-check") == Some("component") => {
            if let Some(title) = child.select(&select("h3")).next() {
                blocks.push(Block::Practice(
                    attr(child, "data-step"),
                    plain(title),
                    None,
                ));
            }
        }
        "ul" if child.attr("class") == Some("kd-directory") => {
            let entries = child
                .select(&select("li > a"))
                .map(|a| {
                    let label = |class: &str| {
                        a.select(&select(class))
                            .next()
                            .map(plain)
                            .unwrap_or_default()
                    };
                    DirectoryLink {
                        href: attr(a, "href"),
                        title: label(".kd-directory-title"),
                        note: label(".kd-directory-note"),
                        icon: a
                            .select(&select("svg"))
                            .next()
                            .map(|svg| svg.html())
                            .unwrap_or_default(),
                    }
                })
                .collect();
            blocks.push(Block::Directory(entries));
        }
        "div" if child.attr("class") == Some("kd-variants") => {
            let cases = child
                .child_elements()
                .filter_map(|branch| {
                    let id = branch.attr("data-case")?;
                    let mut content = vec![];
                    parse_children(branch, depth + 1, &mut content);
                    Some((id.to_owned(), content))
                })
                .collect();
            blocks.push(Block::Variants(attr(child, "data-group"), cases))
        }
        "pre" => blocks.push(Block::Code(Snippet::parse(child))),
        "img" => blocks.push(Block::Image {
            src: attr(child, "src"),
            alt: attr(child, "alt"),
            href: style.href.clone(),
        }),
        "figure" if child.attr("class") == Some("kd-diagram") => {
            blocks.push(Block::Diagram(diagram::Diagram::parse(child)))
        }
        "table" => {
            let mut rows = vec![];
            for tr in child
                .child_elements()
                .flat_map(|section| section.child_elements())
                .filter(|tr| tr.value().name() == "tr")
            {
                let mut row = vec![];
                for cell in tr.child_elements() {
                    let mut text = vec![];
                    let mut inline = vec![];
                    let s = Style {
                        bold: cell.value().name() == "th",
                        ..Default::default()
                    };
                    walk(cell, depth + 1, 0, &s, &mut text, &mut inline);
                    for block in inline {
                        if let Block::Image { alt, .. } = block {
                            text.push((alt, s.clone()))
                        }
                    }
                    row.push(text);
                }
                if !row.is_empty() {
                    rows.push(row)
                }
            }
            if !rows.is_empty() {
                blocks.push(Block::Table(rows, Layout::default()))
            }
        }
        "hr" => blocks.push(Block::Rule),
        "blockquote" | "li" | "details" => {
            let mut children = vec![];
            parse_children(child, depth + 1, &mut children);
            blocks.push(match name {
                "blockquote" => Block::Quote(children),
                "li" => {
                    let marker = number.map_or_else(|| "•".into(), |n| format!("{n}."));
                    Block::Item(marker, children)
                }
                _ => Block::Details(
                    child
                        .child_elements()
                        .find(|item| item.value().name() == "summary")
                        .map(plain)
                        .unwrap_or_default(),
                    children,
                ),
            })
        }
        _ => parse_children(child, depth + 1, blocks),
    }
}

// Only retain bounds, never a Galley (whose glyph atlas can be replaced).
// A pushed child and advance_cursor_after_rect each consume exactly one egui
// auto ID. Switching between the two preserves later widget IDs on scroll.
#[derive(Clone, Copy, PartialEq)]
struct Metrics {
    width: f32,
    viewport: egui::Vec2,
    pixels_per_point: f32,
    dark: bool,
    editor: bool,
}
#[derive(Default)]
struct Layout {
    metrics: Option<Metrics>,
    sizes: Vec<Option<egui::Vec2>>,
}
impl Layout {
    fn prepare(&mut self, metrics: Metrics, len: usize) {
        if self.metrics != Some(metrics) {
            self.sizes.clear();
            self.metrics = Some(metrics);
        }
        self.sizes.resize(len, None);
    }
}

fn skip_offscreen(ui: &mut Ui, pos: egui::Pos2, size: Option<egui::Vec2>) -> bool {
    let Some(size) = size else { return false };
    let rect = egui::Rect::from_min_size(pos, size);
    if rect.intersects(ui.clip_rect().expand(72.)) {
        return false;
    }
    ui.advance_cursor_after_rect(rect);
    true
}

struct View<'a> {
    metrics: Metrics,
    needs_frame: bool,
    cull: bool,
    anchor: Option<&'a str>,
    clicked: Option<String>,
    pictures: &'a mut HashMap<egui::Id, Option<Picture>>,
    diagrams: &'a mut diagram::Rasters,
    image: &'a mut dyn FnMut(&str) -> Option<Vec<u8>>,
    theme: Theme,
    choices: &'a mut Choices,
    active: Option<String>,
    copy: Option<String>,
}
impl View<'_> {
    fn record(&mut self, text: &str) {
        if let Some(buffer) = &mut self.copy {
            buffer.push_str(text);
            buffer.push('\n');
        }
    }
    fn blocks(&mut self, ui: &mut Ui, blocks: &mut [Block], sizes: &mut [Option<egui::Vec2>]) {
        let mut previous: Option<&Block> = None;
        let mut anchor = None;
        for (i, block) in blocks.iter_mut().enumerate() {
            if let Block::Anchor(id) = block {
                self.needs_frame |= sizes.is_empty();
                anchor = Some(id.as_str());
                continue;
            }
            let gap = match (previous, &*block) {
                (None, _) => 0.,
                (_, Block::Text(2 | 3, _)) => 24.,
                (_, Block::Text(4, _)) => 20.,
                (Some(Block::Text(1..=4, _)), _) => 8.,
                (Some(Block::Diagram(_)), _) | (_, Block::Diagram(_)) => 16.,
                (_, Block::Rule) | (Some(Block::Rule), _) => 20.,
                (Some(Block::Item(..)), Block::Item(..)) => 4.,
                _ => 12.,
            };
            ui.add_space(gap);
            if let Some(id) = anchor {
                if self.anchor == Some(id) {
                    ui.scroll_to_rect(
                        egui::Rect::from_min_size(
                            ui.next_widget_position() - egui::vec2(0., 24.),
                            egui::Vec2::ZERO,
                        ),
                        Some(egui::Align::Min),
                    );
                }
                if matches!(block, Block::Text(2 | 3, _))
                    && ui.next_widget_position().y <= ui.clip_rect().top() + 60.
                {
                    self.active = Some(id.into())
                }
            }
            let current = anchor.take();
            if let Some(size) = sizes.get_mut(i) {
                if self.cull && skip_offscreen(ui, ui.next_widget_position(), *size) {
                    previous = Some(block);
                    continue;
                }
                self.needs_frame = false;
                let bounds = ui
                    .push_id(i, |ui| self.block(ui, block, current))
                    .response
                    .rect;
                *size = (!self.needs_frame).then_some(bounds.size());
            } else {
                ui.push_id(i, |ui| self.block(ui, block, current));
            }
            previous = Some(block);
        }
    }
    fn picture(&mut self, ui: &Ui, src: &str) -> Option<(egui::TextureId, egui::Vec2)> {
        let key = egui::Id::new(("article-image", src));
        let picture = self.pictures.entry(key).or_insert_with(|| {
            let bytes = (self.image)(src)?;
            let (pixels, size) = if src
                .split(['?', '#'])
                .next()?
                .to_ascii_lowercase()
                .ends_with(".svg")
            {
                svg_image(std::str::from_utf8(&bytes).ok()?, None)?
            } else {
                raster_image(&bytes)?
            };
            let texture = ui.ctx().load_texture(
                format!("article-{key:?}"),
                pixels,
                egui::TextureOptions::LINEAR,
            );
            Some(Picture { texture, size })
        });
        picture
            .as_ref()
            .map(|photo| (photo.texture.id(), photo.size))
    }
    fn block(&mut self, ui: &mut Ui, block: &mut Block, anchor: Option<&str>) {
        let accent = self.theme.tone;
        match block {
            Block::Panel(panel) => panel.show(ui, &self.theme),
            Block::Practice(_, title, done) => {
                let passed = done
                    .as_ref()
                    .is_some_and(|status| status.load(std::sync::atomic::Ordering::Relaxed));
                ui.horizontal_wrapped(|ui| {
                    if done.is_some() {
                        ui.colored_label(
                            if passed { accent } else { self.theme.sub },
                            if passed { "✓" } else { "○" },
                        );
                    }
                    ui.label(title.as_str());
                });
            }
            Block::Text(level, text) => {
                self.text(ui, text, *level, ui.available_width(), anchor);
            }
            Block::Rule => {
                ui.separator();
            }
            Block::Quote(body) => {
                Frame::new()
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(16, 12))
                    .fill(self.theme.tint())
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        self.blocks(ui, body, &mut []);
                    });
            }
            Block::Details(title, body) => {
                self.needs_frame = true;
                egui::CollapsingHeader::new(title.as_str())
                    .id_salt("details")
                    .show(ui, |ui| self.blocks(ui, body, &mut []));
            }
            Block::Item(marker, children) => {
                let pos = ui.next_widget_position();
                if marker == "•" {
                    ui.painter()
                        .circle_filled(pos + egui::vec2(9., 14.), 2.35, self.theme.sub);
                } else {
                    ui.painter().text(
                        pos + egui::vec2(19., 13.35),
                        egui::Align2::RIGHT_CENTER,
                        marker.as_str(),
                        self.theme.font(15., false),
                        self.theme.sub,
                    );
                }
                if let Some(buffer) = &mut self.copy {
                    buffer.push_str(marker);
                    buffer.push(' ')
                }
                Frame::new()
                    .inner_margin(egui::Margin {
                        left: 23,
                        ..Default::default()
                    })
                    .show(ui, |ui| self.blocks(ui, children, &mut []));
            }
            Block::Table(rows, layout) => self.table(ui, rows, layout),
            Block::Directory(entries) => self.directory(ui, entries),
            Block::Code(code) => self.code(ui, code),
            Block::Variants(axis, cases) => {
                self.needs_frame = true;
                let current = self.choices.picker(ui, axis, Some(cases), &self.theme);
                if let Some((_, content)) = cases
                    .iter_mut()
                    .find(|(id, _)| Some(id) == current.as_ref())
                {
                    self.blocks(ui, content, &mut []);
                }
            }
            Block::Diagram(d) => self.diagram(ui, d),
            Block::Image { src, alt, href } => {
                if let Some((texture, size)) = self.picture(ui, src) {
                    ui.vertical_centered(|ui| {
                        let size = size * (ui.available_width().max(1.) / size.x).min(1.);
                        let mut widget = egui::Image::new((texture, size)).corner_radius(10);
                        if href.is_some() {
                            widget = widget.sense(Sense::click())
                        }
                        let response = ui.add(widget).on_hover_text(alt.as_str());
                        if let Some(link) = href {
                            if response
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.clicked = Some(link.clone());
                            }
                        }
                    });
                } else {
                    ui.weak(alt.as_str());
                }
            }
            Block::Anchor(_) => {}
        }
    }
}

// The asset callback is the only document-controlled input for external files.
// Decode with bounded allocations and disallow nested references in SVG.
fn raster_image(bytes: &[u8]) -> Option<(egui::ColorImage, egui::Vec2)> {
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    decoder.limits(limits);
    let img = decoder.decode().ok()?;
    let img = if img.width().max(img.height()) > 2048 {
        img.thumbnail(2048, 2048)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    Some((
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
        egui::vec2(w as f32, h as f32),
    ))
}

fn svg_image(svg: &str, diagram: Option<bool>) -> Option<(egui::ColorImage, egui::Vec2)> {
    let mut options = usvg::Options {
        style_sheet: diagram.map(diagram_css),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    // Topic icons contain only paths. The first scroll into a directory
    // can skip font discovery entirely.
    if svg.contains("text") {
        options.fontdb = crate::fonts::database();
        options.font_family = options
            .fontdb
            .family_name(&usvg::fontdb::Family::SansSerif)
            .into();
    }
    let tree = usvg::Tree::from_str(svg, &options).ok()?;
    let size = egui::vec2(tree.size().width(), tree.size().height());
    let scale = (2048. / size.x.max(size.y)).min(2.);
    let w = (size.x * scale).ceil() as u32;
    let h = (size.y * scale).ceil() as u32;
    let mut surface = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut surface.as_mut(),
    );
    Some((
        egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], surface.data()),
        size,
    ))
}

// The compiled diagrams carry semantic classes, with colors normally supplied
// by web/diagrams.css. usvg needs resolved colors rather than CSS variables.
fn diagram_css(dark: bool) -> String {
    let (bg, ink, line, sub, blue, tint, gold, mint) = if dark {
        (
            "#1d2027", "#eef1f8", "#515866", "#a8b0be", "#99baff", "#243751", "#493922", "#1d403c",
        )
    } else {
        (
            "#ffffff", "#191e28", "#c4cbd5", "#626c7b", "#2059ba", "#e8effc", "#fff3da", "#e1f8f2",
        )
    };
    let mut css = format!(
        "
        svg {{stroke-linejoin:round;stroke-linecap:round}}
        .md-text,text {{fill:{ink}}} .md-bold {{font-weight:bold}}
        .md-accent,.md-fill {{fill:{blue}}} .md-muted,.md-tip {{fill:{sub}}}
        .md-node,.md-subtle,.md-hollow {{fill:{bg};stroke:{line};stroke-width:1.25}}
        .md-panel {{fill:{blue};fill-opacity:0.04;stroke:{line};stroke-dasharray:4 4}}
        .md-primary {{fill:{tint};stroke:{blue};stroke-width:1.35}}
        .md-note {{fill:{gold};stroke:#c88c36;stroke-width:1.25}}
        .md-mint {{fill:{mint};stroke:#349c88;stroke-width:1.25}}
        .md-line,.md-rule,.md-rim,.md-ring {{fill:none;stroke:{sub};stroke-width:1.55}}
        .md-rule {{stroke:{line};stroke-width:1}}
        .md-rim {{stroke:#349c88}} .md-ring {{stroke:{blue}}}
        .md-heavy {{stroke-width:3}} .md-dashed {{stroke-dasharray:5 5}}
        .md-mask {{fill:{bg};stroke:none}} .md-slice {{stroke:{bg};stroke-width:2}}
    "
    );
    for (i, color) in [
        blue, "#28aa92", "#a57ad9", "#d38a2d", "#ce5974", "#4386a6", "#7a9134", "#737795",
    ]
    .iter()
    .enumerate()
    {
        let n = i + 1;
        css.push_str(&format!(
            ".md-series-{n} {{fill:{color}}} .md-track-{n} {{stroke:{color}}}\n"
        ));
    }
    css
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn article_selects_prose_preserves_code_and_decodes_html() {
        let page = Article::parse(
            r##"<nav>discard</nav><header class="kd-page-head"><h1>Tora &amp; Native</h1></header>
        <article id="kd-content"><h2 id="intro">Intro</h2><p><a href="../?os=mac&amp;x=1#next"><em>start</em></a> <code>here</code></p>
        <div hidden>hidden</div><script>ignore</script><pre data-title="hello.rs"><code><span class="hljs-keyword">let</span> a = &lt;T&gt;;
</code></pre><ol start="3"><li>First</li></ol><blockquote>Note</blockquote>
        <table><tr><th>Title</th><th>Docs</th></tr><tr><td>A</td><td><a href="#intro">B</a></td></tr></table></article><aside>discard</aside>"##,
        );
        assert_eq!(page.title(), "Tora & Native");
        let [Block::Anchor(id), Block::Text(2, _), Block::Text(0, p), Block::Code(code), Block::Item(number, _), Block::Quote(_), Block::Table(rows, _)] =
            page.blocks.as_slice()
        else {
            panic!("unexpected block sequence")
        };
        assert_eq!(id, "intro");
        assert!(p[0].1.italic && p[2].1.code);
        assert_eq!(p[0].1.href.as_deref(), Some("../?os=mac&x=1#next"));
        assert_eq!(code.label, "hello.rs");
        assert_eq!(code.source, "let a = <T>;\n");
        assert_eq!(page.headings(), &[("intro".into(), "Intro".into(), 2)]);

        assert_eq!(number, "3.");
        assert!(rows[0][0][0].1.bold);
        assert_eq!(rows[1][1][0].1.href.as_deref(), Some("#intro"));
        assert!(Article::parse("<h1>Outside</h1>").blocks.is_empty());
    }

    #[test]
    fn compiled_diagram_uses_theme_and_exposes_source() {
        let page = Article::parse(
            r#"<article id="kd-content"><figure class="kd-diagram">
            <figcaption>Flow</figcaption><details><summary><span class="md-show-code">Source</span></summary>
            <pre><code>graph TD</code></pre></details><div>
            <svg xmlns="http://www.w3.org/2000/svg" class="md-svg" width="100" height="40" viewBox="0 0 100 40">
            <rect class="md-primary" width="100" height="40"/><text class="md-text"><tspan x="5" y="23">문서</tspan></text></svg>
            </div></figure></article>"#,
        );
        let [Block::Diagram(d)] = page.blocks.as_slice() else {
            panic!("missing diagram")
        };
        assert_eq!(d.title, "Flow");
        assert_eq!(d.source_label, "Source");
        assert_eq!(d.code.as_ref().unwrap().source, "graph TD");
        let src = &d.svg;
        let (light, size) = svg_image(src, Some(false)).unwrap();
        let (dark, _) = svg_image(src, Some(true)).unwrap();
        assert_eq!(size, egui::vec2(100., 40.));
        assert_ne!(light.pixels[500], dark.pixels[500]);
        if crate::fonts::has_korean() {
            let no_text = src.replace("문서", "");
            let (background, _) = svg_image(&no_text, Some(false)).unwrap();
            assert!(light.pixels != background.pixels, "diagram label missing");
        }
        assert!(raster_image(b"bad image").is_none());
    }

    #[test]
    fn media_uses_callback_once_and_anchor_scrolls_to_heading() {
        let ctx = egui::Context::default();
        let mut page = Article::parse(&format!(
            r#"<article id="kd-content"><p><img alt="Preview" src="./media/logo.svg"/></p>{0}
            <h2 id="target">Examples</h2>{0}</article>"#,
            "<p>Text</p>".repeat(12)
        ));
        let mut calls = 0;
        let mut offset = 0.;
        for frame in 0..15 {
            let input = egui::RawInput {
                time: Some(frame as f64 * 0.1),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300., 180.),
                )),
                ..Default::default()
            };
            let _=ctx.run(input,|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    offset=ScrollArea::vertical().show(ui,|ui|{
                        page.show(ui,(frame==1).then_some("#target"),&mut |src|{
                            assert_eq!(src,"./media/logo.svg");
                            calls+=1;
                            Some(br#"<svg xmlns="http://www.w3.org/2000/svg" width="90" height="30"><rect width="15" height="10"/></svg>"#.to_vec())
                        });
                    }).state.offset.y;
                });
            });
        }
        assert_eq!(calls, 1);
        // The heading gap and anchor inset are both 24 px.
        let expected = 30. + 12. * (26.7 + 12.);
        assert!((offset - expected).abs() < 6., "scroll offset {offset}");
    }

    #[test]
    fn reader_select_all_copies_visible_branch_and_offscreen_content() {
        let ctx = egui::Context::default();
        let mut page = Article::parse(
            r#"<main id="kd-main">
            <header class="kd-page-head"><h1>Manual</h1></header>
            <div data-control="os" hidden></div>
            <article id="kd-content">
            <div class="kd-variants" data-group="os"><div data-case="windows"><strong class="kd-fallback">Windows</strong>Setup.exe</div><div data-case="mac">Setup.dmg</div></div>
            <div class="kd-variants" data-group="cpu"><div data-case="x64">Intel</div><div data-case="arm">Apple</div></div>
            <ul class="kd-directory"><li><a href="next/"><span class="kd-directory-title">Next</span><span class="kd-directory-note">More details</span></a></li></ul>
            <pre data-lang="rust"><code>let on = true;</code></pre>
            </article></main>
            <script id="kd-data" type="application/json">{"axes":{"os":{"default":"mac"},"cpu":{"options":{"x64":{"when":{"os":"windows"}},"arm":{"when":{"os":"mac"}}}}}}</script>"#,
        );
        // Exercise the cached offscreen path as well as the first paint.
        render_frame(&ctx, &mut page, 390., 0.);
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(390., 175.),
            )),
            modifiers: egui::Modifiers::COMMAND,
            ..Default::default()
        };
        input.events.push(egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        });
        input.events.push(egui::Event::Copy);
        let response = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| page.show(ui, None, &mut |_| None));
            });
        });
        let text = response
            .platform_output
            .commands
            .iter()
            .find_map(|cmd| match cmd {
                egui::OutputCommand::CopyText(text) => Some(text.as_str()),
                _ => None,
            });
        assert_eq!(
            text,
            Some("Manual\nSetup.dmg\nApple\nNext\nMore details\nlet on = true;")
        );
    }

    fn render_frame(
        ctx: &egui::Context,
        article: &mut Article,
        width: f32,
        offset: f32,
    ) -> egui::Vec2 {
        let mut extent = egui::Vec2::ZERO;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 175.),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                extent = ScrollArea::vertical()
                    .vertical_scroll_offset(offset)
                    .show(ui, |ui| article.show(ui, None, &mut |_| None))
                    .content_size;
            });
        });
        extent
    }

    #[test]
    fn cached_rows_preserve_scroll_extent_and_reflow_when_width_changes() {
        let ctx = egui::Context::default();
        let html = format!(
            r#"<article id="kd-content"><h2 id="first">Intro</h2>{0}
            <table>{1}</table><h2 id="last">Last</h2>{0}</article>"#,
            "<p>Rich text with <strong>strong words</strong> and <code>code</code> breaking over lines.</p>".repeat(30),
            "<tr><td>Ada</td><td>Read this text with a number of words.</td></tr>".repeat(50)
        );
        let mut article = Article::parse(&html);
        let wide = render_frame(&ctx, &mut article, 700., 0.);
        for at in [0., wide.y / 2., wide.y - 180.] {
            let measured = render_frame(&ctx, &mut article, 700., at);
            assert!((wide.y - measured.y).abs() < 0.5, "{wide:?} / {measured:?}");
        }
        assert_eq!(article.active_heading(), Some("last"));
        let narrow = render_frame(&ctx, &mut article, 300., 0.);
        assert!(narrow.y > wide.y * 1.3);
        let fresh = render_frame(&ctx, &mut Article::parse(&html), 300., 0.);
        assert_eq!(narrow, fresh);
        ctx.set_pixels_per_point(1.5);
        render_frame(&ctx, &mut article, 300., 0.);
        assert_eq!(article.layout.metrics.unwrap().pixels_per_point, 1.5);
    }

    #[test]
    fn diagrams_defer_offscreen_rasters_and_release_textures_on_cache_entry() {
        let ctx = egui::Context::default();
        let mut article = Article::parse(&format!(
            r#"<article id="kd-content">{0}<figure class="kd-diagram">
            <svg xmlns="http://www.w3.org/2000/svg" class="md-svg" width="100" height="40" viewBox="0 0 100 40">
            <rect class="md-primary" width="100" height="40"/></svg>
            </figure></article>"#,
            "<p>Intro</p>".repeat(30)
        ));
        let full = render_frame(&ctx, &mut article, 580., 0.);
        assert!(article.diagrams.is_empty());
        let bottom = full.y - 160.;
        assert_eq!(full, render_frame(&ctx, &mut article, 580., bottom));
        let pending = article.diagrams.values().next().expect("in view");
        let start = std::time::Instant::now();
        while pending.get().is_none() && start.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(matches!(pending.get(), Some(Some(_))));
        assert_eq!(full, render_frame(&ctx, &mut article, 580., bottom));
        ctx.set_theme(egui::Theme::Light);
        render_frame(&ctx, &mut article, 580., bottom);
        ctx.set_theme(egui::Theme::Dark);
        render_frame(&ctx, &mut article, 580., bottom);
        assert_eq!(article.diagrams.len(), 2);
        article.prepare_for_cache();
        assert!(article.diagrams.is_empty());
        assert!(article.layout.sizes.is_empty());
    }

    #[test]
    fn live_nodes_share_the_parsed_preview_and_preserve_links_and_heading_ids() {
        let doc = Html::parse_document(
            r#"<header class="kd-page-head"><nav class="kd-group"><a href="../">Guide</a></nav><h1>Page</h1></header>
            <article id="kd-content"><h2 id="intro">Section <a href="topic/">link</a></h2></article>"#,
        );
        let from = |selector: &str| {
            Article::from_element(
                &doc,
                doc.select(&select(selector)).next().unwrap(),
                egui::Id::new(selector),
            )
        };
        let header = from("header");
        assert_eq!(header.title(), "Page");
        assert_eq!(header.header.unwrap().group[0].2.as_deref(), Some("../"));
        let section = from("h2");
        let [Block::Anchor(id), Block::Text(2, runs)] = section.blocks.as_slice() else {
            panic!("missing section")
        };
        assert_eq!(id, "intro");
        assert_eq!(runs[1].1.href.as_deref(), Some("topic/"));
    }

    #[test]
    fn native_click_returns_exact_href() {
        let ctx = egui::Context::default();
        let mut page = Article::parse(
            r#"<article id="kd-content"><p><a href="../guide/?os=linux#start">Read this guide</a></p></article>"#,
        );
        let pos = egui::pos2(28., 20.);
        let mut clicked = None;
        for press in [None, Some(true), Some(false)] {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(pos));
            if let Some(pressed) = press {
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if let Some(link) = page.show(ui, None, &mut |_| None) {
                        clicked = Some(link)
                    }
                });
            });
        }
        assert_eq!(clicked.as_deref(), Some("../guide/?os=linux#start"));
    }
}
