//! Offline host for the same panel model embedded in web and live previews.
use super::*;
use egui::{pos2, vec2, Align, Layout, RichText};
use serde_json::{json, Value as V};
use tora_core::components::{evaluate, normalize, passed, recompute};

fn text(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn items(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn number(n: f64) -> String {
    let v = format!("{n:.5}");
    v.trim_end_matches('0').trim_end_matches('.').to_owned()
}
pub(super) struct Panel {
    model: V,
    state: V,
    tab: String,
    initialized: std::collections::HashSet<String>,
    active: Option<usize>,
    results: HashMap<String, String>,
    feedback: String,
    touched: bool,
    summary: HashMap<String, Arc<std::sync::atomic::AtomicBool>>,
}
impl Panel {
    pub(super) fn parse(json: &str) -> Option<Self> {
        let model: V = serde_json::from_str(json).ok()?;
        if model["version"] != 1 || !model["fields"].is_object() {
            return None;
        }
        let mut state = json!({});
        for (k, f) in model["fields"].as_object()? {
            state[k] = f["value"].clone();
        }
        let mut panel = Self {
            tab: text(&model["tab"]).into(),
            model,
            state,
            initialized: Default::default(),
            active: None,
            results: Default::default(),
            feedback: String::new(),
            touched: false,
            summary: HashMap::new(),
        };
        panel.update();
        Some(panel)
    }
    // A later check must not remain complete if a required field is undone.
    fn step_results(&self) -> HashMap<&str, bool> {
        let mut result = HashMap::new();
        for step in items(&self.model["steps"]) {
            let ready = items(&step["requires"])
                .iter()
                .all(|id| result.get(text(id)) != Some(&false));
            result.insert(
                text(&step["id"]),
                ready && passed(&step["check"], &self.state),
            );
        }
        result
    }
    pub(super) fn bind_summary(
        &mut self,
        summary: &mut HashMap<String, Arc<std::sync::atomic::AtomicBool>>,
    ) {
        let results = self
            .step_results()
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect::<Vec<_>>();
        for (id, done) in results {
            let status = Arc::new(std::sync::atomic::AtomicBool::new(done));
            self.summary.insert(id.clone(), status.clone());
            summary.insert(id, status);
        }
    }
    fn highlight(&self) -> Vec<&str> {
        let Some(i) = self.active else { return vec![] };
        let step = &self.model["steps"][i];
        if let Some(fields) = step["highlight"].as_array() {
            return fields.iter().map(text).collect();
        }
        items(&step["check"]["all"])
            .iter()
            .chain(items(&step["check"]["any"]))
            .map(|r| text(&r["field"]))
            .collect()
    }
    fn update(&mut self) {
        let steps = items(&self.model["steps"]);
        for _ in 0..=steps.len() {
            if let Err(msg) = recompute(&self.model, &mut self.state) {
                self.feedback = msg;
                if let Some(outputs) = self.model["outputs"].as_object() {
                    for key in outputs.keys() {
                        self.state[key] = V::Null
                    }
                }
            }
            let current = steps
                .iter()
                .position(|step| !passed(&step["check"], &self.state));
            let setup = steps.iter().enumerate().position(|(i, step)| {
                Some(i) == current
                    || (step["initial"].is_object()
                        && !self.initialized.contains(text(&step["id"])))
            });
            if let Some(step) = setup.map(|i| &steps[i]) {
                if self.initialized.insert(text(&step["id"]).to_owned()) {
                    if let Some(initial) = step["initial"].as_object() {
                        for (k, v) in initial {
                            if let Ok(x) = normalize(&self.model["fields"][k], v) {
                                self.state[k] = x
                            }
                        }
                        self.touched = false;
                        continue;
                    }
                }
            }
            let changed = self.active != current;
            self.active = current;
            for (id, done) in self.step_results() {
                if let Some(flag) = self.summary.get(id) {
                    flag.store(done, std::sync::atomic::Ordering::Relaxed);
                }
            }
            if changed {
                self.touched = false;
                let next = self
                    .highlight()
                    .iter()
                    .find_map(|k| self.model["fields"][*k]["tab"].as_str())
                    .map(str::to_owned);
                if let Some(tab) = next {
                    self.tab = tab
                }
            }
            break;
        }
    }
    fn action(&mut self, index: usize) -> Result<(), String> {
        let mut next = self.state.clone();
        for (k, v) in self.model["actions"][index]["set"]
            .as_object()
            .ok_or("invalid action")?
        {
            let val = if let Some(expr) = v["expr"].as_str() {
                json!(evaluate(expr, &self.state)?)
            } else {
                v.clone()
            };
            next[k] = normalize(&self.model["fields"][k], &val)?;
        }
        self.state = next;
        self.results.clear();
        self.touched = true;
        self.update();
        Ok(())
    }
    pub(super) fn show(&mut self, ui: &mut Ui, c: &Theme) {
        let locale = text(&self.model["locale"])
            .split('-')
            .next()
            .unwrap_or("en")
            .to_owned();
        let tr = |ko: &'static str, en: &'static str, ja: &'static str| match locale.as_str() {
            "ko" | "und" => ko,
            "ja" => ja,
            _ => en,
        };
        let diagnostic = |message: &str| match message {
            "result out of range" => tr(
                "계산 범위를 벗어났습니다. 0으로 나누었는지 확인하세요.",
                "Result out of range",
                "計算範囲外です。0 で割っていないか確認してください。",
            )
            .to_owned(),
            "program limit exceeded" => tr(
                "수식을 더 짧게 나눠 보세요.",
                "Program limit exceeded",
                "式を短く分けてください。",
            )
            .to_owned(),
            v if v == "expected a single result" || v.starts_with("missing operand") => tr(
                "수식에 필요한 숫자와 연산자의 개수를 확인하세요.",
                "Check the number of operands and operators.",
                "式の数値と演算子の数を確認してください。",
            )
            .to_owned(),
            v if v.starts_with("unknown numeric field or instruction ") => format!(
                "{} · {}",
                tr(
                    "알 수 없는 필드나 연산자",
                    "Unknown input",
                    "不明な項目または演算子"
                ),
                v.trim_start_matches("unknown numeric field or instruction ")
                    .chars()
                    .take(54)
                    .collect::<String>()
            ),
            _ => message.to_owned(),
        };
        Frame::NONE
            .inner_margin(9)
            .stroke(Stroke::new(1_f32, c.line))
            .corner_radius(10)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(8., 4.);
                if let Some(desc) = self.model["description"].as_str().filter(|s| !s.is_empty()) {
                    ui.colored_label(c.sub, desc);
                }
                let tabs = items(&self.model["tabs"]);
                if tabs.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        for tab in tabs {
                            if ui
                                .selectable_label(text(tab) == self.tab, text(tab))
                                .clicked()
                            {
                                self.tab = text(tab).into()
                            }
                        }
                    });
                }
                if let Some(scene) = self.model.get("scene").filter(|v| !v.is_null()) {
                    if let Err(e) = draw(ui, scene, &self.state, c) {
                        self.feedback = e
                    }
                }
                let marked = self
                    .highlight()
                    .iter()
                    .map(|k| k.to_string())
                    .collect::<Vec<_>>();
                let mut changed = false;
                let mut command = None;
                let mut form = |ui: &mut Ui| {
                    for (k, f) in self.model["fields"].as_object().unwrap() {
                        if tabs.len() > 1
                            && f["tab"]
                                .as_str()
                                .is_some_and(|v| !v.is_empty() && v != self.tab)
                        {
                            continue;
                        }
                        let selected = marked.contains(k);
                        let bg = if selected {
                            prose::mix(c.tone, c.bg, 0.08)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.push_id(k, |ui| {
                            Frame::NONE
                                .fill(bg)
                                .inner_margin(egui::Margin::symmetric(7, 4))
                                .corner_radius(6)
                                .show(ui, |ui| {
                                    let width = ui.available_width();
                                    ui.set_width(width);
                                    ui.horizontal(|ui| {
                                        let label = RichText::new(text(&f["label"]))
                                            .color(if selected { c.tone } else { c.ink });
                                        let column = width * 0.38;
                                        ui.allocate_ui_with_layout(
                                            vec2(column, 28.),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_width(column);
                                                let field = ui.add(
                                                    Label::new(label.size(14.))
                                                        .wrap()
                                                        .halign(Align::Min),
                                                );
                                                if let Some(help) =
                                                    f["help"].as_str().filter(|s| !s.is_empty())
                                                {
                                                    field.on_hover_text(help);
                                                }
                                            },
                                        );
                                        let value = &self.state[k];
                                        let mut next = None;
                                        match text(&f["type"]) {
                                            "toggle" => {
                                                let mut v = value.as_bool().unwrap_or(false);
                                                if ui.checkbox(&mut v, "").changed() {
                                                    next = Some(json!(v));
                                                }
                                            }
                                            "select" => {
                                                egui::ComboBox::from_id_salt("option")
                                                    .selected_text(text(value))
                                                    .width(ui.available_width())
                                                    .show_ui(ui, |ui| {
                                                        for v in items(&f["options"]) {
                                                            if ui
                                                                .selectable_label(
                                                                    v == value,
                                                                    text(v),
                                                                )
                                                                .clicked()
                                                            {
                                                                next = Some(v.clone())
                                                            }
                                                        }
                                                    });
                                            }
                                            "text" | "program" => {
                                                let mut v = text(value).to_string();
                                                let res = ui.add(
                                                    egui::TextEdit::singleline(&mut v)
                                                        .desired_width(
                                                            (ui.available_width()
                                                                - if f["type"] == "program" {
                                                                    72.
                                                                } else {
                                                                    12.
                                                                })
                                                            .max(40.),
                                                        )
                                                        .char_limit(512),
                                                );
                                                if res.changed() {
                                                    next = Some(json!(v.clone()))
                                                }
                                                if f["type"] == "program"
                                                    && (ui
                                                        .button(tr("실행", "Run", "実行"))
                                                        .clicked()
                                                        || res.lost_focus()
                                                            && ui.input(|i| {
                                                                i.key_pressed(egui::Key::Enter)
                                                            }))
                                                {
                                                    self.results.insert(
                                                        k.clone(),
                                                        evaluate(&v, &self.state)
                                                            .map(number)
                                                            .unwrap_or_else(|e| diagnostic(&e)),
                                                    );
                                                }
                                            }
                                            _ => {
                                                let mut n = value.as_f64().unwrap_or(0.);
                                                let range = f["min"].as_f64().unwrap_or(-1e9)
                                                    ..=f["max"].as_f64().unwrap_or(1e9);
                                                let step = f["step"].as_f64().unwrap_or(1.);
                                                let res = if f["type"] == "range" {
                                                    ui.spacing_mut().slider_width =
                                                        (ui.available_width() - 98.).max(40.);
                                                    ui.add(
                                                        egui::Slider::new(&mut n, range)
                                                            .step_by(step)
                                                            .logarithmic(false),
                                                    )
                                                } else {
                                                    ui.add_sized(
                                                        vec2(
                                                            (ui.available_width() - 36.).max(45.),
                                                            30.,
                                                        ),
                                                        egui::DragValue::new(&mut n)
                                                            .speed(step)
                                                            .update_while_editing(false),
                                                    )
                                                };
                                                if res.changed() {
                                                    next = Some(json!(n))
                                                }
                                                if let Some(unit) = f["unit"].as_str() {
                                                    ui.weak(unit);
                                                }
                                            }
                                        }
                                        if let Some(v) = next {
                                            self.feedback.clear();
                                            match normalize(f, &v) {
                                                Ok(n) => {
                                                    if v.as_f64() != n.as_f64() {
                                                        self.feedback = format!(
                                                            "{} · {} → {}",
                                                            text(&f["label"]),
                                                            number(v.as_f64().unwrap_or(0.)),
                                                            number(n.as_f64().unwrap_or(0.))
                                                        )
                                                    }
                                                    self.state[k] = n;
                                                    changed = true;
                                                }
                                                Err(e) => self.feedback = e,
                                            }
                                        }
                                    });
                                    if let Some(result) = self.results.get(k) {
                                        ui.colored_label(c.tone, result);
                                    }
                                })
                        });
                    }
                    if !items(&self.model["actions"]).is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for (index, a) in items(&self.model["actions"]).iter().enumerate() {
                                if ui.button(text(&a["label"])).clicked() {
                                    command = Some(index)
                                }
                            }
                        });
                    }
                };
                if let Some(h) = self.model["height"].as_f64() {
                    ScrollArea::vertical().max_height(h as f32).show(ui, form);
                } else {
                    form(ui)
                }
                if changed {
                    self.results.clear();
                    self.touched = true;
                    self.update();
                    ui.ctx().request_repaint()
                }
                if let Some(i) = command {
                    self.feedback.clear();
                    if let Err(e) = self.action(i) {
                        self.feedback = e
                    }
                }
                if !self.feedback.is_empty() {
                    ui.colored_label(c.sub, diagnostic(&self.feedback));
                } else if self.touched {
                    if let Some(message) = self
                        .active
                        .and_then(|i| self.model["steps"][i]["feedback"].as_str())
                        .filter(|s| !s.is_empty())
                    {
                        ui.colored_label(c.sub, message);
                    }
                }
                if let Some(outputs) = self.model["outputs"].as_object() {
                    for (k, f) in outputs {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(text(&f["label"])).color(c.sub));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.colored_label(
                                    c.tone,
                                    format!(
                                        "{} {}",
                                        self.state[k]
                                            .as_f64()
                                            .map(number)
                                            .unwrap_or_else(|| "—".into()),
                                        text(&f["unit"])
                                    ),
                                )
                            });
                        });
                    }
                }
            });
    }
}

fn draw(ui: &mut Ui, scene: &V, state: &V, c: &Theme) -> Result<(), String> {
    let size = ui.available_width().min(640.);
    let (rect, _) = ui.allocate_exact_size(vec2(size, size * 0.5), Sense::hover());
    let scale = size / 480.;
    let canvas = ui.painter_at(rect);
    let point = |x: f32, y: f32| pos2(rect.left() + x * scale, rect.top() + y * scale);
    let color = |v: &V| Color32::from_hex(text(v)).unwrap_or(c.tone);
    for item in items(&scene["items"]) {
        let at = |k: &str| -> Result<f32, String> {
            Ok(item[k]
                .as_f64()
                .map(Ok)
                .unwrap_or_else(|| evaluate(text(&item[k]), state))?
                .clamp(-10000., 10000.) as f32)
        };
        let p = point(at("x")?, at("y")?);
        let fill = color(&item["color"]);
        match text(&item["kind"]) {
            "circle" => {
                canvas.circle_filled(p, at("r")?.abs() * scale, fill);
            }
            "line" => {
                canvas.line_segment(
                    [p, point(at("x2")?, at("y2")?)],
                    Stroke::new(2. * scale, fill),
                );
            }
            "rect" => {
                canvas.rect_filled(
                    egui::Rect::from_two_pos(p, p + vec2(at("w")?, at("h")?) * scale),
                    0,
                    fill,
                );
            }
            _ => {
                canvas.text(
                    p,
                    egui::Align2::LEFT_BOTTOM,
                    text(&item["text"]),
                    FontId::proportional(14. * scale),
                    fill,
                );
            }
        }
    }
    if let Some(mesh) = scene.get("mesh") {
        let (sin, cos) = evaluate(text(&mesh["angle"]), state)?
            .to_radians()
            .sin_cos();
        let pts = items(&mesh["vertices"])
            .iter()
            .map(|v| {
                let x = v[0].as_f64().unwrap_or_default();
                let y = v[1].as_f64().unwrap_or_default();
                let z = v[2].as_f64().unwrap_or_default();
                let depth = z * cos - x * sin;
                let p = point(
                    (240. + 68. * (x * cos + z * sin)) as f32,
                    (120. - 68. * (y * 0.92 - depth * 0.39)) as f32,
                );
                (p, depth * 0.92 + y * 0.39)
            })
            .collect::<Vec<_>>();
        let mut triangles = vec![];
        for face in items(&mesh["faces"]) {
            let mut d = 0.;
            let mut poly = vec![];
            for n in items(face) {
                let (p, z) = pts
                    .get(n.as_u64().unwrap_or(u64::MAX) as usize)
                    .ok_or("invalid vertex")?;
                poly.push(*p);
                d += z
            }
            triangles.push((d, poly));
        }
        triangles.sort_by(|a, b| a.0.total_cmp(&b.0));
        let alpha = evaluate(mesh["opacity"].as_str().unwrap_or("1"), state)?.clamp(0., 1.) as f32;
        let wire = evaluate(mesh["wireframe"].as_str().unwrap_or("0"), state)? != 0.;
        let fill = color(&mesh["color"]).gamma_multiply(alpha);
        for (d, poly) in triangles {
            let inner = if wire {
                Color32::TRANSPARENT
            } else {
                fill.gamma_multiply((0.48 + d as f32 * 0.09).clamp(0.1, 0.95))
            };
            canvas.add(egui::Shape::convex_polygon(
                poly,
                inner,
                Stroke::new(2. * scale, fill),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_tab_panel_shows_only_the_field_until_feedback_is_needed() {
        let mut panel = Panel::parse(&json!({
            "version": 1, "locale": "en", "title": "Inspector", "component": "Settings",
            "unity": "6000", "tabs": ["General"], "tab": "General",
            "fields": {"enabled": {"type": "toggle", "tab": "General", "label": "Enabled", "value": false}},
            "steps": [{"id": "enable", "title": "Enable the option", "feedback": "Try again",
                       "check": {"all": [{"field": "enabled", "equals": true}]}}]
        }).to_string()).unwrap();
        let ctx = egui::Context::default();
        let render = |panel: &mut Panel, editor| {
            let frame = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(320.);
                    panel.show(ui, &Theme::new(ui, editor, false));
                });
            });
            frame
                .shapes
                .iter()
                .filter_map(|item| match &item.shape {
                    egui::Shape::Text(t) if !t.galley.text().is_empty() => {
                        Some(t.galley.text().to_owned())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(render(&mut panel, true), ["Enabled"]);
        panel.touched = true;
        assert_eq!(render(&mut panel, false), ["Enabled", "Try again"]);
        panel.state["enabled"] = json!(true);
        panel.update();
        assert_eq!(render(&mut panel, false), ["Enabled"]);
    }

    #[test]
    fn inspector_draws_in_reader_and_editor_and_tracks_the_normalized_value() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let disk = tora_core::Disk::new(&root).unwrap();
        let output = tora_core::compile(
            &disk,
            &tora_core::Options {
                help: true,
                ..Default::default()
            },
        )
        .unwrap();
        let page = output
            .pages
            .iter()
            .find(|p| p["id"] == "components" && p["locale"] == "en")
            .unwrap();
        let mut article =
            Article::parse(std::str::from_utf8(&output.files[text(&page["url"])]).unwrap());
        let ctx = egui::Context::default();
        for (editor, width) in [(true, 340.), (false, 770.)] {
            article.editor_mode(editor);
            let frame = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(width, 6000.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        article.show(ui, None, &mut |_| None);
                    });
                },
            );
            assert!(!frame.shapes.is_empty());
        }
        let mut panels = article.blocks.iter_mut().filter_map(|b| {
            if let Block::Panel(panel) = b {
                Some(panel)
            } else {
                None
            }
        });
        let p = panels.next().unwrap();
        assert_eq!(p.active, Some(0));
        assert_eq!(p.tab, "Frame");
        assert_eq!(p.state["width"], 640.);
        p.action(0).unwrap();
        assert_eq!(p.state["pixels"], 2073600.);
        assert_eq!(p.active, Some(1));
        assert_eq!(p.tab, "Sampling");
        p.state["samples"] = normalize(&p.model["fields"]["samples"], &json!(99)).unwrap();
        p.update();
        assert_eq!(p.active, None);
        assert_eq!(p.state["samples"], 8.);
        assert!(p.summary["clamp-samples"].load(std::sync::atomic::Ordering::Relaxed));
        // Changing the resolution again invalidates both steps without a dedicated reset.
        p.action(1).unwrap();
        assert_eq!(p.active, Some(0));
        assert_eq!(p.tab, "Frame");
        assert_eq!(p.state["samples"], 8.);
        assert!(!p.summary["clamp-samples"].load(std::sync::atomic::Ordering::Relaxed));
        let model = panels.next().unwrap();
        assert_eq!(
            number(evaluate(text(&model.state["formula"]), &model.state).unwrap()),
            "0.5"
        );
        model.action(0).unwrap();
        assert_eq!(model.state["angle"], 45.);
        assert_eq!(p.state["width"], 1280.);
    }
}
