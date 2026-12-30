use super::*;
use egui::{Event, ImeEvent, PointerButton, RawInput};

fn key(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        })
        .to_vec()
}

#[test]
fn rendered_block_click_ime_undo_and_save() -> Result<()> {
    let root = crate::test_folder()?;
    create(root.path(), "blank", "테스트", "ko")?;
    let file = root.path().join("docs/index.md");
    let src = "---\nid: foo\n---\n\n# 제목\n\n본문 🌿\n\n````md\n# code\n\n```\n````\n";
    fs::write(&file, src)?;
    let session = Session::open(Mode::Editor, root.path())?;
    let ctx = egui::Context::default();
    setup(&ctx);
    let mut editor = Editor::new(&session, &ctx)?;
    editor.layout = 3;
    let info=session.request(json!({"action":"preview","file":editor.file,"project":editor.project,"text":editor.source}))?;
    editor.live.accept(&editor.source, &info);
    editor.draft = info;
    let frame = |edit: &mut Editor, events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(940., 800.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .show(ctx, |ui| edit.live_ui(ui, &session, ui.max_rect()).unwrap());
        });
    };
    for _ in 0..3 {
        frame(&mut editor, vec![]);
    }
    assert_eq!(
        editor
            .live
            .blocks
            .iter()
            .map(|b| b.tag.as_str())
            .collect::<Vec<_>>(),
        ["yaml", "h1", "p", "pre"]
    );
    assert!(editor.live.blocks[2].article.is_some());
    let pos = pos2(136., 102.);
    for pressed in [true, false] {
        frame(
            &mut editor,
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
    frame(&mut editor, vec![]);
    assert_eq!(editor.live.active.as_ref().map(|a| a.index), Some(1));
    frame(&mut editor, key(Key::A, Modifiers::COMMAND));
    for text in ["새", " ", "제목"] {
        frame(&mut editor, vec![Event::Text(text.into())]);
    }
    assert_eq!(editor.source, src.replacen("제목", "새 제목", 1));
    frame(&mut editor, key(Key::Z, Modifiers::COMMAND));
    assert_eq!(editor.source, src);
    frame(&mut editor, key(Key::Y, Modifiers::COMMAND));
    let edited = src.replacen("제목", "새 제목", 1);
    assert_eq!(editor.source, edited);
    frame(&mut editor, key(Key::Tab, Modifiers::NONE));
    frame(&mut editor, vec![]);
    assert_eq!(editor.live.active.as_ref().unwrap().index, 2);
    frame(&mut editor, key(Key::A, Modifiers::COMMAND));
    frame(&mut editor, key(Key::B, Modifiers::COMMAND));
    frame(&mut editor, vec![]);
    assert_eq!(editor.source, edited.replace("본문 🌿", "**본문 🌿**"));
    frame(&mut editor, key(Key::Z, Modifiers::COMMAND));
    frame(&mut editor, vec![]);
    assert_eq!(editor.source, edited);
    frame(&mut editor, key(Key::A, Modifiers::COMMAND));
    frame(
        &mut editor,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("ㅎ".into())),
        ],
    );
    frame(
        &mut editor,
        vec![Event::Ime(ImeEvent::Commit("한글 🌱".into()))],
    );
    let edited = edited.replacen("본문 🌿", "한글 🌱", 1);
    assert_eq!(editor.source, edited);
    frame(&mut editor, key(Key::Enter, Modifiers::NONE));
    frame(&mut editor, vec![]);
    frame(&mut editor, vec![Event::Text("새 문단".into())]);
    let edited = edited.replace("한글 🌱", "한글 🌱\n\n새 문단");
    assert_eq!(editor.source, edited);
    frame(&mut editor, key(Key::Escape, Modifiers::NONE));
    assert!(editor.live.active.is_none());
    frame(&mut editor, key(Key::F2, Modifiers::NONE));
    frame(&mut editor, vec![]);
    assert!(editor.live.active.is_some());
    let margin = pos2(50., 390.);
    for pressed in [true, false] {
        frame(
            &mut editor,
            vec![
                Event::PointerMoved(margin),
                Event::PointerButton {
                    pos: margin,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    assert!(editor.live.active.is_none());
    editor.save(&session)?;
    assert_eq!(fs::read_to_string(file)?, edited);
    Ok(())
}
