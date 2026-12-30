//! Repeatable CPU-side frame timings. This includes egui layout, painting and
//! tessellation, excluding presentation, VSync and the GPU. Fixtures stay local.
use super::*;
use egui::{pos2, vec2, Event, Key, Modifiers, MouseWheelUnit, PointerButton, RawInput};

struct Run {
    ctx: egui::Context,
    ws: Workspace,
    sidebar: bool,
    time: f64,
}

impl Run {
    fn new(mode: Mode, path: &Path) -> Result<Self> {
        let ctx = egui::Context::default();
        setup(&ctx);
        let session = Session::open(mode, path)?;
        let ws = Workspace::new(mode, path.to_owned(), session, &ctx)?;
        Ok(Self {
            ctx,
            ws,
            sidebar: true,
            time: 0.,
        })
    }
    fn frame(&mut self, events: Vec<Event>) -> Duration {
        self.time += 1. / 60.;
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), vec2(1290., 838.))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let begin = Instant::now();
        let out = self.ctx.run(input, |ctx| {
            let mut error = String::new();
            self.ws.view(ctx, &mut self.sidebar, &mut error).unwrap();
            assert!(error.is_empty(), "{error}");
        });
        let mesh = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        assert!(!mesh.is_empty());
        begin.elapsed()
    }
    fn scroll(&mut self, label: &str, x: f32) {
        for _ in 0..10 {
            self.frame(vec![]);
        }
        measure(label, 100, |_| {
            self.frame(vec![
                Event::PointerMoved(pos2(x, 472.)),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., -24.),
                    modifiers: Modifiers::NONE,
                },
            ])
        });
    }
}

fn measure(name: &str, count: usize, mut run: impl FnMut(usize) -> Duration) {
    let mut times: Vec<_> = (0..count).map(|i| run(i).as_secs_f64() * 1000.).collect();
    times.sort_by(f64::total_cmp);
    let over = times.iter().filter(|&&ms| ms > 1000. / 60.).count();
    println!(
        "PERF {name} n={count} median={:.3}ms p95={:.3}ms max={:.3}ms over16ms={over}",
        times[count / 2],
        times[(count * 95).div_ceil(100) - 1],
        times[count - 1]
    );
}

#[test]
#[ignore = "timing run"]
fn measure_interaction_costs() -> Result<()> {
    let guide = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let mut reader = Run::new(Mode::Reader, &guide)?;
    reader.scroll("guide-reader", 650.);
    let next = reader
        .ws
        .pages
        .iter()
        .position(|p| p.url == "apps/index.html")
        .unwrap();
    measure("guide-roundtrip", 40, |i| {
        let start = Instant::now();
        let target = if i % 2 == 0 { next } else { 0 };
        reader
            .ws
            .navigate(&reader.ctx, target, reader::Visit::Link(None));
        let mut busy = start.elapsed();
        let mut paint = reader.frame(vec![]);
        while reader.ws.selected != target {
            assert!(start.elapsed() < Duration::from_secs(5));
            busy += paint;
            thread::sleep(Duration::from_millis(1));
            paint = reader.frame(vec![]);
        }
        if i == 0 {
            println!(
                "cold page latency={:?} ui={:?}",
                start.elapsed(),
                busy + paint
            );
        }
        busy + paint
    });
    drop(reader);
    let scratch = crate::test_folder()?;
    let root = scratch.path();
    create(root, "blank", "테스트", "ko")?;
    let file = root.join("docs/index.md");
    let mut page = "# 테스트\n\n문서 편집 성능을 측정합니다.\n\n".to_owned();
    for i in 0..120 {
        page.push_str(&format!("## Section {i}\n\n항목 **본문** [링크](#section-{i}) 문서 `code` 일반 텍스트와 짧은 예문입니다.\n\n- item {i}a\n- item {i}b\n\n```sh\necho {i}\n```\n\n"));
    }
    fs::write(&file, &page)?;
    for i in 0..60 {
        fs::write(
            root.join(format!("docs/demo-{i}.md")),
            format!(
                "# Demo {i}\n\n{}",
                page.lines()
                    .take(4)
                    .collect::<Vec<_>>()
                    .join("\n")
                    .replace("# 테스트", "테스트")
                    .repeat(12)
            ),
        )?;
    }
    let mut r = Run::new(Mode::Reader, root)?;
    assert_eq!(r.ws.pages.len(), 61);
    assert_eq!(r.ws.article.as_ref().unwrap().headings().len(), 120);
    r.scroll("long-reader", 670.);
    r.frame(vec![Event::Key {
        key: Key::K,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    }]);
    r.frame(vec![Event::Text("미등록".into())]);
    assert_eq!(r.ws.query, "미등록");
    measure("search-open", 80, |_| r.frame(vec![]));
    drop(r);
    let mut e = Run::new(Mode::Editor, root)?;
    for _ in 0..500 {
        e.frame(vec![]);
        if e.ws.ready() {
            break;
        }
        thread::sleep(Duration::from_millis(8));
    }
    assert!(e.ws.ready());
    e.ws.editor.as_mut().unwrap().layout = 3;
    e.scroll("live-scroll", 665.);
    e.ws.editor.as_mut().unwrap().layout = 1;
    for _ in 0..10 {
        e.frame(vec![]);
    }
    let pos = pos2(375., 204.);
    for pressed in [true, false] {
        e.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    measure("source-input", 40, |_| {
        e.frame(vec![Event::Text("가".into())])
    });
    e.ws.editor.as_mut().unwrap().save(&e.ws.session)?;
    assert_eq!(
        fs::read_to_string(&file)?.matches('가').count(),
        page.matches('가').count() + 40
    );
    Ok(())
}
