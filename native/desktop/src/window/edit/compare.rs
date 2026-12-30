//! UI for the same comparison API used by the local editor and Studio.
//! Page indexing, diffs and mutations stay off the render thread.
use super::{widgets::dialog, *};

#[derive(Default)]
pub(super) struct Comparison {
    pub(super) open: bool,
    pending: Option<Background<(Value, Value)>>,
    error: String,
    report: Value,
    detail: Option<(Value, Value)>,
    query: String,
    pending_only: bool,
    add: bool,
    code: String,
    label: String,
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn state(id: &str) -> &str {
    match id {
        "source" => "원문",
        "current" => "최신",
        "stale" => "수정 필요",
        "missing" => "누락",
        "unreviewed" => "미검토",
        "orphan" => "원문 없음",
        "absent" => "—",
        "added" => "추가",
        "removed" => "삭제",
        "changed" => "변경",
        "same" => "동일",
        _ => id,
    }
}
fn issues(cell: &Value) -> String {
    list(&cell["issues"])
        .iter()
        .map(|k| match text(k) {
            "anchors" => "섹션 ID",
            "outline" => "목차",
            "help" => "도움말 연결",
            "code" => "코드 예제",
            "components" => "블록 설정",
            "navigation" => "분류와 순서",
            "images" => "이미지 경로",
            "invalidAnchors" => "잘못된 섹션 ID",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" · ")
}
fn choose(ui: &mut Ui, key: &str, options: &[Value], value: &mut Value) {
    let selected = options
        .iter()
        .find(|o| o["id"] == *value)
        .map(|o| text(&o["label"]))
        .unwrap_or_default();
    egui::ComboBox::from_id_salt(key)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            for option in options {
                ui.selectable_value(value, option["id"].clone(), text(&option["label"]));
            }
        });
}
fn show_text(ui: &mut Ui, label: &str, source: &Value) {
    let c = colors(ui);
    ui.colored_label(c.muted, label);
    ui.add(
        egui::Label::new(source.as_str().unwrap_or("—"))
            .wrap()
            .selectable(true),
    );
}
fn report_query(data: &Value) -> Value {
    json!({"action":"translations","from":data["from"],"edition":data["edition"],"locale":data["locale"]})
}
enum Next {
    Request(Value),
    Open(String),
    Close,
    Back,
}

impl Comparison {
    fn start(&mut self, ctx: &egui::Context, s: &Session, project: &str, mut query: Value) {
        self.error.clear();
        query["project"] = json!(project);
        let engine = s.engine.clone();
        self.pending = Some(background(ctx, move || {
            let reply = engine
                .lock()
                .map_err(|_| "편집기가 닫혔습니다.")?
                .request(&query)?;
            Ok((query, reply))
        }));
    }
    fn table(&mut self, ui: &mut Ui, height: f32, next: &mut Option<Next>) {
        let c = colors(ui);
        let data = &self.report;
        let versions = data["from"].is_string();
        let editions = list(&data["editions"]);
        let locales = list(&data["locales"]);
        let mut request = report_query(data);
        ui.horizontal_wrapped(|ui| {
            if editions.len() > 1 {
                if ui.selectable_label(!versions, "번역").clicked() && versions {
                    request["from"] = Value::Null;
                    request["locale"] = Value::Null;
                }
                if ui.selectable_label(versions, "버전 비교").clicked() && !versions {
                    if let Some(other) = editions.iter().find(|ed| ed["id"] != request["edition"]) {
                        request["from"] = other["id"].clone();
                    }
                }
                if versions {
                    choose(ui, "older", editions, &mut request["from"]);
                    ui.label("→");
                }
                choose(ui, "edition", editions, &mut request["edition"]);
                if versions && locales.len() > 1 {
                    choose(ui, "language", locales, &mut request["locale"]);
                }
            }
            if !versions && ui.button("언어 추가").clicked() {
                self.add = true;
                self.code.clear();
                self.label.clear();
            }
            if ui.button("새로 고침").clicked() || request != report_query(data) {
                if request["from"] == request["edition"] {
                    if request["from"] != data["from"] {
                        request["edition"] = data["from"].clone();
                    } else {
                        request["from"] = data["edition"].clone();
                    }
                }
                *next = Some(Next::Request(request.clone()));
            }
        });
        ui.add_space(6.);
        if !versions && locales.len() < 2 {
            ui.colored_label(
                c.muted,
                "언어를 추가하면 원문별 번역 상태와 변경 문단을 확인할 수 있습니다.",
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("제목 또는 문서 ID")
                    .desired_width(220.),
            );
            ui.checkbox(
                &mut self.pending_only,
                if versions {
                    "변경된 문서만"
                } else {
                    "검토할 문서만"
                },
            );
            if !versions {
                ui.colored_label(c.muted, format!("검토 대기 {}건", data["pending"]));
            }
        });
        ui.add_space(8.);
        let q = self.query.trim().to_lowercase();
        let cols = list(&data["columns"]);
        let rows = list(&data["rows"])
            .iter()
            .filter(|row| {
                (q.is_empty()
                    || text(&row["id"]).to_lowercase().contains(&q)
                    || text(&row["title"]).to_lowercase().contains(&q))
                    && (!self.pending_only
                        || if versions {
                            row["status"] != "same"
                        } else {
                            list(&row["cells"]).iter().any(|cell| {
                                !matches!(text(&cell["status"]), "source" | "current" | "absent")
                            })
                        })
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            ui.label("조건에 맞는 문서가 없습니다.");
            return;
        }
        let left = (ui.available_width() - cols.len() as f32 * 117.).clamp(180., 340.);
        let width = left + cols.len() as f32 * 117.;
        egui::ScrollArea::horizontal()
            .id_salt("languages")
            .show(ui, |ui| {
                ui.set_width(width.max(ui.available_width()));
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [left, 24.],
                        egui::Label::new(RichText::new("문서").strong()).truncate(),
                    );
                    for col in cols {
                        ui.add_sized(
                            [109., 24.],
                            egui::Label::new(RichText::new(text(&col["label"])).strong())
                                .truncate(),
                        );
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("review-list")
                    .max_height(height)
                    .show_rows(ui, 42., rows.len(), |ui, range| {
                        for i in range {
                            let row = rows[i];
                            ui.horizontal(|ui| {
                                let title =
                                    format!("{}\n{}", text(&row["title"]), text(&row["id"]));
                                ui.add_sized([left, 42.], egui::Label::new(&title).truncate())
                                    .on_hover_text(title);
                                for (j, cell) in list(&row["cells"]).iter().enumerate() {
                                    let status = text(&cell["status"]);
                                    let tint = match status {
                                        "current" | "added" => c.ok,
                                        "missing" | "stale" | "removed" | "orphan" => c.alert,
                                        "source" | "changed" => c.tone,
                                        _ => c.muted,
                                    };
                                    let clicked = ui
                                        .add_sized(
                                            [109., 32.],
                                            egui::Button::new(
                                                RichText::new(state(status)).color(tint),
                                            ),
                                        )
                                        .on_hover_text(issues(cell))
                                        .clicked();
                                    if !clicked || status == "absent" {
                                        continue;
                                    }
                                    if (j == 0 || status == "orphan") && cell["file"].is_string() {
                                        *next = Some(Next::Open(text(&cell["file"]).into()));
                                    } else {
                                        let mut args = report_query(data);
                                        args["action"] = json!("compare");
                                        args["id"] = row["id"].clone();
                                        args["lang"] = cell["lang"].clone();
                                        *next = Some(Next::Request(args));
                                    }
                                }
                            });
                        }
                    });
            });
    }
    fn detail(ui: &mut Ui, height: f32, query: &Value, result: &Value, next: &mut Option<Next>) {
        let c = colors(ui);
        let versions = query["from"].is_string();
        ui.horizontal_wrapped(|ui| {
            if ui.button("목록으로").clicked() {
                *next = Some(Next::Back);
            }
            ui.label(RichText::new(text(&query["id"])).strong());
            if versions {
                ui.label(format!(
                    "{} → {}",
                    text(&query["from"]),
                    text(&query["edition"])
                ));
            } else {
                ui.label(text(&result["label"]));
            }
            ui.colored_label(c.tone, state(text(&result["status"])));
            if ui.button("새로 고침").clicked() {
                *next = Some(Next::Request(query.clone()));
            }
        });
        let differs = issues(result);
        if !differs.is_empty() {
            ui.colored_label(c.alert, format!("다른 항목 · {differs}"));
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(("paragraphs", text(&query["id"])))
            .max_height(height)
            .show(ui, |ui| {
                if result["changes"].is_array() {
                    if list(&result["changes"]).is_empty() {
                        ui.colored_label(c.muted, if !versions && result["status"]=="stale" {
                            "원문 문단은 그대로입니다. 번역의 구성이나 연결된 자료가 바뀌었는지 확인하세요."
                        } else { "변경된 본문 문단이 없습니다." });
                    } else {
                        ui.strong(if versions {
                            "버전 간 변경 문단"
                        } else {
                            "검토 이후 원문에서 바뀐 문단"
                        });
                        for change in list(&result["changes"]) {
                            ui.columns(2, |cols| {
                                for (j, (key, name)) in
                                    [("before", "이전"), ("after", "현재")].iter().enumerate()
                                {
                                    let line = change[format!("{key}Line")]
                                        .as_u64()
                                        .map_or_else(String::new, |n| format!(" · {n}행"));
                                    show_text(&mut cols[j], &format!("{name}{line}"), &change[key]);
                                }
                            });
                            ui.separator();
                        }
                    }
                }
                if !versions {
                    egui::CollapsingHeader::new("원문과 번역 함께 보기")
                        .id_salt((text(&query["id"]), text(&query["lang"])))
                        .default_open(list(&result["changes"]).is_empty())
                        .show(ui, |ui| {
                            ui.columns(2, |cols| {
                                show_text(&mut cols[0], "원문", &result["original"]);
                                show_text(
                                    &mut cols[1],
                                    text(&result["label"]),
                                    &result["translation"],
                                );
                            })
                        });
                }
            });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (key, title) in [
                (
                    "source",
                    if versions {
                        "이전 버전 열기"
                    } else {
                        "원문 열기"
                    },
                ),
                (
                    "file",
                    if versions {
                        "현재 버전 열기"
                    } else {
                        "번역 열기"
                    },
                ),
            ] {
                if let Some(path) = result[key].as_str() {
                    if ui.button(title).clicked() {
                        *next = Some(Next::Open(path.into()));
                    }
                }
            }
            if !versions {
                let action = match text(&result["status"]) {
                    "missing" => Some(("translate", "원문 복사해 시작")),
                    "unreviewed" | "stale" => Some(("review", "검토 완료")),
                    _ => None,
                };
                if let Some((key, title)) = action {
                    if ui.button(RichText::new(title).color(c.tone)).clicked() {
                        let mut args = query.clone();
                        args["action"] = json!(key);
                        args["token"] = result["token"].clone();
                        *next = Some(Next::Request(args));
                    }
                }
            }
        });
    }
    fn language_form(&mut self, ui: &mut Ui, next: &mut Option<Next>) {
        ui.label("tora.yml에 번역 언어를 등록합니다.");
        for (caption, input, hint) in [
            ("언어 코드", &mut self.code, "en, ko, ja"),
            ("표시 이름", &mut self.label, "English"),
        ] {
            ui.horizontal(|ui| {
                ui.label(caption);
                ui.add(TextEdit::singleline(input).hint_text(hint).char_limit(48));
            });
        }
        ui.horizontal(|ui| {
            if ui.button("취소").clicked() {
                *next = Some(Next::Back);
            }
            let ready = !self.code.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new("언어 추가"))
                .clicked()
            {
                let request = json!({
                    "action":"locale-add",
                    "version":self.report["version"],
                    "language":self.code,
                    "label":self.label
                });
                *next = Some(Next::Request(request));
            }
        });
    }

    fn panel(&mut self, ctx: &egui::Context) -> Option<Next> {
        let mut next = None;
        let modal = dialog(ctx, "translations", 20).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() * 0.93 - 40.).clamp(265., 840.));
            let height = (ctx.screen_rect().height() * 0.85 - 225.).clamp(96., 510.);
            let c = colors(ui);
            ui.horizontal(|ui| {
                ui.label(RichText::new("번역 및 버전 관리").font(font(18., true)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(self.pending.is_none(), egui::Button::new("닫기"))
                        .clicked()
                    {
                        next = Some(Next::Close);
                    }
                });
            });
            ui.add_space(12.);
            if !self.error.is_empty() {
                ui.colored_label(c.alert, &self.error);
            }
            if self.pending.is_some() {
                ui.spinner();
            } else if self.report.is_null() {
                if ui.button("다시 확인").clicked() {
                    next = Some(Next::Request(json!({"action":"translations"})));
                }
            } else if self.add {
                self.language_form(ui, &mut next);
            } else if let Some((query, detail)) = &self.detail {
                Self::detail(ui, height, query, detail, &mut next);
            } else {
                self.table(ui, height, &mut next);
            }
        });
        if modal.should_close() && self.pending.is_none() {
            return Some(Next::Close);
        }
        next
    }
}

impl Editor {
    pub(in crate::window) fn compare(&mut self, s: &Session, ctx: &egui::Context) -> Result<()> {
        self.save(s)?;
        self.checking = None;
        self.comparison = Comparison {
            open: true,
            ..Comparison::default()
        };
        self.comparison
            .start(ctx, s, &self.project, json!({"action":"translations"}));
        Ok(())
    }
    pub(super) fn compare_dialog(&mut self, s: &Session, ctx: &egui::Context) -> Result<()> {
        let mut next = None;
        let panel = &mut self.comparison;
        if let Some(reply) = poll(&mut panel.pending) {
            match reply {
                Err(message) => panel.error = message,
                Ok((query, result)) => match text(&query["action"]) {
                    "translations" => {
                        panel.report = result;
                        panel.detail = None;
                        panel.add = false;
                    }
                    "compare" => panel.detail = Some((query, result)),
                    "translate" => next = Some(Next::Open(text(&result["file"]).into())),
                    _ => {
                        if query["action"] == "locale-add" {
                            self.due = Some(Instant::now());
                        }
                        next = Some(Next::Request(report_query(&panel.report)));
                    }
                },
            }
        }
        match next.or_else(|| panel.panel(ctx)) {
            Some(Next::Open(file)) => {
                let info = s.request(json!({"action":"list","project":self.project}))?;
                self.set_files(sorted_files(&info)?);
                self.clear_filter = true;
                if self.read(s, &file)? {
                    self.comparison = Comparison::default();
                }
            }
            Some(Next::Close) => self.comparison = Comparison::default(),
            Some(Next::Back) => {
                panel.detail = None;
                panel.add = false;
                panel.error.clear();
            }
            Some(Next::Request(args)) => panel.start(ctx, s, &self.project, args),
            None => return Ok(()),
        }
        ctx.request_repaint();
        Ok(())
    }
}
