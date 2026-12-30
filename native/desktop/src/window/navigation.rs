//! Shared disclosure state for the compiled Reader rail and the Editor file
//! tree. Recompute visible rows on source, selection or filter changes only.
use super::{design::*, *};
use egui::{vec2, Rect, Sense, Ui};
use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Default)]
pub(super) struct Tree {
    pub nodes: Vec<Node>,
    pub visible: Vec<usize>,
    folded: BTreeSet<String>,
    revealed: BTreeSet<usize>,
    filter_folded: BTreeSet<usize>,
    order: Vec<usize>,
    selected: Option<usize>,
    filter: Option<String>,
    storage: Option<PathBuf>,
    scope: Option<u64>,
    dirty: bool,
}

pub(super) struct Node {
    pub page: Option<usize>,
    pub level: usize,
    pub title: String,
    key: String,
    search: String,
    parent: Option<usize>,
    children: Vec<usize>,
}

impl Tree {
    pub fn bind(&mut self, scope: impl Hash) {
        let mut hasher = DefaultHasher::new();
        scope.hash(&mut hasher);
        let scope = hasher.finish();
        if self.scope == Some(scope) {
            return;
        }
        self.scope = Some(scope);
        self.storage = if cfg!(test) || std::env::var_os("TORA_APP_CHECK").is_some() {
            None
        } else {
            platform::data_dir().map(|p| p.join(format!("Navigation/{scope:016x}.json")))
        };
        self.folded = self
            .storage
            .as_ref()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        self.selected = None;
        self.dirty = true;
    }

    pub fn build<'a>(&mut self, entries: impl IntoIterator<Item = (usize, Vec<&'a str>, String)>) {
        self.nodes.clear();
        self.order.clear();
        self.revealed.clear();
        self.filter_folded.clear();
        self.selected = None;
        self.dirty = true;
        let mut directories = HashMap::new();
        let mut roots = Vec::new();
        for (index, path, text) in entries {
            let mut parent: Option<usize> = None;
            for (level, label) in path.iter().enumerate() {
                let id = *directories.entry((parent, *label)).or_insert_with(|| {
                    let i = self.nodes.len();
                    self.nodes.push(Node {
                        page: None,
                        level,
                        title: (*label).to_owned(),
                        key: json!(&path[..=level]).to_string(),
                        search: String::new(),
                        parent,
                        children: vec![],
                    });
                    if let Some(id) = parent {
                        self.nodes[id].children.push(i)
                    } else {
                        roots.push(i)
                    }
                    i
                });
                parent = Some(id);
            }
            let i = self.nodes.len();
            self.nodes.push(Node {
                page: Some(index),
                level: path.len(),
                title: String::new(),
                key: String::new(),
                search: format!("{} {text}", path.join(" ")).to_lowercase(),
                parent,
                children: vec![],
            });
            if let Some(id) = parent {
                self.nodes[id].children.push(i)
            } else {
                roots.push(i)
            }
        }
        roots.reverse();
        while let Some(i) = roots.pop() {
            self.order.push(i);
            roots.extend(self.nodes[i].children.iter().rev());
        }
    }

    pub fn select(&mut self, page: Option<usize>) {
        if self.selected == page {
            return;
        }
        self.selected = page;
        self.revealed.clear();
        if let Some(page) = page {
            let mut parent = self
                .nodes
                .iter()
                .find(|n| n.page == Some(page))
                .and_then(|n| n.parent);
            while let Some(i) = parent {
                self.revealed.insert(i);
                parent = self.nodes[i].parent;
            }
        }
        self.dirty = true;
    }

    fn filtering(&self) -> bool {
        self.filter.as_ref().is_some_and(|q| !q.trim().is_empty())
    }
    pub fn expanded(&self, i: usize) -> bool {
        if self.filtering() {
            !self.filter_folded.contains(&i)
        } else {
            self.revealed.contains(&i) || !self.folded.contains(&self.nodes[i].key)
        }
    }
    pub fn toggle(&mut self, i: usize) {
        self.dirty = true;
        if self.filtering() {
            if !self.filter_folded.remove(&i) {
                self.filter_folded.insert(i);
            }
            return;
        }
        let key = &self.nodes[i].key;
        if self.expanded(i) {
            self.folded.insert(key.clone());
        } else {
            self.folded.remove(key);
        }
        self.revealed.remove(&i);
        if let Some(path) = &self.storage {
            let _ = self.save(path);
        }
    }
    fn save(&self, path: &Path) -> std::io::Result<()> {
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut next = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(next.as_file_mut(), &self.folded)?;
        next.persist(path)?;
        Ok(())
    }

    pub fn filter(&mut self, query: &str) -> bool {
        if self.filter.as_deref() != Some(query) {
            self.filter = Some(query.to_owned());
            self.filter_folded.clear();
            self.dirty = true;
        }
        if !std::mem::take(&mut self.dirty) {
            return false;
        }
        let lower = query.to_lowercase();
        let terms: Vec<_> = lower.split_whitespace().collect();
        let mut visible = vec![false; self.nodes.len()];
        for (i, node) in self.nodes.iter().enumerate().rev() {
            if node.page.is_some() {
                visible[i] = terms.iter().all(|term| node.search.contains(term));
            }
            if visible[i] {
                if let Some(parent) = node.parent {
                    visible[parent] = true;
                }
            }
        }
        self.visible.clear();
        for &i in &self.order {
            if let Some(parent) = self.nodes[i].parent {
                visible[i] &= visible[parent] && self.expanded(parent);
            }
            if visible[i] {
                self.visible.push(i);
            }
        }
        true
    }
}

/// The same disclosure affordance is used with Windows motion enabled or disabled.
pub(super) fn branch(ui: &mut Ui, bounds: Rect, node: &Node, expanded: bool, c: Colors) -> bool {
    let response = ui
        .interact(bounds, ui.id().with(("branch", &node.key)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&node.title);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, &node.title)
    });
    let (hover, press) = feedback(&response);
    if hover > 0. || press > 0. {
        ui.painter().rect_filled(
            bounds,
            6,
            c.paper
                .lerp_to_gamma(c.hover, hover)
                .lerp_to_gamma(c.tint, press),
        );
    }
    focus_ring(ui, &response, c.tone);
    let ink = c.muted.lerp_to_gamma(c.ink, hover);
    let indent = node.level.min(6) as f32 * 11.;
    let text = Rect::from_min_max(
        bounds.min + vec2(10. + indent, 0.),
        bounds.max - vec2(24., 0.),
    );
    super::edit::widgets::clipped(ui, text, &node.title, 12., true, ink);
    let t = motion(ui.ctx(), response.id.with("open"), expanded, 0.14);
    let center = bounds.right_center() - vec2(14., 0.);
    let dir = egui::Vec2::angled(t * std::f32::consts::FRAC_PI_2);
    for side in [-1., 1.] {
        ui.painter().line_segment(
            [
                center + dir * 2.,
                center - dir * 2. + dir.rot90() * 4. * side,
            ],
            (1.2_f32, ink),
        );
    }
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_is_temporary_and_selection_reopens_only_its_ancestors() {
        let mut tree = Tree::default();
        tree.build([
            (0, vec!["Dev", "Network"], "RPC".into()),
            (1, vec!["Dev", "Codec"], "Shaders".into()),
            (2, vec!["Dev", "Network"], "Variables".into()),
        ]);
        tree.select(Some(0));
        tree.filter("");
        assert_eq!(tree.visible, [0, 1, 2, 5, 3, 4]);
        tree.toggle(1);
        tree.filter("");
        assert_eq!(tree.visible, [0, 1, 3, 4]);
        tree.filter("network rp");
        assert_eq!(tree.visible, [0, 1, 2]);
        tree.filter("missing");
        assert!(tree.visible.is_empty());
        tree.filter("");
        assert_eq!(tree.visible, [0, 1, 3, 4]);
        tree.select(Some(2));
        tree.filter("");
        assert_eq!(tree.visible.len(), 6);
        tree.select(Some(1));
        tree.filter("");
        assert_eq!(tree.visible, [0, 1, 3, 4]);
        let temp = tempfile::tempdir().unwrap();
        let store = temp.path().join("folds.json");
        tree.save(&store).unwrap();
        let saved: BTreeSet<String> = serde_json::from_slice(&fs::read(store).unwrap()).unwrap();
        assert_eq!(saved, tree.folded);
    }
}
