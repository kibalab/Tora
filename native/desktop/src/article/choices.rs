//! Resolve compiled Tora axis metadata without executing page scripts.
use super::*;
use serde_json::Value;

#[derive(Default)]
pub(super) struct Choices {
    axes: Value,
    page: Vec<String>,
    order: HashMap<String, Vec<String>>,
    values: HashMap<String, String>,
    pub lang: String,
}
impl Choices {
    pub fn clear_page_controls(&mut self) {
        self.page.clear()
    }
    pub fn parse(doc: &Html) -> Self {
        let data: Value = doc
            .select(&select("script#kd-data"))
            .next()
            .and_then(|el| serde_json::from_str(&plain(el)).ok())
            .unwrap_or_default();
        let mut order = HashMap::<String, Vec<String>>::new();
        for group in doc.select(&select(".kd-variants[data-group]")) {
            let keys = order.entry(attr(group, "data-group")).or_default();
            for branch in group.child_elements().filter_map(|el| el.attr("data-case")) {
                if !keys.iter().any(|k| k == branch) {
                    keys.push(branch.to_owned())
                }
            }
        }
        let page = doc
            .select(&select("#kd-main > [data-control]"))
            .map(|el| attr(el, "data-control"))
            .collect();
        let lang = doc
            .select(&select("html"))
            .next()
            .map(|el| attr(el, "lang"))
            .unwrap_or_default();
        let axes = data["axes"].clone();
        let mut values = HashMap::new();
        for (key, variants) in &order {
            if let Some(value) = axes[key]["default"]
                .as_str()
                .or_else(|| variants.first().map(String::as_str))
            {
                values.insert(key.clone(), value.to_owned());
            }
        }
        Self {
            axes,
            page,
            order,
            values,
            lang,
        }
    }
    pub fn header(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let mut has = false;
        for key in self.page.clone() {
            let before = ui.next_widget_position().y;
            self.picker(ui, &key, None, theme);
            has |= ui.next_widget_position().y > before;
        }
        has
    }
    fn compatible(&self, key: &str, option: &str) -> bool {
        self.axes[key]["options"][option]["when"]
            .as_object()
            .is_none_or(|when| {
                when.iter().all(|(axis, value)| {
                    self.values.get(axis).is_some_and(|current| {
                        value == current
                            || value
                                .as_array()
                                .is_some_and(|list| list.iter().any(|v| v == current))
                    })
                })
            })
    }
    pub fn picker(
        &mut self,
        ui: &mut Ui,
        key: &str,
        variants: Option<&[(String, Vec<Block>)]>,
        theme: &Theme,
    ) -> Option<String> {
        let top = variants.is_none();
        let mut options = self
            .order
            .get(key)?
            .iter()
            .filter(|v| self.compatible(key, v))
            .filter(|v| variants.is_none_or(|cases| cases.iter().any(|(id, _)| id == *v)))
            .collect::<Vec<_>>();
        let axis = &self.axes[key];
        if top {
            if let Some(map) = axis["options"].as_object() {
                for k in map.keys() {
                    if !options.contains(&k) && self.compatible(key, k) {
                        options.push(k)
                    }
                }
            }
        }
        if options.is_empty() {
            return None;
        }
        let mut active = self
            .values
            .get(key)
            .filter(|v| options.contains(v))
            .cloned()
            .unwrap_or_else(|| options[0].clone());
        let label = |meta: &Value, fallback: &str| {
            meta["labels"][&self.lang]
                .as_str()
                .or(meta["label"].as_str())
                .unwrap_or(fallback)
                .to_owned()
        };
        if options.len() > 1 && (top || !self.page.iter().any(|k| k == key)) {
            if top {
                ui.add_space(12.)
            }
            let frame = if top {
                Frame::new()
                    .fill(theme.soft)
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(12, 4))
            } else {
                Frame::new()
            };
            frame.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().interact_size.y = if top { 32. } else { 34. };
                ui.spacing_mut().button_padding.x = if top { 8. } else { 12. };
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.label(
                        egui::RichText::new(label(axis, key))
                            .font(theme.font(13., true))
                            .color(theme.sub),
                    );
                    ui.add_space(8.);
                    for id in options {
                        let checked = *id == active;
                        let text = egui::RichText::new(label(&axis["options"][id], id))
                            .font(theme.font(if top { 13. } else { 14. }, checked))
                            .color(if checked { theme.tone } else { theme.sub });
                        let mut button = egui::Button::new(text)
                            .frame_when_inactive(false)
                            .corner_radius(7);
                        if checked {
                            let fill = if top { theme.bg } else { theme.tint() };
                            button = button
                                .frame_when_inactive(true)
                                .fill(fill)
                                .stroke(Stroke::NONE);
                        }
                        let response = ui.add(button);
                        crate::window::focus_ring(ui, &response, theme.tone);
                        if response.clicked() {
                            active = id.clone();
                        }
                    }
                });
            });
            if !top {
                ui.add_space(12.)
            }
        }
        self.values.insert(key.into(), active.clone());
        Some(active)
    }
}
