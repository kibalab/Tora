//! At most one write per editor. The same versioned, atomic save is used for
//! idle writes and explicit saves. Preview work has its own shorter deadline.
use super::*;

const IDLE: Duration = Duration::from_millis(750);

#[derive(Default)]
pub(super) struct Autosave {
    due: Option<Instant>,
    writing: Option<Background<Snapshot>>,
    composing: Option<Id>,
    pub(super) failed: bool,
}

// A receipt must describe exactly what was written, even if the user typed
// or undid an edit while the compiler was holding the session lock.
struct Snapshot {
    document: u64,
    file: String,
    project: String,
    text: String,
    version: Value,
}

impl Snapshot {
    fn write(mut self, session_engine: &Mutex<Engine>) -> Result<Self> {
        let mut reply = session_engine
            .lock()
            .map_err(|_| "편집기가 닫혔습니다.")?
            .request(
                &json!({"action":"save","project":self.project,"file":self.file,
                "text":self.text,"version":self.version}),
            )?;
        if reply["file"] != self.file || !reply["version"].is_string() {
            return fail("저장 결과를 확인하지 못했습니다.");
        }
        self.version = reply["version"].take();
        Ok(self)
    }
}

impl Editor {
    pub(in crate::window) fn dirty(&self) -> bool {
        self.saving() || self.source != self.saved
    }

    pub(in crate::window) fn saving(&self) -> bool {
        self.autosave.writing.is_some()
    }

    pub(in crate::window) fn save_status(&self) -> &'static str {
        if self.detached() {
            "연결 해제됨"
        } else if self.saving() {
            "저장 중…"
        } else if self.autosave.failed {
            "저장 실패"
        } else if !self.conflict.is_empty() {
            "외부 변경"
        } else if self.dirty() {
            "자동 저장 대기"
        } else {
            "저장됨"
        }
    }

    pub(super) fn schedule_save(&mut self) {
        self.autosave.due = self.dirty().then(|| Instant::now() + IDLE);
        if self.autosave.failed && !self.dirty() {
            self.autosave.failed = false;
            self.conflict.clear();
        }
    }

    fn snapshot(&mut self) -> Snapshot {
        // A read started before this write cannot decide whether the document
        // has changed on disk. A subsequent poll will see the new version.
        self.checking = None;
        self.next_check = None;
        self.autosave.due = None;
        Snapshot {
            document: self.document,
            project: self.project.clone(),
            file: self.file.clone(),
            text: self.source.clone(),
            version: self.version.clone(),
        }
    }

    fn acknowledge(&mut self, result: std::result::Result<Snapshot, String>) -> Result<()> {
        match result {
            Ok(saved) => {
                if saved.document != self.document {
                    return fail("저장 중에 문서가 바뀌었습니다.");
                }
                self.saved = saved.text;
                self.version = saved.version;
                self.conflict.clear();
                self.autosave.failed = false;
                if self.source == self.saved {
                    self.autosave.due = None;
                }
                Ok(())
            }
            Err(msg) => {
                // No recurring retry timer. Keep the draft and error visible
                // until the next edit, an explicit retry or a confirmed reload.
                self.autosave.failed = true;
                self.conflict = format!("저장하지 못했습니다. {msg}");
                Err(msg.into())
            }
        }
    }

    pub(super) fn autosave_tick(&mut self, s: &Session, ctx: &egui::Context) {
        if let Some(result) = poll(&mut self.autosave.writing) {
            let _ = self.acknowledge(result);
        }
        // egui includes the IME candidate in the editing buffer. Wait for
        // composition to finish before publishing a transient Korean syllable.
        let focus = ctx.memory(|m| m.focused());
        if self.autosave.composing != focus {
            self.autosave.composing = None;
        }
        ctx.input(|i| {
            for event in &i.events {
                if let egui::Event::Ime(ime) = event {
                    self.autosave.composing = match ime {
                        egui::ImeEvent::Preedit(text) if !text.is_empty() => focus,
                        _ => None,
                    };
                    if self.autosave.due.is_some() {
                        self.autosave.due = Some(Instant::now() + IDLE);
                    }
                }
            }
        });
        let Some(due) = self.autosave.due else { return };
        if self.saving() || self.detached() || self.autosave.composing.is_some() {
            return;
        }
        let wait = due.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
        } else if self.source != self.saved {
            let snapshot = self.snapshot();
            let session_engine = s.engine.clone();
            self.autosave.writing = Some(background(ctx, move || snapshot.write(&session_engine)));
        } else {
            self.autosave.due = None;
        }
    }

    // Manual saves, export and navigation are synchronization points. Join
    // the outstanding write first, then flush newer text with its returned
    // version. A slow write keeps ownership of this document until it finishes.
    pub(in crate::window) fn save(&mut self, s: &Session) -> Result<()> {
        if let Some(rx) = &self.autosave.writing {
            let result = match rx.recv_timeout(Duration::from_secs(3)) {
                Ok(result) => result,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    return fail("저장 중입니다. 잠시 후 다시 시도하세요.")
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => Err("저장이 중단됐습니다.".into()),
            };
            self.autosave.writing = None;
            self.acknowledge(result)?;
        }
        if self.source != self.saved {
            let result = self.snapshot().write(&s.engine).map_err(|e| e.to_string());
            self.acknowledge(result)?;
        }
        Ok(())
    }

    pub(in crate::window) fn can_leave(&mut self, s: &Session) -> bool {
        match self.save(s) {
            Ok(()) => true,
            Err(_) if self.saving() => false,
            Err(e) => confirm(&format!(
                "변경 내용을 저장하지 못했습니다.\n{e}\n\n저장하지 않은 변경 내용을 버리고 계속할까요?"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(editor: &mut Editor, source: &str) {
        editor.source = source.to_owned();
        editor.changed(false);
    }

    #[test]
    fn typing_delays_the_write_and_undo_cancels_it() {
        let mut editor = Editor::default();
        editor.load(json!({"file":"docs/index.md","text":"가","version":"v1"}));
        assert!(!editor.dirty());
        assert!(editor.autosave.due.is_none());
        change(&mut editor, "가나");
        assert_eq!(editor.save_status(), "자동 저장 대기");
        editor.autosave.due = Some(Instant::now());
        let start = Instant::now();
        change(&mut editor, "가나다");
        assert!(editor.autosave.due.unwrap() >= start + IDLE);
        change(&mut editor, "가");
        assert!(editor.autosave.due.is_none());
        assert_eq!(editor.save_status(), "저장됨");
    }

    #[test]
    fn undo_during_write_is_a_new_change_and_a_late_receipt_cannot_mark_another_file_saved() {
        let mut editor = Editor::default();
        editor.load(json!({"file":"docs/index.md","text":"before","version":"v1"}));
        change(&mut editor, "pending");
        let mut sent = editor.snapshot();
        let (_tx, rx) = mpsc::channel();
        editor.autosave.writing = Some(rx);
        change(&mut editor, "before");
        assert!(editor.dirty() && editor.autosave.due.is_some());
        editor.autosave.writing = None;
        sent.version = json!("v2");
        editor.acknowledge(Ok(sent)).unwrap();
        assert_eq!(editor.source, "before");
        assert_eq!(editor.saved, "pending");
        assert_eq!(editor.version, "v2");
        assert!(editor.dirty() && editor.autosave.due.is_some());
        let stale = editor.snapshot();
        editor.load(json!({"file":"docs/other.md","text":"other","version":"v3"}));
        assert!(editor.acknowledge(Ok(stale)).is_err());
        assert_eq!(editor.saved, "other");
        assert_eq!(editor.version, "v3");
    }

    fn project() -> Result<(TempDir, Session, Editor, egui::Context)> {
        let dir = crate::test_folder()?;
        let root = dir.path();
        create(root, "blank", "자동 저장", "ko")?;
        fs::write(root.join("docs/index.md"), "\u{feff}# 시작\r\n")?;
        fs::write(root.join("docs/next.md"), "# 다음\n")?;
        let s = Session::open(Mode::Editor, root)?;
        let ctx = egui::Context::default();
        let editor = Editor::new(&s, &ctx)?;
        Ok((dir, s, editor, ctx))
    }

    fn wait_for_receipt(editor: &mut Editor, s: &Session, ctx: &egui::Context) {
        let until = Instant::now() + Duration::from_secs(5);
        while editor.saving() {
            assert!(Instant::now() < until, "saved response timed out");
            editor.autosave_tick(s, ctx);
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn idle_write_preserves_utf8_bom_crlf_and_navigation_flushes_the_latest_snapshot() -> Result<()>
    {
        let (dir, s, mut editor, ctx) = project()?;
        let file = dir.path().join("docs/index.md");
        change(&mut editor, "# 첫 저장 🌱\n");
        editor.autosave_tick(&s, &ctx);
        assert!(!editor.saving());
        assert_eq!(fs::read_to_string(&file)?, "\u{feff}# 시작\r\n");
        thread::sleep(IDLE);
        editor.autosave_tick(&s, &ctx);
        assert!(editor.saving());
        wait_for_receipt(&mut editor, &s, &ctx);
        assert_eq!(fs::read_to_string(&file)?, "\u{feff}# 첫 저장 🌱\r\n");
        assert!(!editor.dirty());

        // Simulate an expensive preview owning the session lock. The paint thread
        // must still accept text while an older snapshot waits in the queue.
        let lock = s.engine.lock().unwrap();
        change(&mut editor, "# 중간\n");
        editor.autosave.due = Some(Instant::now());
        editor.autosave_tick(&s, &ctx);
        assert_eq!(editor.save_status(), "저장 중…");
        change(&mut editor, "# 마지막 입력\n");
        drop(lock);
        assert!(editor.read(&s, "docs/next.md")?);
        assert_eq!(fs::read_to_string(&file)?, "\u{feff}# 마지막 입력\r\n");
        assert_eq!(editor.source, "# 다음\n");
        assert!(!editor.dirty());
        change(&mut editor, "# 닫기 직전\n");
        assert!(editor.can_leave(&s));
        assert_eq!(
            fs::read_to_string(dir.path().join("docs/next.md"))?,
            "# 닫기 직전\n"
        );
        Ok(())
    }

    #[test]
    fn external_write_survives_failed_autosave_and_draft_can_be_retried() -> Result<()> {
        let (dir, s, mut editor, ctx) = project()?;
        let file = dir.path().join("docs/index.md");
        let original = fs::read(&file)?;
        change(&mut editor, "# 내 초안\n");
        fs::write(&file, "# 외부 변경\n")?;
        editor.autosave.due = Some(Instant::now());
        editor.autosave_tick(&s, &ctx);
        wait_for_receipt(&mut editor, &s, &ctx);
        assert_eq!(editor.save_status(), "저장 실패");
        assert_eq!(editor.source, "# 내 초안\n");
        assert!(!editor.conflict.is_empty() && editor.dirty());
        editor.autosave_tick(&s, &ctx);
        assert!(editor.autosave.due.is_none() && !editor.saving());
        assert!(editor.save(&s).is_err());
        assert_eq!(fs::read_to_string(&file)?, "# 외부 변경\n");
        fs::write(&file, original)?;
        editor.save(&s)?;
        assert_eq!(fs::read_to_string(&file)?, "\u{feff}# 내 초안\r\n");
        assert!(editor.conflict.is_empty() && !editor.dirty());
        Ok(())
    }

    #[test]
    fn ime_candidate_is_not_saved_and_ctrl_s_flushes_the_commit_before_idle() -> Result<()> {
        use egui::{Event, ImeEvent, RawInput};
        let (dir, s, mut editor, ctx) = project()?;
        let file = dir.path().join("docs/index.md");
        let frame = |editor: &mut Editor, events: Vec<Event>| {
            let input = RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                ctx.memory_mut(|m| m.request_focus(editor.source_id()));
                editor.autosave_tick(&s, ctx);
            });
        };
        change(&mut editor, "# ㅎ\n");
        frame(
            &mut editor,
            vec![Event::Ime(ImeEvent::Preedit("ㅎ".into()))],
        );
        editor.autosave.due = Some(Instant::now());
        frame(&mut editor, vec![]);
        assert!(!editor.saving());
        assert_eq!(fs::read_to_string(&file)?, "\u{feff}# 시작\r\n");
        frame(&mut editor, vec![Event::Ime(ImeEvent::Commit("한".into()))]);
        change(&mut editor, "# 한\n");
        assert!(editor.autosave.composing.is_none());
        assert!(editor.autosave.due.unwrap() > Instant::now());
        let input = RawInput {
            modifiers: Modifiers::COMMAND,
            events: vec![Event::Key {
                key: Key::S,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            let mut error = String::new();
            editor.tick(&s, ctx, &mut error).unwrap();
            assert!(error.is_empty());
        });
        assert!(!editor.dirty());
        assert_eq!(fs::read_to_string(file)?, "\u{feff}# 한\r\n");
        Ok(())
    }
}
