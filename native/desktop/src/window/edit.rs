//! Native counterpart of web/editor.js. The authoring engine lives on a
//! shared Rust worker, so no document view requires a browser or a server.
use super::design::*;
use super::projects::Projects;
use super::*;
use egui::{pos2, vec2, Align2, Id, Key, Modifiers, Rect, Sense, Stroke, Ui};
use std::sync::atomic::{AtomicU64, Ordering};

mod autosave;
mod compare;
mod dialogs;
mod live;
mod panes;
mod sidebar;
mod tools;
pub(super) mod widgets;

struct Preview {
    revision: u64,
    draft: Value,
    article: Article,
    live: live::Prepared,
}

type DiskCheck = (u64, Value, Vec<String>, Value, u64);

impl Preview {
    fn parse(revision: u64, draft: Value, source: String) -> Result<Self> {
        let html = draft["html"]
            .as_str()
            .ok_or("미리보기를 만들지 못했습니다.")?;
        let doc = scraper::Html::parse_document(html);
        let mut article = Article::from_document(&doc, html);
        article.editor_mode(true);
        let live = live::Prepared::new(source, &draft, &doc);
        Ok(Self {
            revision,
            draft,
            article,
            live,
        })
    }
}

#[derive(Default)]
pub(super) struct Editor {
    pub(super) file: String,
    project: String,
    projects: Value,
    files: Vec<String>,
    file_list: sidebar::FileList,
    source: String,
    source_layout: panes::SourceLayout,
    saved: String,
    autosave: autosave::Autosave,
    live: live::Live,
    version: Value,
    revision: u64,
    document: u64,
    due: Option<Instant>,
    pending: Option<Background<Preview>>,
    next_check: Option<Instant>,
    checking: Option<Background<DiskCheck>>,
    dependencies: Option<u64>,
    draft: Value,
    preview: Option<Article>,
    diagnostic: String,
    conflict: String,
    anchor: Option<String>,
    pub(super) add: bool,
    form: dialogs::Form,
    pub(super) layout: usize,
    projects_open: bool,
    dialog: Projects,
    comparison: compare::Comparison,
    clear_filter: bool,
    scroll_to_file: bool,
    source_scroll: f32,
    source_ratio: f32,
    preview_extent: f32,
    follow: bool,
    sync: bool,
    phone: bool,
    split: f32,
    position: String,
    last_position: Option<usize>,
    count: String,
}

fn sorted_files(info: &Value) -> Result<Vec<String>> {
    let mut files: Vec<String> = serde_json::from_value(info["files"].clone())?;
    let order = |file: &String| {
        let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
        (
            dir.to_lowercase(),
            !matches!(name, "index.md" | "index.mdx"),
            name.to_lowercase(),
        )
    };
    files.sort_by_cached_key(order);
    Ok(files)
}

impl Editor {
    pub(super) fn new(s: &Session, ctx: &egui::Context) -> Result<Self> {
        let mut editor = Self {
            split: 0.5,
            sync: true,
            ..Self::default()
        };
        editor.reload_projects(s)?;
        ctx.request_repaint();
        Ok(editor)
    }
    fn items(&self) -> &[Value] {
        self.projects["items"].as_array().map_or(&[], Vec::as_slice)
    }
    fn detached(&self) -> bool {
        !self.project.is_empty()
            && !self
                .items()
                .iter()
                .any(|p| p["path"] == self.project && p["missing"] != true)
    }
    pub(super) fn project_label(&self) -> &str {
        self.items()
            .iter()
            .find(|x| x["path"] == self.project)
            .and_then(|x| x["label"].as_str())
            .unwrap_or(&self.project)
    }
    fn reload_projects(&mut self, s: &Session) -> Result<()> {
        self.projects = s.request(json!({"action":"projects","discover":false}))?;
        if self.file.is_empty() || (self.detached() && !self.dirty()) {
            self.switch(s, String::new())?;
        }
        Ok(())
    }
    fn switch(&mut self, s: &Session, project: String) -> Result<()> {
        let info = s.request(json!({"action":"list","project":project}))?;
        let files = sorted_files(&info)?;
        let file = files
            .iter()
            .find(|f| *f == "docs/index.md" || *f == "docs/index.mdx")
            .or(files.first())
            .ok_or("프로젝트에 문서가 없습니다.")?;
        // Bind the new project and source together only after a successful read.
        let page = s.request(json!({"action":"read","file":file,"project":project}))?;
        self.project = project;
        self.dependencies = None;
        self.next_check = Some(Instant::now());
        self.set_files(files);
        self.clear_filter = true;
        self.load(page);
        Ok(())
    }
    fn load(&mut self, page: Value) {
        // A fresh text edit id also gives each document an isolated undo stack.
        debug_assert!(!self.saving());
        self.autosave = autosave::Autosave::default();
        self.live = Default::default();
        self.source_layout = Default::default();
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.document = NEXT.fetch_add(1, Ordering::Relaxed);
        self.file = page["file"].as_str().unwrap_or_default().to_owned();
        self.source = page["text"].as_str().unwrap_or_default().to_owned();
        self.saved.clone_from(&self.source);
        self.version = page["version"].clone();
        self.preview = None;
        self.draft = Value::Null;
        self.diagnostic.clear();
        self.conflict.clear();
        self.anchor = None;
        self.position = "1행 1열".into();
        self.source_scroll = 0.;
        self.source_ratio = 0.;
        self.preview_extent = 0.;
        self.scroll_to_file = true;
        self.changed(true);
    }
    fn read(&mut self, s: &Session, file: &str) -> Result<bool> {
        if !self.can_leave(s) {
            return Ok(false);
        }
        let page = s.request(json!({"action":"read","file":file,"project":self.project}))?;
        self.load(page);
        Ok(true)
    }
    pub(super) fn export(&mut self, s: &Session, web: bool) -> Result<()> {
        if self.dirty() {
            self.save(s)?;
        }
        let name = if web {
            "Tora-site.zip"
        } else {
            "Tora-project.zip"
        };
        if let Some(target) = FileDialog::new()
            .set_file_name(name)
            .add_filter("ZIP", &["zip"])
            .save_file()
        {
            s.export(&target, web)?;
            MessageDialog::new()
                .set_title("Tora Editor")
                .set_description(format!("저장했습니다.\n{}", target.display()))
                .show();
        }
        Ok(())
    }
    pub(super) fn ready(&self) -> bool {
        self.preview.is_some()
            && !self.source.is_empty()
            && (self.layout != 3
                || self.draft["live"]
                    .as_array()
                    .is_some_and(|blocks| !blocks.is_empty()))
    }
    pub(super) fn modal_open(&self) -> bool {
        self.add || self.form.link || self.projects_open || self.comparison.open
    }
    fn source_id(&self) -> Id {
        Id::new(("Markdown", self.document))
    }
    fn changed(&mut self, now: bool) {
        self.revision += 1;
        self.last_position = None;
        let n = self.source.encode_utf16().count().to_string();
        let mut count = String::new();
        for (i, digit) in n.chars().enumerate() {
            if i != 0 && (n.len() - i) % 3 == 0 {
                count.push(',');
            }
            count.push(digit);
        }
        self.count = count + "자";
        self.schedule_save();
        self.due = Some(Instant::now() + Duration::from_millis(if now { 0 } else { 230 }));
        self.next_check = None;
        // Discard any in-flight error as well as its data when the file changes.
        self.checking = None;
    }
    // Check versions off the paint thread. Discard replies that predate a
    // keystroke, file switch or save, including results for disconnected folders.
    fn check_disk(&mut self, s: &Session, ctx: &egui::Context) -> Result<()> {
        if let Some(reply) = poll(&mut self.checking) {
            match reply {
                Ok((rev, projects, files, file, stamp)) if rev == self.revision => {
                    self.projects = projects;
                    if self.detached() {
                        if !self.dirty() {
                            self.switch(s, String::new())?;
                        }
                    } else {
                        self.set_files(files);
                        if self
                            .dependencies
                            .replace(stamp)
                            .is_some_and(|old| old != stamp)
                        {
                            // Recompile the current buffer. Never reload, mark dirty or
                            // trigger a save just because an external dependency changed.
                            self.due = Some(Instant::now());
                        }
                        if file["version"] != self.version {
                            if self.dirty() {
                                self.conflict = "파일이 외부에서 변경되었습니다. 초안을 복사한 뒤 다시 불러오세요.".into();
                            } else {
                                self.load(file);
                            }
                        } else if !self.autosave.failed {
                            self.conflict.clear();
                        }
                    }
                }
                Err(msg) if self.due.is_none() && !self.autosave.failed => self.conflict = msg,
                _ => {}
            }
        }
        // The next activation repaints the window and checks for any
        // outstanding change. Autosaves run independently of focus.
        if !ctx.input(|i| i.focused) {
            self.next_check = Some(Instant::now());
            return Ok(());
        }
        let time = Instant::now();
        let next = *self
            .next_check
            .get_or_insert_with(|| time + Duration::from_secs(2));
        if next <= time && self.checking.is_none() && self.pending.is_none() && self.due.is_none() {
            self.next_check = None;
            let session_engine = s.engine.clone();
            let (project, file, rev) = (self.project.clone(), self.file.clone(), self.revision);
            self.checking = Some(background(ctx, move || {
                let mut engine = session_engine.lock().map_err(|_| "편집기가 닫혔습니다.")?;
                let projects = engine.request(&json!({"action":"projects","discover":false}))?;
                let attached = projects["items"].as_array().is_some_and(|items| {
                    items
                        .iter()
                        .any(|p| p["path"] == project && p["missing"] != true)
                });
                if !attached && !project.is_empty() {
                    return Ok((rev, projects, Vec::new(), Value::Null, 0));
                }
                let info = engine.request(&json!({"action":"list","project":project}))?;
                let data =
                    engine.request(&json!({"action":"read","project":project,"file":file}))?;
                let root = engine.root.join(project);
                drop(engine);
                let stamp = tora_core::Disk::new(&root)?.change_stamp(false);
                Ok((rev, projects, sorted_files(&info)?, data, stamp))
            }));
        }
        if next > time {
            ctx.request_repaint_after(next - time);
        }
        Ok(())
    }
    pub(super) fn tick(
        &mut self,
        s: &Session,
        ctx: &egui::Context,
        error: &mut String,
    ) -> Result<()> {
        self.autosave_tick(s, ctx);
        if !self.modal_open() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
                if let Err(e) = self.save(s) {
                    *error = e.to_string()
                } else {
                    error.clear()
                }
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N)) {
                self.add = true;
            } else if ctx.memory(|m| m.has_focus(self.source_id())) && self.layout <= 1 {
                for (key, tool) in [(Key::B, "bold"), (Key::I, "italic"), (Key::K, "link")] {
                    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key)) {
                        self.tool(ctx, tool);
                    }
                }
            }
            if !self.modal_open() && !self.saving() {
                self.check_disk(s, ctx)?;
            }
        }
        if let Some(result) = poll(&mut self.pending) {
            if self.next_check.is_some_and(|when| when <= Instant::now()) {
                ctx.request_repaint();
            }
            match result {
                Ok(result) if self.revision == result.revision => {
                    self.preview = Some(result.article);
                    self.live.receive(result.live);
                    self.draft = result.draft;
                    self.diagnostic.clear();
                    self.follow |= self.source_ratio > 0.;
                }
                Err(msg) if self.due.is_none() => {
                    // Keep the last good preview visible while correcting syntax.
                    self.diagnostic = msg;
                }
                _ => {}
            }
        }
        if let Some(when) = self.due {
            if self.pending.is_some() {
                // The running worker will wake the UI when it completes.
                return Ok(());
            }
            let wait = when.saturating_duration_since(Instant::now());
            if wait.is_zero() {
                self.due = None;
                let (file, source, project) =
                    (self.file.clone(), self.source.clone(), self.project.clone());
                let session_engine = s.engine.clone();
                let rev = self.revision;
                self.pending = Some(background(ctx, move || {
                    // Release the compiler before parsing. A save can now
                    // finish while long documents are being materialized.
                    let input =
                        json!({"action":"preview","file":file,"text":source,"project":project});
                    let draft = session_engine
                        .lock()
                        .map_err(|_| "편집기가 닫혔습니다.")?
                        .request(&input)?;
                    Preview::parse(rev, draft, source)
                }));
            } else {
                ctx.request_repaint_after(wait);
            }
        }
        Ok(())
    }
    pub(super) fn body(
        &mut self,
        ctx: &egui::Context,
        s: &Session,
        error: &mut String,
    ) -> Result<()> {
        let revision = self.revision;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.panes(ui, s))
            .inner?;
        if self.add || self.form.link {
            if let Err(e) = self.document_dialog(s, ctx) {
                *error = e.to_string();
            }
        }
        if self.comparison.open {
            self.compare_dialog(s, ctx)?;
        }
        if self.projects_open {
            let dirty = self.dirty();
            let changed =
                self.dialog
                    .show(ctx, s, &mut self.projects_open, &self.project, dirty)?;
            if changed {
                self.checking = None;
                self.reload_projects(s)?;
            }
            if let Some(next) = self.dialog.selected.take() {
                if next == self.project || self.can_leave(s) {
                    if next != self.project {
                        self.switch(s, next)?;
                    }
                    self.projects_open = false;
                }
            }
        }
        // An inline change or a dialog action can happen after tick() has
        // scheduled the frame. Arm the new deadlines even with an idle mouse.
        if self.revision != revision {
            ctx.request_repaint();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_groups_by_folder_with_home_first() -> Result<()> {
        let info =
            json!({"files":["docs/sub/b.md","docs/a.md","docs/sub/index.md","docs/index.mdx"]});
        assert_eq!(
            sorted_files(&info)?,
            [
                "docs/index.mdx",
                "docs/a.md",
                "docs/sub/index.md",
                "docs/sub/b.md"
            ]
        );
        Ok(())
    }

    #[test]
    fn formatting_preserves_unicode_selection_and_isolates_document_undo() {
        use egui::text::{CCursor, CCursorRange};
        let ctx = egui::Context::default();
        let mut editor = Editor::default();
        editor.load(json!({"file":"docs/index.md", "text":"가🌱한글 test"}));
        let id = editor.source_id();
        let mut state = egui::text_edit::TextEditState::default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::two(CCursor::new(2), CCursor::new(4))));
        state.store(&ctx, id);
        editor.tool(&ctx, "bold");
        assert_eq!(editor.source, "가🌱**한글** test");
        let state = TextEdit::load_state(&ctx, id).unwrap();
        let selected = state.cursor.char_range().unwrap();
        assert_eq!(selected.as_sorted_char_range(), 4..6);
        let mut undo = state.undoer();
        let (_, before) = undo.undo(&(selected, editor.source.clone())).unwrap();
        assert_eq!(before, "가🌱한글 test");
        editor.load(json!({"file":"docs/other.md","text":"other"}));
        assert_ne!(id, editor.source_id());
        assert!(TextEdit::load_state(&ctx, editor.source_id()).is_none());
    }

    #[test]
    fn save_export_and_reopen_in_reader() -> Result<()> {
        let scratch = crate::test_folder()?;
        let root = scratch.path().join("위키");
        fs::create_dir(&root)?;
        create(&root, "blank", "테스트 문서", "ko")?;
        let session = Session::open(Mode::Editor, &root)?;
        let mut editor = Editor::new(&session, &egui::Context::default())?;
        assert_eq!(editor.file, "docs/index.md");
        editor.source.push_str("\n\n새로 쓴 문장\n");
        assert!(editor.dirty());
        editor.save(&session)?;
        assert!(!editor.dirty());
        let sources = scratch.path().join("project.zip");
        let web = scratch.path().join("site.zip");
        session.export(&sources, false)?;
        session.export(&web, true)?;
        assert!(session.export(&web, true).is_err());
        let mut archive = zip::ZipArchive::new(fs::File::open(&web)?)?;
        let mut html = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("index.html")?, &mut html)?;
        assert!(html.contains("새로 쓴 문장"));
        let manual = scratch.path().join("docs");
        zip::ZipArchive::new(fs::File::open(&sources)?)?.extract(&manual)?;
        let reader = Session::open(Mode::Reader, &manual)?;
        assert_eq!(reader.initial["pages"].as_array().unwrap().len(), 1);
        assert!(fs::read_to_string(reader.output().join("index.html"))?.contains("새로 쓴 문장"));
        let file = root.join("docs/index.md");
        fs::write(&file, "# 다른 편집기에서 수정")?;
        editor.source.push_str("더 쓴 문장");
        assert!(editor.save(&session).is_err());
        assert_eq!(fs::read_to_string(file)?, "# 다른 편집기에서 수정");
        assert!(editor.dirty());
        Ok(())
    }
}
