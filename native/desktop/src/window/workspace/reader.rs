//! Native shell for the same navigation tree produced by the shared Rust theme.
// Use the compiler's links and order, including custom labels, instead of
// guessing them from file names or flattening projects and languages.
use super::*;
use crate::window::design::*;
use crate::window::edit::widgets::{clipped, search_field};
use crate::window::navigation::{branch, Tree};
use egui::{pos2, vec2, Align2, Rect, Response, Sense, Ui};
use scraper::{ElementRef, Html, Selector};
mod bar;
mod search;

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("static selector")
}
fn text(node: ElementRef<'_>) -> String {
    node.text().collect::<String>().trim().to_owned()
}
#[derive(Default)]
struct Link {
    title: String,
    href: String,
    current: bool,
    icon: String,
    small: String,
    depth: usize,
    page_id: String,
}
impl Link {
    fn parse(node: ElementRef<'_>) -> Self {
        let small = node
            .select(&selector("small"))
            .next()
            .map(text)
            .unwrap_or_default();
        let title = text(node).trim_start_matches(&small).trim().to_owned();
        let icon = node
            .select(&selector("svg.kd-topic"))
            .next()
            .map(|n| {
                n.html()
                    .replace("<svg ", r#"<svg xmlns="http://www.w3.org/2000/svg" "#)
                    .replace("currentColor", "white")
                    .replace("viewbox=", "viewBox=")
            })
            .unwrap_or_default();
        Self {
            title,
            href: node.attr("href").unwrap_or("").into(),
            current: node.attr("aria-current").is_some(),
            icon,
            small,
            depth: node
                .ancestors()
                .filter_map(ElementRef::wrap)
                .filter(|p| p.attr("data-nav-key").is_some())
                .count(),
            page_id: node.attr("data-page-id").unwrap_or_default().to_owned(),
        }
    }
}
#[derive(Default)]
struct Chrome {
    rail_layout: Rows,
    outline_layout: Rows,
    rail: Vec<Link>,
    scope: String,
    areas: Vec<Link>,
    switches: Vec<Link>,
    projects: Vec<Link>,
    lang: String,
    project: String,
    brand: String,
    logo: String,
    home: String,
    docs: String,
    toc: String,
    search: String,
    words: Vec<String>,
    next: Option<Link>,
    prev: Option<Link>,
    label: String,
    link: String,
    custom_color: Option<Color32>,
}
impl Chrome {
    fn parse(doc: &Html) -> Self {
        let name = |sel: &str| {
            doc.select(&selector(sel))
                .next()
                .map(text)
                .unwrap_or_default()
        };
        let attr = |sel: &str, key: &str| {
            doc.select(&selector(sel))
                .next()
                .and_then(|n| n.attr(key))
                .unwrap_or("")
                .to_owned()
        };
        let links = |sel: &str| doc.select(&selector(sel)).map(Link::parse).collect();
        let single = |sel: &str| doc.select(&selector(sel)).next().map(Link::parse);
        let mark = doc
            .select(&selector(".kd-brand .tora-wordmark"))
            .next()
            .is_some();
        let styles = name("style");
        let custom_color = styles
            .split_once("--brand:")
            .and_then(|(_, v)| v.trim().strip_prefix('#'))
            .and_then(|v| v.get(..6))
            .and_then(|v| u32::from_str_radix(v, 16).ok())
            .map(rgb);
        Self {
            rail_layout: Rows::default(),
            outline_layout: Rows::default(),
            rail: links(".kd-layout > .kd-rail a, .kd-layout > .kd-rail > strong, .kd-layout > .kd-rail .kd-branch > summary"),
            scope: attr(".kd-rail","data-nav-scope"),
            areas: links(".kd-areas a"),
            switches: links(".kd-switch .kd-menu a, .kd-switch .kd-menu strong"),
            projects: links(".kd-projects .kd-project-list a"),
            lang: name(".kd-switch summary span"),
            project: name(".kd-projects summary"),
            brand: if mark {
                String::new()
            } else {
                name(".kd-brand span")
            },
            logo: attr(".kd-brand img", "src"),
            home: attr(".kd-brand", "href"),
            docs: name(".kd-label"),
            toc: name("#kd-outline strong"),
            search: name(".kd-search span"),
            words: doc
                .select(&selector(".kd-tools .kd-menu > button span"))
                .map(text)
                .collect(),
            next: single(".kd-adjacent a.kd-right"),
            prev: single(".kd-adjacent a:not(.kd-right)"),
            label: attr("html", "lang"),
            link: attr("link[rel=canonical]", "href"),
            custom_color,
        }
    }
    fn t(&self, ko: &'static str, en: &'static str, ja: &'static str) -> &'static str {
        match self.label.split('-').next().unwrap_or_default() {
            "en" => en,
            "ja" => ja,
            _ => ko,
        }
    }
    fn colors(&self, dark: bool) -> Colors {
        let mut c = palette(dark);
        c.tone = if dark {
            self.custom_color
                .unwrap_or(rgb(0x3979ec))
                .lerp_to_gamma(Color32::WHITE, 0.54)
        } else {
            self.custom_color.unwrap_or(rgb(0x2059ba))
        };
        c.tint = c.paper.lerp_to_gamma(c.tone, 0.08);
        c
    }
}
#[derive(Default, Copy, Clone, PartialEq, Eq)]
enum Dialog {
    #[default]
    None,
    Search,
    Find,
    Library,
    Rail,
}
// Only retain recently visited pages in this immutable build. Never hold
// decoded textures or unusually large pages just to accelerate Back/Forward.
const HISTORY_PAGES: usize = 4;
const MAX_CACHED_HTML: usize = 768 * 1024;
struct RecentPage {
    url: String,
    chrome: Chrome,
    article: Article,
    logo: Option<egui::load::Bytes>,
    cacheable: bool,
}
impl RecentPage {
    fn read(root: &Path, url: &str) -> Result<Self> {
        let path = root.join(url).canonicalize()?;
        if !path.starts_with(root) {
            return fail("문서 경로를 확인하세요.");
        }
        let html = fs::read_to_string(path)?;
        let doc = Html::parse_document(&html);
        let chrome = Chrome::parse(&doc);
        let logo = if chrome.logo.is_empty() {
            None
        } else {
            asset(root, url, &chrome.logo)
        };
        Ok(Self {
            url: url.to_owned(),
            cacheable: html.len() + logo.as_ref().map_or(0, Vec::len) <= MAX_CACHED_HTML,
            chrome,
            logo: logo.map(Into::into),
            article: Article::from_document(&doc, &html),
        })
    }
}
pub(super) enum Visit {
    Link(Option<String>),
    Back,
    Forward,
}
struct Load {
    index: usize,
    visit: Visit,
    since: Instant,
    page: Background<RecentPage>,
}
#[derive(Default)]
pub(super) struct Reader {
    tree: Tree,
    filter: String,
    reveal: bool,
    results: search::Results,
    pending: Option<Load>,
    recent: std::collections::VecDeque<RecentPage>,
    cache_key: Option<String>,
    chrome: Chrome,
    logo_bytes: Option<egui::load::Bytes>,
    progress: f32,
    dialog: Dialog,
    focus: bool,
    active: usize,
    saved: std::collections::BTreeSet<String>,
    storage: Option<PathBuf>,
    file_path: String,
    notice: Option<(String, Instant)>,
}
impl Reader {
    pub(super) fn load(
        &mut self,
        root: &Path,
        base: &str,
        current: &mut Option<Article>,
    ) -> Result<()> {
        let page = match self.cached(base) {
            Some(page) => page,
            None => RecentPage::read(root, base)?,
        };
        self.activate(page, current);
        Ok(())
    }
    fn cached(&mut self, url: &str) -> Option<RecentPage> {
        let index = self.recent.iter().position(|page| page.url == url)?;
        self.recent.remove(index)
    }
    fn activate(&mut self, page: RecentPage, current: &mut Option<Article>) {
        let chrome = std::mem::replace(&mut self.chrome, page.chrome);
        let logo = std::mem::replace(&mut self.logo_bytes, page.logo);
        if let (Some(url), Some(mut article)) =
            (self.cache_key.take(), current.replace(page.article))
        {
            article.prepare_for_cache();
            if self.recent.len() >= HISTORY_PAGES {
                self.recent.pop_front();
            }
            self.recent.push_back(RecentPage {
                url,
                chrome,
                logo,
                article,
                cacheable: true,
            });
        }
        self.cache_key = page.cacheable.then_some(page.url);
        self.sync_navigation();
        self.progress = 0.;
        self.results = Default::default();
    }
    fn sync_navigation(&mut self) {
        self.filter.clear();
        self.reveal = true;
        self.tree
            .bind(("reader", &self.file_path, &self.chrome.scope));
        let mut path = Vec::new();
        let mut entries = Vec::new();
        for (i, link) in self.chrome.rail.iter().enumerate() {
            if link.href.is_empty() {
                path.truncate(link.depth.saturating_sub(1));
                path.push(link.title.as_str());
            } else {
                if !self.chrome.scope.is_empty() {
                    path.truncate(link.depth);
                }
                entries.push((i, path.clone(), format!("{} {}", link.title, link.page_id)));
            }
        }
        self.tree.build(entries);
        self.tree
            .select(self.chrome.rail.iter().position(|link| link.current));
    }
    pub(super) fn init(&mut self, path: &Path) {
        self.file_path = clean_path(path);
        if std::env::var_os("TORA_APP_CHECK").is_some() {
            return;
        }
        if let Some(home) = platform::data_dir() {
            let store = home.join("Reader/saved.json");
            self.saved = fs::read(&store)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            self.storage = Some(store);
        }
    }
    fn set_dialog(&mut self, kind: Dialog) {
        self.results = Default::default();
        self.dialog = kind;
        if kind == Dialog::Rail {
            self.reveal = true;
        }
        self.focus = true;
        self.active = 0;
    }
    fn saved_key(&self, page: &Page) -> String {
        format!("{}\n{}", self.file_path, page.url)
    }
}
struct Grid {
    left: f32,
    right: f32,
    rail: f32,
    rail_start: f32,
    page: f32,
    width: f32,
    toc: f32,
    toc_start: f32,
    compact: bool,
    head: f32,
}
impl Grid {
    fn new(w: f32, rail: bool, toc: bool) -> Self {
        let compact = w <= 780.;
        let medium = w <= 1120.;
        let gutter: f32 = if compact {
            18.
        } else if medium {
            30.
        } else {
            44.
        };
        let left = gutter.max((w - 1376.) * 0.5);
        let available = w - 2. * left;
        let rail = if !rail || compact {
            0.
        } else if medium {
            210.
        } else {
            224.
        };
        let extra = if toc && medium { 44. } else { 0. };
        let toc = if toc && !medium { 180. } else { 0. };
        let gap = if medium {
            38.
        } else {
            (w * 0.05).clamp(34., 88.)
        };
        let before = if rail > 0. { rail + gap } else { 0. };
        let after = if toc > 0. { toc + gap } else { 0. };
        let room = (available - before - after).max(1.);
        let width = if medium { room } else { room.min(740.) };
        // The two outer columns stay flush with the header. If only one
        // survives, center the entire pair instead of stranding the outline.
        let page = left + before + (room - width) * 0.5;
        let both = rail > 0. && toc > 0.;
        Self {
            left,
            right: w - left,
            rail,
            rail_start: if both { left } else { page - before },
            page,
            width,
            toc,
            toc_start: if both {
                w - left - toc
            } else {
                page + width + gap
            },
            compact,
            head: if compact { 60. } else { 71. } + extra,
        }
    }
}
fn hit(ui: &Ui, r: Rect, id: impl std::hash::Hash) -> Response {
    ui.interact(r, ui.id().with(id), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
// Text can wrap, so a fixed row height would jump at different zoom levels.
// Remember heights with the page; no glyph meshes survive a font atlas reset.
#[derive(Default)]
struct Rows {
    metrics: (f32, f32, bool),
    heights: Vec<f32>,
}
impl Rows {
    fn begin(&mut self, ui: &Ui, count: usize, slim: bool) {
        let metrics = (ui.available_width(), ui.ctx().pixels_per_point(), slim);
        if self.metrics != metrics || self.heights.len() != count {
            self.metrics = metrics;
            self.heights = vec![0.; count];
        }
    }
    fn skip(&self, ui: &mut Ui, index: usize) -> bool {
        let h = self.heights[index];
        let top = ui.cursor().top();
        if h > 0. && (top + h < ui.clip_rect().top() || top > ui.clip_rect().bottom()) {
            ui.add_space(h);
            ui.skip_ahead_auto_ids(1);
            return true;
        }
        false
    }
}
fn nav_panel(
    ui: &mut Ui,
    reader: &mut Reader,
    c: Colors,
    slim: bool,
    gap: f32,
    max_height: f32,
    link: &mut Option<String>,
) {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let width = ui.available_width() - gap;
    let hint = reader
        .chrome
        .t("목록 필터", "Filter pages", "ページを絞り込む");
    let (box_rect, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
    let clear = reader
        .chrome
        .t("검색어 지우기", "Clear search", "検索をクリア");
    let field = search_field(ui, box_rect, &mut reader.filter, hint, clear, c);
    ui.add_space(8.);
    reader.tree.filter(&reader.filter);
    if field.lost_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter))
        && !reader.filter.trim().is_empty()
    {
        if let Some(i) = reader
            .tree
            .visible
            .iter()
            .find_map(|&i| reader.tree.nodes[i].page)
        {
            *link = Some(reader.chrome.rail[i].href.clone());
        }
    }
    let mut scroll = egui::ScrollArea::vertical()
        .max_height(max_height)
        .auto_shrink([false, false]);
    if field.changed() {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    scroll.show(ui, |ui| {
        ui.set_width(width);
        nav_items(ui, reader, c, slim, link);
        ui.add_space(24.);
    });
}
fn nav_items(ui: &mut Ui, reader: &mut Reader, c: Colors, slim: bool, link: &mut Option<String>) {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let w = ui.available_width();
    let chrome = &mut reader.chrome;
    let tree = &mut reader.tree;
    if tree.visible.is_empty() {
        let empty = chrome.t(
            "일치하는 문서가 없습니다.",
            "No matching pages.",
            "該当するページがありません。",
        );
        ui.label(RichText::new(empty).font(font(13., false)).color(c.muted));
        return;
    }
    let layout = &mut chrome.rail_layout;
    layout.begin(ui, chrome.rail.len(), slim);
    let mut toggle = None;
    for (position, &node_id) in tree.visible.iter().enumerate() {
        let node = &tree.nodes[node_id];
        let Some(i) = node.page else {
            if position > 0 {
                ui.add_space(if node.level == 0 { 16. } else { 4. });
            }
            let (r, _) = ui.allocate_exact_size(vec2(w, 30.), Sense::hover());
            if ui.is_rect_visible(r) && branch(ui, r, node, tree.expanded(node_id), c) {
                toggle = Some(node_id);
            }
            continue;
        };
        let row = &chrome.rail[i];
        if !(reader.reveal && row.current) && layout.skip(ui, i) {
            continue;
        }
        let offset = node.level.saturating_sub(1).min(6) as f32 * 11.;
        let indent = if slim { 35. } else { 39. };
        let mut job = egui::text::LayoutJob::simple(
            row.title.clone(),
            font(14., row.current),
            egui::Color32::PLACEHOLDER,
            (w - indent - offset - 10.).max(28.),
        );
        let line_height = 14. * 1.55;
        job.sections[0].format.line_height = Some(line_height);
        let galley = ui.fonts(|f| f.layout_job(job));
        let height = (galley.rows.len() as f32 * line_height + 8.).max(36.);
        let (mut r, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
        r.min.x += offset;
        let response = ui.interact(r, ui.id().with(("nav-link", i)), Sense::click());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, &row.title));
        layout.heights[i] = r.height();
        if reader.reveal && row.current {
            if !ui.clip_rect().contains_rect(r) {
                ui.scroll_to_rect(r, None);
            }
            reader.reveal = false;
        }
        if !ui.is_rect_visible(r) {
            continue;
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let (hover, press) = feedback(&response);
        let highlight = motion(ui.ctx(), response.id.with("current"), row.current, 0.15);
        if highlight.max(hover).max(press) > 0. {
            ui.painter().rect_filled(
                r.shrink(press),
                6,
                c.paper
                    .lerp_to_gamma(c.hover, hover)
                    .lerp_to_gamma(c.tint, highlight.max(press)),
            );
        }
        focus_ring(ui, &response, c.tone);
        let center = r.left_center() + vec2(18.5, 0.);
        let color = c
            .muted
            .lerp_to_gamma(c.ink, 0.4 + 0.6 * hover)
            .lerp_to_gamma(c.tone, highlight);
        let ink = c
            .muted
            .lerp_to_gamma(c.paper, 0.14)
            .lerp_to_gamma(color, hover.max(highlight));
        if row.icon.is_empty() {
            icon(ui, "file", center, 17., ink)
        } else {
            paint_svg(
                ui,
                &row.icon,
                Rect::from_center_size(center, Vec2::splat(17.)),
                ink,
            );
        }
        ui.painter().galley(
            r.left_center() + vec2(indent, -galley.size().y * 0.5),
            galley,
            color,
        );
        if response.clicked() {
            *link = Some(row.href.clone())
        }
    }
    if let Some(id) = toggle {
        tree.toggle(id);
        ui.ctx().request_repaint();
    }
}
fn outline_items(
    ui: &mut Ui,
    article: &Article,
    c: Colors,
    anchor: &mut Option<String>,
    layout: &mut Rows,
) -> bool {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    layout.begin(ui, article.headings().len(), false);
    let mut pressed = false;
    for (index, (id, title, level)) in article.headings().iter().enumerate() {
        if layout.skip(ui, index) {
            continue;
        }
        let active = article.active_heading().map_or(index == 0, |a| a == id);
        let indent = if *level == 3 { 24. } else { 8. };
        // Keep line breaks stable as the active heading follows the scroll.
        let mut job = egui::text::LayoutJob::simple(
            title.clone(),
            font(13., false),
            egui::Color32::PLACEHOLDER,
            ui.available_width() - indent - 8.,
        );
        job.sections[0].format.line_height = Some(20.);
        let galley = ui.fonts(|f| f.layout_job(job));
        let (r, resp) = ui.allocate_exact_size(
            vec2(ui.available_width(), 12. + galley.rows.len() as f32 * 20.),
            Sense::click(),
        );
        layout.heights[index] = r.height();
        if !ui.is_rect_visible(r) {
            continue;
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let (hover, press) = feedback(&resp);
        let current = motion(ui.ctx(), ui.id().with(("heading", id)), active, 0.16);
        let color = c
            .muted
            .lerp_to_gamma(c.ink, hover)
            .lerp_to_gamma(c.tone, current.max(press));
        if current.max(hover).max(press) > 0. {
            ui.painter().rect_filled(
                r.shrink(press),
                6,
                c.paper
                    .lerp_to_gamma(c.hover, hover)
                    .lerp_to_gamma(c.tint, current.max(press)),
            );
        }
        focus_ring(ui, &resp, c.tone);
        ui.painter().galley(
            r.left_center() + vec2(indent, -galley.size().y * 0.5),
            galley,
            color,
        );
        if resp.clicked() {
            *anchor = Some(id.clone());
            pressed = true;
        }
    }
    pressed
}
fn adjacent(ui: &mut Ui, chrome: &Chrome, c: Colors, link: &mut Option<String>) {
    if chrome.prev.is_none() && chrome.next.is_none() {
        return;
    }
    ui.add_space(32.);
    ui.painter()
        .hline(ui.max_rect().x_range(), ui.cursor().top(), (1_f32, c.line));
    ui.add_space(16.);
    let width = (ui.available_width() - 24.) * 0.5;
    let mut height = 0_f32;
    let links = [(&chrome.prev, false), (&chrome.next, true)].map(|(item, right)| {
        let row = item.as_ref()?;
        let mut job = egui::text::LayoutJob::simple(
            row.title.clone(),
            font(14., true),
            egui::Color32::PLACEHOLDER,
            (width - 30.).max(1.),
        );
        job.sections[0].format.line_height = Some(22.);
        if right {
            job.halign = Align::RIGHT;
        }
        let galley = ui.fonts(|f| f.layout_job(job));
        height = height.max(25. + galley.size().y);
        Some((row, right, galley))
    });
    let (pair, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    for (row, right, galley) in links.into_iter().flatten() {
        let side = if right { -1. } else { 1. };
        let center = if right {
            pair.right_center()
        } else {
            pair.left_center()
        };
        let r = Rect::from_center_size(center + vec2(side * width * 0.5, 0.), vec2(width, height));
        let response = hit(ui, r, ("adjacent", right));
        focus_ring(ui, &response, c.tone);
        let (hover, press) = feedback(&response);
        let t = hover.max(press);
        let top = center.y - (25. + galley.size().y) * 0.5;
        let x = center.x + side * 30.;
        let align = if right {
            Align2::RIGHT_CENTER
        } else {
            Align2::LEFT_CENTER
        };
        icon(
            ui,
            if right { "kd-right" } else { "kd-left" },
            center + vec2(side * (12. - 3. * t), 0.),
            18.,
            c.muted.lerp_to_gamma(c.tone, t),
        );
        label(
            ui,
            pos2(x, top + 10.5),
            align,
            &row.small,
            12.,
            false,
            c.muted,
        );
        ui.painter()
            .galley(pos2(x, top + 25.), galley, c.ink.lerp_to_gamma(c.tone, t));
        if response.clicked() {
            *link = Some(row.href.clone())
        }
    }
}
fn asset(root: &Path, base: &str, src: &str) -> Option<Vec<u8>> {
    let (name, _) = local_url(base, src)?;
    let file = root.join(name).canonicalize().ok()?;
    if !file.starts_with(root) || !file.is_file() || file.metadata().ok()?.len() > 20 * 1024 * 1024
    {
        return None;
    }
    fs::read(file).ok()
}
impl Workspace {
    // A cache miss can involve a cold disk read or a large HTML tree. Only
    // commit navigation and history after the new page is ready. Replacing
    // the receiver prevents stale replies from changing the page.
    pub(super) fn navigate(&mut self, ctx: &egui::Context, index: usize, visit: Visit) {
        self.reader.pending = None;
        if index == self.selected {
            if let Visit::Link(section) = visit {
                self.anchor = section;
            }
            return;
        }
        let url = &self.pages[index].url;
        if let Some(page) = self.reader.cached(url) {
            self.commit_visit(index, visit, page);
        } else {
            let root = self.output.clone();
            let url = url.clone();
            self.reader.pending = Some(Load {
                index,
                visit,
                since: Instant::now(),
                page: background(ctx, move || RecentPage::read(&root, &url)),
            });
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
    fn commit_visit(&mut self, index: usize, visit: Visit, page: RecentPage) {
        self.anchor = match visit {
            Visit::Back => {
                self.back.pop();
                self.forward.push(self.selected);
                None
            }
            Visit::Forward => {
                self.forward.pop();
                self.back.push(self.selected);
                None
            }
            Visit::Link(section) => {
                self.back.push(self.selected);
                self.forward.clear();
                section
            }
        };
        self.selected = index;
        self.reader.activate(page, &mut self.article);
    }
    pub(super) fn reader_ui(&mut self, ctx: &egui::Context, action: &mut Action) -> Result<()> {
        if let Some(load) = self.reader.pending.take() {
            match load.page.try_recv() {
                Ok(result) => self.commit_visit(load.index, load.visit, result?),
                Err(mpsc::TryRecvError::Empty) => {
                    if load.since.elapsed() >= Duration::from_millis(100) {
                        ctx.set_cursor_icon(egui::CursorIcon::Progress);
                    }
                    self.reader.pending = Some(load);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    return fail("문서 열기가 중단되었습니다.")
                }
            }
        }
        let article = self.article.as_mut().unwrap();
        let page = &self.pages[self.selected];
        let root = &self.output;
        let r = &mut self.reader;
        let c = r.chrome.colors(ctx.style().visuals.dark_mode);
        let grid = Grid::new(
            ctx.screen_rect().width(),
            !r.chrome.rail.is_empty(),
            !r.chrome.toc.is_empty() && !article.headings().is_empty(),
        );
        let previous_page = self.selected;
        let mut link = None;
        let history = ctx.input(|i| {
            if i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft)
                || i.pointer.button_clicked(egui::PointerButton::Extra1)
            {
                -1
            } else if i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight)
                || i.pointer.button_clicked(egui::PointerButton::Extra2)
            {
                1
            } else {
                0
            }
        });
        if r.dialog == Dialog::None {
            let input_free = !ctx.wants_keyboard_input();
            if ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)
                    || (input_free && i.consume_key(egui::Modifiers::NONE, egui::Key::Slash))
            }) {
                r.set_dialog(Dialog::Search)
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                r.set_dialog(Dialog::Find)
            }
            if platform::refresh_pressed(ctx) {
                *action = Action::Reload;
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(c.paper))
            .show(ctx, |ui| {
                let bottom = ui.max_rect().bottom();
                let rect =
                    |x: f32, w: f32| Rect::from_min_max(pos2(x, grid.head), pos2(x + w, bottom));
                let mut child = |bounds: Rect, id: &str| {
                    let mut part = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(id)
                            .max_rect(bounds)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    part.set_clip_rect(bounds);
                    part.spacing_mut().item_spacing = Vec2::ZERO;
                    part
                };
                if grid.rail > 0. {
                    let mut rail = child(rect(grid.rail_start, grid.rail), "reader-rail");
                    let line = rail.max_rect().right() - 1.;
                    rail.painter().rect_filled(rect(line, 1.), 0, c.line);
                    rail.add_space(24.);
                    nav_panel(
                        &mut rail,
                        r,
                        c,
                        grid.rail == 210.,
                        22.,
                        f32::INFINITY,
                        &mut link,
                    );
                }
                let mut body = child(rect(grid.page, grid.width), "reader-centre");
                // Wrapped inline code can start at the edge of the text
                // column. Leave room for its padding without changing wraps.
                body.set_clip_rect(body.clip_rect().expand2(vec2(8., 0.)));
                enter(&mut body, "reader-turn", (&self.path, &page.url));
                let keys = r.dialog == Dialog::None
                    && !ctx.wants_keyboard_input()
                    && !egui::Popup::is_any_open(ctx);
                body.style_mut().visuals.hyperlink_color = c.tone;
                body.style_mut()
                    .visuals
                    .widgets
                    .noninteractive
                    .fg_stroke
                    .color = c.ink;
                let out = egui::ScrollArea::vertical()
                    .id_salt((&self.path, &page.url))
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(&mut body, |ui| {
                        ui.set_width(grid.width);
                        if keys {
                            use egui::Key;
                            let page_step = (bottom - grid.head - 48.).max(48.);
                            if ui.input(|i| i.key_pressed(Key::Home)) {
                                ui.scroll_to_cursor(Some(Align::TOP));
                            }
                            let delta = ui.input(|i| {
                                if i.key_pressed(Key::PageDown)
                                    || i.key_pressed(Key::Space) && !i.modifiers.shift
                                {
                                    -page_step
                                } else if i.key_pressed(Key::PageUp) || i.key_pressed(Key::Space) {
                                    page_step
                                } else if i.key_pressed(Key::ArrowDown) {
                                    -40.
                                } else if i.key_pressed(Key::ArrowUp) {
                                    40.
                                } else {
                                    0.
                                }
                            });
                            if delta != 0. {
                                ui.scroll_with_delta(vec2(0., delta));
                            }
                        }
                        ui.add_space(if grid.compact { 20. } else { 32. });
                        if let Some(to) =
                            article.show(ui, self.anchor.take().as_deref(), &mut |src| {
                                asset(root, &page.url, src)
                            })
                        {
                            link = Some(to);
                        }
                        adjacent(ui, &r.chrome, c, &mut link);
                        ui.add_space(48.);
                        if keys && ui.input(|i| i.key_pressed(egui::Key::End)) {
                            ui.scroll_to_cursor(Some(Align::BOTTOM));
                        }
                    });
                let max = (out.content_size.y - out.inner_rect.height()).max(1.);
                let target = (out.state.offset.y / max).clamp(0., 1.);
                r.progress = ctx.animate_value_with_time(
                    egui::Id::new(("progress", &self.path, &page.url)),
                    target,
                    if ctx.style().animation_time > 0. {
                        0.125
                    } else {
                        0.
                    },
                );
                if grid.toc > 0. {
                    let mut outline = child(rect(grid.toc_start, grid.toc), "reader-outline");
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(&mut outline, |ui| {
                            ui.add_space(32.);
                            let (title, _) =
                                ui.allocate_exact_size(vec2(grid.toc, 23.), Sense::hover());
                            label(
                                ui,
                                title.left_center(),
                                Align2::LEFT_CENTER,
                                &r.chrome.toc,
                                13.,
                                true,
                                c.ink,
                            );
                            ui.add_space(8.);
                            outline_items(
                                ui,
                                article,
                                c,
                                &mut self.anchor,
                                &mut r.chrome.outline_layout,
                            );
                        });
                }
            });
        // Keep the header and its menus on top of the article, including on narrow windows.
        egui::Area::new("reader-bar".into())
            .fade_in(false)
            .order(egui::Order::Middle)
            .fixed_pos(pos2(0., 0.))
            .movable(false)
            .default_size(vec2(ctx.screen_rect().width(), grid.head))
            .show(ctx, |ui| {
                ui.set_width(ctx.screen_rect().width());
                ui.set_height(grid.head);
                r.bar(
                    ui,
                    &grid,
                    c,
                    page,
                    article,
                    &mut self.anchor,
                    &mut link,
                    action,
                );
            });
        if let Some(target) = r.dialog(
            ctx,
            &mut self.query,
            &self.pages,
            self.selected,
            c,
            &mut link,
            &mut self.anchor,
            article,
        ) {
            self.navigate(ctx, target, Visit::Link(None));
        }
        if let Some(link) = link {
            if let Some((target, section)) = local_url(&self.pages[self.selected].url, &link) {
                if let Some(i) = self.pages.iter().position(|p| p.url == target) {
                    self.navigate(ctx, i, Visit::Link(section))
                } else {
                    return fail("보관함에서 연결된 문서를 찾지 못했습니다.");
                }
            } else {
                open_web(&link)
            }
        } else if history < 0 {
            if self.reader.pending.take().is_none() {
                if let Some(&i) = self.back.last() {
                    self.navigate(ctx, i, Visit::Back);
                }
            }
        } else if history > 0 {
            if let Some(&i) = self.forward.last() {
                self.navigate(ctx, i, Visit::Forward);
            }
        }
        if self.anchor.is_some() || previous_page != self.selected {
            ctx.request_repaint()
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_pages_are_bounded_and_belong_to_one_compiled_guide() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path().canonicalize()?;
        let mut reader = Reader::default();
        let mut article = None;
        for i in 0..HISTORY_PAGES + 2 {
            let page = format!("{i}.html");
            fs::write(
                root.join(&page),
                format!(r#"<main id="kd-content"><h1>Page {i}</h1></main>"#),
            )?;
            reader.load(&root, &page, &mut article)?;
        }
        assert_eq!(reader.recent.len(), HISTORY_PAGES);
        assert_eq!(reader.recent.front().unwrap().url, "1.html");
        fs::write(
            root.join("1.html"),
            r#"<main id="kd-content"><h1>Changed</h1></main>"#,
        )?;
        reader.load(&root, "1.html", &mut article)?;
        assert_eq!(article.as_ref().unwrap().title(), "Page 1");
        assert!(reader.load(&root, "missing.html", &mut article).is_err());
        assert_eq!(article.as_ref().unwrap().title(), "Page 1");
        let mut refreshed = Reader::default();
        let mut changed = None;
        refreshed.load(&root, "1.html", &mut changed)?;
        assert_eq!(refreshed.cache_key.as_deref(), Some("1.html"));
        assert_eq!(changed.unwrap().title(), "Changed");
        Ok(())
    }
    #[test]
    fn header_search_opens_page_and_history_returns() -> Result<()> {
        use egui::{Event, Key, Modifiers, PointerButton, RawInput};
        let scratch = tempfile::tempdir()?;
        let root = scratch.path();
        fs::write(root.join("index.md"), "# Start\n\n## Intro\n\nWelcome")?;
        fs::write(root.join("more.md"), "# More\n\n## Help\n\nDetails")?;
        let ctx = egui::Context::default();
        setup(&ctx);
        let mut ws = Workspace::new(
            Mode::Reader,
            root.to_owned(),
            Session::open(Mode::Reader, root)?,
            &ctx,
        )?;
        let frame = |ws: &mut Workspace, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1290., 838.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| ws.reader_ui(ctx, &mut Action::Stay).unwrap());
        };
        for _ in 0..3 {
            frame(&mut ws, vec![]);
        }
        let pos = pos2(1020., 35.);
        for pressed in [true, false] {
            frame(
                &mut ws,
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
        }
        assert!(ws.reader.dialog == Dialog::Search);
        frame(&mut ws, vec![]);
        frame(&mut ws, vec![Event::Text("More".into())]);
        assert_eq!(ws.query, "More");
        frame(
            &mut ws,
            vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        for _ in 0..500 {
            if ws.reader.pending.is_none() {
                break;
            }
            thread::sleep(Duration::from_millis(2));
            frame(&mut ws, vec![]);
        }
        assert_eq!(ws.pages[ws.selected].title, "More");
        assert!(ws.reader.dialog == Dialog::None);
        for pressed in [true, false] {
            frame(
                &mut ws,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Extra1,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert_eq!(ws.pages[ws.selected].title, "Start");
        assert!(ws.reader.pending.is_none());
        ws.reader.recent.clear();
        let next = *ws.forward.last().unwrap();
        ws.navigate(&ctx, next, Visit::Forward);
        assert!(ws.reader.pending.is_some());
        ws.navigate(&ctx, ws.selected, Visit::Link(None));
        assert!(ws.reader.pending.is_none());
        assert_eq!(ws.forward.last(), Some(&next));
        assert!(ws.back.is_empty());
        Ok(())
    }

    #[test]
    fn reader_columns_follow_theme_css() {
        let wide = Grid::new(1290., true, true);
        assert_eq!(
            (
                wide.left,
                wide.rail,
                wide.page,
                wide.width,
                wide.toc_start,
                wide.head
            ),
            (44., 224., 332.5, 669., 1066., 71.)
        );
        for w in [781., 790., 941., 1120.] {
            let slim = Grid::new(w, true, true);
            assert_eq!(
                (slim.left, slim.rail_start, slim.page, slim.width),
                (30., 30., 278., w - 308.)
            );
            assert_eq!((slim.rail, slim.toc, slim.head), (210., 0., 115.));
        }
        let compact = Grid::new(780., true, true);
        assert_eq!(
            (
                compact.rail,
                compact.page,
                compact.width,
                compact.toc,
                compact.head
            ),
            (0., 18., 744., 0., 104.)
        );
        let single = Grid::new(1600., false, false);
        assert_eq!((single.page, single.width, single.head), (430., 740., 71.));
        for w in [1121., 1400., 2200.] {
            let outline = Grid::new(w, false, true);
            assert!((outline.page - (w - outline.toc_start - outline.toc)).abs() < 0.01);
            let rail = Grid::new(w, true, false);
            assert!((rail.rail_start - (w - rail.page - rail.width)).abs() < 0.01);
        }
    }
    #[test]
    fn reader_keeps_sibling_groups_separate_and_reveals_current_ancestors() {
        let chrome = Chrome::parse(&Html::parse_document(
            r#"<div class="kd-layout"><nav class="kd-rail" data-nav-scope="guide">
             <details class="kd-branch" data-nav-key="a"><summary>Dev</summary>
               <details class="kd-branch" data-nav-key="b"><summary>Network</summary>
                 <a data-page-id="rpc" href="a.html" aria-current="page">Calls</a>
               </details>
               <details class="kd-branch" data-nav-key="c"><summary>Codec</summary>
                 <a data-page-id="shader" href="b.html">Shaders</a>
               </details>
             </details>
             <a data-page-id="root" href="index.html">Intro</a></nav></div>"#,
        ));
        let mut reader = Reader {
            chrome,
            ..Default::default()
        };
        reader.sync_navigation();
        let levels = reader
            .tree
            .nodes
            .iter()
            .map(|n| n.level)
            .collect::<Vec<_>>();
        assert_eq!(levels, [0, 1, 2, 1, 2, 0]);
        reader.tree.filter("dev network rpc");
        assert_eq!(reader.tree.visible, [0, 1, 2]);
        reader.tree.filter("codec rpc");
        assert!(reader.tree.visible.is_empty());
        reader.tree.filter("");
        reader.tree.toggle(0);
        reader.tree.toggle(3);
        reader.tree.filter("");
        assert_eq!(reader.tree.visible, [0, 5]);
        reader.sync_navigation();
        reader.tree.filter("");
        assert_eq!(reader.tree.visible, [0, 1, 2, 3, 5]);
    }

    #[test]
    fn reader_uses_compiled_group_order_labels_and_links() {
        let chrome = Chrome::parse(&Html::parse_document(
            r##"<html lang="ja"><head><style>:root{--brand:#abcdef}</style></head>
        <body><a class="kd-brand" href="../"><span>Project</span></a>
        <div class="kd-switch"><summary><span>日本語</span></summary><div class="kd-menu"><a href="../en/">English</a></div></div>
        <div class="kd-layout"><nav class="kd-rail"><strong>ガイド</strong>
        <a href="z.html" aria-current="page"><svg class="kd-topic" viewBox="0 0 24 24"><path stroke="currentColor"/></svg>紹介</a>
        <a href="a.html">設定</a></nav></div>
        <nav class="kd-adjacent"><a class="kd-right" href="a.html"><small>次へ</small>設定</a></nav></body></html>"##,
        ));
        assert_eq!(chrome.brand, "Project");
        assert_eq!(chrome.custom_color, Some(rgb(0xabcdef)));
        assert_eq!(chrome.lang, "日本語");
        assert_eq!(chrome.switches[0].href, "../en/");
        assert_eq!(
            chrome
                .rail
                .iter()
                .map(|a| a.title.as_str())
                .collect::<Vec<_>>(),
            ["ガイド", "紹介", "設定"]
        );
        assert!(chrome.rail[1].current && chrome.rail[1].icon.contains("viewBox"));
        assert_eq!(chrome.rail[1].href, "z.html");
        let next = chrome.next.unwrap();
        assert_eq!((next.small.as_str(), next.title.as_str()), ("次へ", "設定"));
    }
}
