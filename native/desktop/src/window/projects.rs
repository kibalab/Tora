use super::design::*;
use super::edit::widgets::*;
use super::*;
use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, Ui};

#[derive(Default)]
pub(super) struct Projects {
    pub(super) selected: Option<String>,
    list: Option<Value>,
    form: Option<Form>,
    drag: Option<usize>,
    error: String,
    progress: String,
}

#[derive(Default)]
struct Form {
    op: &'static str,
    name: String,
    fallback: String,
    path: String,
    slug: String,
    old_slug: String,
    template: usize,
    custom_path: bool,
    custom_slug: bool,
    manual: bool,
}

fn field<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap_or_default()
}

fn address(slug: &str) -> String {
    if slug.is_empty() {
        "/".into()
    } else {
        format!("/{slug}/")
    }
}

impl Form {
    fn fields(&mut self, ui: &mut Ui, list: &Value) -> (Option<Value>, bool) {
        let c = colors(ui);
        let creating = self.op == "create";
        let editing = self.op == "update";
        let attaching = self.op == "attach";
        if self.op == "remove" {
            ui.label(
                RichText::new(format!("{} 프로젝트를 목록에서 삭제할까요?", self.name))
                    .font(font(14., true)),
            );
            ui.add_space(10.);
            ui.label(
                RichText::new(format!(
                    "위키에서만 제외합니다. {} 폴더와 안에 있는 원본 문서는 그대로 남습니다.",
                    self.path
                ))
                .font(font(13., false))
                .color(c.muted),
            );
            let (submit, cancel) = actions(ui, "목록에서 삭제", true);
            return (
                submit.then(|| json!({"op":"remove","path":self.path})),
                cancel,
            );
        }
        let candidates = list["candidates"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        ui.spacing_mut().interact_size.y = 35.;
        ui.style_mut().visuals.widgets.inactive.weak_bg_fill = c.paper;
        if attaching && !candidates.is_empty() {
            field_title(ui, "기존 프로젝트");
            egui::ComboBox::from_id_salt("project_folder")
                .width(ui.available_width())
                .truncate()
                .selected_text(if self.manual || self.path.is_empty() {
                    "직접 입력".to_owned()
                } else {
                    format!("{} · {}", self.fallback, self.path)
                })
                .show_ui(ui, |ui| {
                    for item in candidates {
                        let path = field(item, "path");
                        let name = field(item, "label");
                        if ui
                            .selectable_label(self.path == path, format!("{name} · {path}"))
                            .clicked()
                        {
                            self.path = path.into();
                            self.fallback = name.into();
                            self.custom_slug = false;
                            self.manual = false;
                        }
                    }
                    if ui.selectable_label(self.manual, "직접 입력").clicked() {
                        self.manual = true;
                        self.path.clear();
                        self.fallback.clear();
                        self.custom_slug = false;
                    }
                });
        }
        field_title(ui, "프로젝트 이름");
        let hint = if creating {
            "지도 플러그인"
        } else if self.fallback.is_empty() {
            "기본 이름 사용"
        } else {
            &self.fallback
        };
        input(ui, &mut self.name, hint, 120);
        if !self.custom_slug && !editing {
            self.slug = if creating {
                self.name
                    .trim()
                    .to_lowercase()
                    .split(|c: char| !c.is_alphanumeric() && c != '_')
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("-")
                    .chars()
                    .take(100)
                    .collect()
            } else {
                self.path
                    .trim()
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            };
        }
        field_title(ui, "주소");
        self.custom_slug |= input(ui, &mut self.slug, "map", 100).changed();
        if creating && !self.custom_path {
            self.path = if self.slug.is_empty() {
                String::new()
            } else {
                format!("projects/{}", self.slug)
            };
        }
        ui.add_space(6.);
        let prefix = if editing && self.slug != self.old_slug {
            "주소를 바꾸면 기존 링크가 끊길 수 있습니다."
        } else {
            "위키 주소"
        };
        ui.label(
            RichText::new(format!("{prefix} {}", address(&self.slug)))
                .font(font(12., false))
                .color(c.muted),
        );
        field_title(ui, "폴더 경로");
        if editing || (attaching && !self.manual && !candidates.is_empty()) {
            ui.add_enabled_ui(false, |ui| {
                input(ui, &mut self.path, "projects/map", 320);
            });
        } else {
            self.custom_path |= input(ui, &mut self.path, "projects/map", 320).changed();
        }
        ui.add_space(6.);
        let hint = if creating {
            "위키 폴더 안에 새 프로젝트와 문서를 만듭니다."
        } else if attaching {
            "위키 폴더 안에서 docs 폴더가 있는 프로젝트를 선택하세요."
        } else {
            "프로젝트의 원본 폴더는 유지됩니다."
        };
        ui.label(RichText::new(hint).font(font(12., false)).color(c.muted));
        if creating {
            field_title(ui, "템플릿");
            egui::ComboBox::from_id_salt("project_template")
                .width(ui.available_width())
                .selected_text(TEMPLATES[self.template].1)
                .show_ui(ui, |ui| {
                    for (i, (_, name)) in TEMPLATES.iter().enumerate() {
                        ui.selectable_value(&mut self.template, i, *name);
                    }
                });
        }
        let valid = (!creating || !self.name.trim().is_empty())
            && !self.path.trim().is_empty()
            && !self.slug.trim().is_empty();
        let (submit, cancel) = actions(
            ui,
            if creating {
                "추가"
            } else if editing {
                "저장"
            } else {
                "연결"
            },
            valid,
        );
        (
            submit.then(|| {
                json!({"op":self.op, "label":self.name.trim(), "path":self.path.trim(),
            "slug":self.slug.trim(), "template":TEMPLATES[self.template].0})
            }),
            cancel,
        )
    }
}

impl Projects {
    fn browse(&mut self, ui: &mut Ui, list: &Value, active: &str, dirty: bool) -> Option<Value> {
        let c = colors(ui);
        let mut request = None;
        let items = list["items"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let multiple = items.len() > 1;
        egui::ScrollArea::vertical().max_height(ui.ctx().screen_rect().height()*0.52)
            .auto_shrink([false,true]).show(ui,|ui|{
                for (i,item) in items.iter().enumerate() {
                    let path=field(item,"path");
                    let name=field(item,"label");
                    let slug=field(item,"slug");
                    let missing=item["missing"]==true;
                    let selected=path==active;
                    let(row,_)=ui.allocate_exact_size(vec2(ui.available_width(),66.),Sense::hover());
                    ui.painter().hline(row.x_range(),row.top()+0.5,Stroke::new(1.0_f32,c.line));
                    if multiple {
                        let grip=Rect::from_center_size(row.left_center()+vec2(8.5,0.),vec2(17.,44.));
                        icon(ui,"grip",grip.center(),17.,c.muted);
                        let response=ui.interact(grip,ui.id().with(("drag",i)),Sense::drag())
                            .on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("끌어서 순서 변경");
                        if response.drag_started(){self.drag=Some(i);}
                        if let Some(from)=self.drag {
                            if from!=i && ui.rect_contains_pointer(row) {
                                let y=if from>i{row.top()+1.}else{row.bottom()-1.};
                                ui.painter().hline(row.x_range(),y,Stroke::new(2.0_f32,c.tone));
                                if ui.input(|input|input.pointer.any_released()){
                                    request=Some(json!({"op":"move","path":items[from]["path"],"index":i}));
                                }
                            }
                        }
                    }
                    let card=Rect::from_min_max(row.min+vec2(if multiple{23.}else{0.},8.),
                        row.max-vec2(if multiple{140.}else{0.},7.));
                    let response=ui.interact(card,ui.id().with(("open",path)),if missing {Sense::hover()}else{Sense::click()})
                        .on_hover_text(format!("{name} · {}",if path.is_empty(){"/"}else{path}));
                    if selected||response.hovered(){ui.painter().rect_filled(card,6,if selected{c.tint}else{c.hover});}
                    let badge=if missing{"연결 확인"}else if path.is_empty(){"루트"}else{""};
                    let width=card.width()-14.-if badge.is_empty(){0.}else{7.+text_width(ui,badge,12.,false)};
                    let pos=card.min+vec2(7.,5.);
                    clipped(ui,Rect::from_min_size(pos,vec2(width,21.)),name,14.,true,if selected{c.tone}else{c.ink});
                    if !badge.is_empty(){
                        label(ui,pos+vec2(text_width(ui,name,14.,true).min(width)+7.,10.5),Align2::LEFT_CENTER,badge,12.,false,c.muted);
                    }
                    clipped(ui,Rect::from_min_size(pos+vec2(0.,23.),vec2(card.width()-14.,18.)),&address(slug),12.,false,c.muted);
                    if !missing && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked(){
                        self.selected=Some(path.into());
                    }
                    if multiple{
                        let p=pos2(row.right()-119.,row.center().y);
                        ui.push_id(i,|ui|{
                            if glyph(ui,"up","위로 이동",p,false,i>0){
                                request=Some(json!({"op":"move","path":path,"index":i.saturating_sub(1)}));
                            }
                            if glyph(ui,"down","아래로 이동",p+vec2(34.,0.),false,i+1<items.len()){
                                request=Some(json!({"op":"move","path":path,"index":i+1}));
                            }
                            if !path.is_empty(){
                                if glyph(ui,"pen","수정",p+vec2(68.,0.),false,!missing){
                                    self.form=Some(Form{op:"update",name:field(item,"customLabel").into(),
                                        fallback:field(item,"title").into(),path:path.into(),slug:slug.into(),old_slug:slug.into(),..Default::default()});
                                }
                                if glyph(ui,"trash","삭제",p+vec2(102.,0.),false,true){
                                    if selected&&dirty{
                                        self.error="이 프로젝트에 저장하지 않은 초안이 있습니다. 문서를 저장한 뒤 다시 시도하세요.".into();
                                    }else{
                                        self.form=Some(Form{op:"remove",name:name.into(),path:path.into(),..Default::default()});
                                    }
                                }
                            }
                        });
                    }
                    if i+1==items.len(){line(ui,row);}
                }
            });
        if ui.input(|input| input.pointer.any_released()) {
            self.drag = None;
        }
        ui.add_space(18.);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 34.),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.;
                if button(ui, "프로젝트 추가", "plus", true, true) {
                    self.form = Some(Form {
                        op: "create",
                        ..Default::default()
                    });
                }
                if button(ui, "기존 폴더 연결", "folder", false, true) {
                    let item = &list["candidates"][0];
                    self.form = Some(Form {
                        op: "attach",
                        path: field(item, "path").into(),
                        fallback: field(item, "label").into(),
                        manual: item.is_null(),
                        ..Default::default()
                    });
                }
            },
        );
        if self.form.is_some() {
            self.progress.clear();
            self.error.clear();
        }
        request
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        session: &Session,
        open: &mut bool,
        active: &str,
        dirty: bool,
    ) -> Result<bool> {
        let list = match self.list.take() {
            Some(list) => list,
            None => match session.request(json!({"action":"projects"})) {
                Ok(result) => result,
                Err(e) => {
                    *open = false;
                    return Err(e);
                }
            },
        };
        let mut close = false;
        let mut cancel = false;
        let mut refresh = false;
        let mut command = None;
        let modal = dialog(ctx, "manage-projects", 20).show(ctx, |ui| {
            let c = colors(ui);
            ui.set_width((ctx.screen_rect().width() * 0.94).min(535.) - 42.);
            ui.spacing_mut().item_spacing.y = 0.;
            let title = match self.form.as_ref().map(|f| f.op) {
                Some("create") => "프로젝트 추가",
                Some("attach") => "기존 폴더 연결",
                Some("remove") => "프로젝트 삭제",
                Some(_) => "프로젝트 수정",
                None => "프로젝트 관리",
            };
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
            label(
                ui,
                row.left_center(),
                Align2::LEFT_CENTER,
                title,
                18.,
                true,
                c.ink,
            );
            close = glyph(
                ui,
                "close",
                "닫기",
                row.right_center() - vec2(15., 0.),
                false,
                true,
            );
            ui.add_space(16.);
            if let Some(form) = &mut self.form {
                (command, cancel) = egui::ScrollArea::vertical()
                    .id_salt(title)
                    .max_height((ctx.screen_rect().height() * 0.9 - 146.).max(160.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| form.fields(ui, &list))
                    .inner;
            } else {
                command = self.browse(ui, &list, active, dirty);
            }
            if !self.error.is_empty() {
                ui.add_space(14.);
                ui.colored_label(c.alert, &self.error);
                refresh = button(ui, "다시 불러오기", "refresh", false, true);
            } else if !self.progress.is_empty() {
                ui.add_space(14.);
                ui.label(
                    RichText::new(&self.progress)
                        .font(font(13., false))
                        .color(c.muted),
                );
            }
        });
        self.list = Some(list);
        if refresh || close || modal.should_close() {
            *self = Self::default();
            *open = refresh;
            ctx.request_repaint();
        } else if cancel {
            self.form = None;
            self.error.clear();
        } else if let Some(mut change) = command {
            change["action"] = json!("project");
            change["version"] = self.list.as_ref().unwrap()["version"].clone();
            let ok = match field(&change, "op") {
                "create" => "프로젝트를 추가했습니다.",
                "attach" => "기존 폴더를 연결했습니다.",
                "update" => "변경사항을 저장했습니다.",
                "move" => "표시 순서를 저장했습니다.",
                _ => "목록에서 삭제했습니다. 원본 문서는 그대로 남아 있습니다.",
            };
            match session.request(change) {
                Ok(updated) => {
                    self.list = Some(updated);
                    self.form = None;
                    self.error.clear();
                    self.progress = ok.into();
                    ctx.request_repaint();
                    return Ok(true);
                }
                Err(err) => self.error = err.to_string(),
            }
        }
        Ok(false)
    }
}
