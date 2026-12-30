use super::widgets::*;
use super::*;

#[derive(Default)]
pub(super) struct Form {
    pub(super) link: bool,
    pub(super) title: String,
    pub(super) focus: bool,
    pub(super) path: String,
    pub(super) manual: bool,
    pub(super) error: String,
}

fn relative(from: &str, to: &str) -> String {
    let dirs: Vec<_> = from
        .rsplit_once('/')
        .map(|(dir, _)| dir.split('/').collect())
        .unwrap_or_default();
    let parts: Vec<_> = to.split('/').collect();
    let shared = dirs.iter().zip(&parts).take_while(|(a, b)| a == b).count();
    let prefix = if shared == dirs.len() {
        "./".to_owned()
    } else {
        "../".repeat(dirs.len() - shared)
    };
    prefix + &parts[shared..].join("/").replace(' ', "%20")
}

impl Editor {
    pub(super) fn document_dialog(&mut self, s: &Session, ctx: &egui::Context) -> Result<()> {
        let link = self.form.link;
        let mut close = false;
        let mut submit = false;
        let parent = self
            .file
            .rsplit_once('/')
            .map_or("docs", |(dir, _)| dir)
            .to_owned();
        if self.add && self.form.path.is_empty() && !self.form.manual {
            self.form.path = format!("{parent}/");
            self.form.focus = true;
        }
        let modal = dialog(ctx, if link { "link" } else { "new-document" }, 24).show(ctx, |ui| {
            let c = colors(ui);
            ui.set_width((ctx.screen_rect().width() * 0.94).min(410.) - 50.);
            ui.spacing_mut().item_spacing.y = 0.;
            ui.label(
                RichText::new(if link { "링크 삽입" } else { "새 문서" }).font(font(18., true)),
            );
            ui.add_space(4.);
            field_title(ui, if link { "표시할 글자" } else { "제목" });
            let title = input(
                ui,
                &mut self.form.title,
                if link { "" } else { "설치하기" },
                if link { 1024 } else { 100 },
            );
            if std::mem::take(&mut self.form.focus) {
                title.request_focus();
            }
            if title.changed() && !link && !self.form.manual {
                let slug = self
                    .form
                    .title
                    .trim()
                    .to_lowercase()
                    .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("-");
                self.form.path = if slug.is_empty() {
                    format!("{parent}/")
                } else {
                    format!("{parent}/{slug}.md")
                };
            }
            field_title(
                ui,
                if link {
                    "문서 또는 URL"
                } else {
                    "파일 경로"
                },
            );
            let path = input(
                ui,
                &mut self.form.path,
                if link {
                    "./install.md"
                } else {
                    "docs/install.md"
                },
                if link { 4096 } else { 200 },
            );
            if path.changed() {
                self.form.manual = !self.form.path.trim().is_empty();
            }
            ui.add_space(6.);
            if link && self.files.len() > 1 {
                let picker = egui::ComboBox::from_id_salt("target-document")
                    .selected_text("문서에서 선택")
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for target in self.files.iter().filter(|f| **f != self.file) {
                            let url = relative(&self.file, target);
                            let choice = ui.selectable_label(self.form.path == url, target);
                            option_feedback(ui, &choice);
                            if choice.clicked() {
                                self.form.path = url;
                                if self.form.title.trim().is_empty() {
                                    self.form.title = target
                                        .rsplit('/')
                                        .next()
                                        .unwrap()
                                        .trim_end_matches(".md")
                                        .to_owned();
                                }
                            }
                        }
                    });
                option_feedback(ui, &picker.response);
            } else if !link {
                ui.label(
                    RichText::new("기존 문서 폴더에 Markdown 파일을 만듭니다.")
                        .font(font(12., false))
                        .color(c.muted),
                );
            }
            if !self.form.error.is_empty() {
                ui.add_space(6.);
                ui.colored_label(c.alert, &self.form.error);
            }
            let valid = !self.form.title.trim().is_empty()
                && !self.form.path.trim().is_empty()
                && (link || !self.form.path.ends_with('/'));
            (submit, close) = actions(ui, if link { "삽입" } else { "만들기" }, valid);
            if valid
                && (title.lost_focus() || path.lost_focus())
                && ui.input(|i| i.key_pressed(Key::Enter))
            {
                submit = true;
            }
        });
        if submit && link {
            let value = format!("[{}]({})", self.form.title.trim(), self.form.path.trim());
            self.insert(ctx, &value, 0, value.chars().count());
            close = true;
        } else if submit && self.can_leave(s) {
            let mut file = self.form.path.trim().replace('\\', "/");
            if !file.contains('/') {
                file = format!("{parent}/{file}");
            }
            if !file.ends_with(".md") && !file.ends_with(".mdx") {
                file.push_str(".md");
            }
            let result = s.request(json!({"action":"create","file":file,"project":self.project,
                "text":format!("# {}\n",self.form.title.trim())}));
            match result {
                Err(err) => self.form.error = err.to_string(),
                Ok(_) => {
                    close = true;
                    self.add = false;
                    self.form = Form::default();
                    let info = s.request(json!({"action":"list","project":self.project}))?;
                    self.set_files(sorted_files(&info)?);
                    self.clear_filter = true;
                    self.load(
                        s.request(json!({"action":"read","file":file,"project":self.project}))?,
                    );
                    if self.layout == 2 {
                        self.layout = 1;
                    }
                }
            }
        }
        if close || modal.should_close() {
            self.add = false;
            self.form = Form::default();
            ctx.request_repaint();
        }
        Ok(())
    }
}
