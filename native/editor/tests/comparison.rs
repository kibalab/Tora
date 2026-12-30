use serde_json::{json, Value};
use std::{fs, path::Path};
use tora_editor_core::{request, request_memory, Files};

fn ask(files: &mut Files, q: Value) -> Value {
    request_memory(files, "Guide", false, &q, &|_, _| Ok(())).unwrap()
}
fn fail(files: &mut Files, q: Value) {
    let before = files.clone();
    assert!(request_memory(files, "Guide", false, &q, &|_, _| Ok(())).is_err());
    assert_eq!(&before, files);
}
fn data() -> Files {
    let mut files = Files::new();
    files.insert("tora.yml".into(),b"locale: en\nlocales: {en: {label: English}, ko: {label: Korean}, ja: {label: Japanese}}\n".to_vec());
    files.insert(
        "docs/index.md".into(),
        b"---\nid: setup\n---\n# Intro\n\n## View {#view}\n\nOpen menu.\n\nFinish.".to_vec(),
    );
    files.insert(
        "translations/ko/first.md".into(),
        "---\nid: setup\n---\n# 소개\n\n## 보기 {#view}\n\n메뉴 열기.\n\n완료."
            .as_bytes()
            .to_vec(),
    );
    files
}

#[test]
fn reviewed_sources_survive_reopening_and_only_changed_paragraphs_are_shown() {
    let mut files = data();
    let report = ask(&mut files, json!({"action":"translations"}));
    let row = &report["rows"][0];
    assert_eq!(row["id"], "setup");
    assert_eq!(row["cells"][1]["status"], "unreviewed");
    assert_eq!(row["cells"][2]["status"], "missing");
    let check =
        json!({"action":"review","lang":"ko","id":"setup","token":row["cells"][1]["token"]});
    ask(&mut files, check.clone());
    assert!(files.contains_key("translations/ko/first.md.tora-source"));
    let record = files
        .get_mut("translations/ko/first.md.tora-source")
        .unwrap();
    *record = std::str::from_utf8(record)
        .unwrap()
        .replace('\n', "\r\n")
        .into_bytes();
    let detail = json!({"action":"compare","lang":"ko","id":"setup"});
    assert_eq!(ask(&mut files, detail.clone())["status"], "current");
    fail(&mut files, check);
    files.insert(
        "docs/index.md".into(),
        b"---\nid: setup\n---\n# Intro\n\n## View {#view}\n\nClose menu.\n\nFinish.".to_vec(),
    );
    let state = ask(&mut files, detail);
    assert_eq!(state["status"], "stale");
    assert_eq!(
        state["changes"],
        json!([{"before":"Open menu.","after":"Close menu.","beforeLine":8,"afterLine":8}])
    );
    files
        .get_mut("translations/ko/first.md")
        .unwrap()
        .extend_from_slice(b"\n\nEdit.");
    fail(
        &mut files,
        json!({"action":"review","lang":"ko","id":"setup","token":state["token"]}),
    );
}

#[test]
fn contract_checks_include_outline_example_widget_nav_and_help() {
    let mut files = data();
    files.get_mut("tora.yml").unwrap().extend_from_slice(
        b"components:\n  inspector: {manifest: components/panel.yml, permissions: [source]}\n",
    );
    files.insert("docs/index.md".into(),b"---\nid: setup\nhelp: {docs.setup: view}\n---\n# Intro\n\n## View {#view}\n\n```cs\nint count=1;\n```\n\n:::inspector\nsource: '@shared/demo.json'\ncomponent: Widget\n:::\n\n![Figure](@shared/example.png)".to_vec());
    files.insert("translations/ko/first.md".into(),b"---\nid: setup\nhelp: {docs.setup: panel}\n---\n# Intro\n\n### View {#panel}\n\n```cs\nint count=2;\n```\n\n:::inspector\nsource: '@shared/demo.json'\ncomponent: Other\n:::\n\n![Figure](./local.png)".to_vec());
    files.insert(
        "docs/nav.yml".into(),
        b"- title: Dev\n  pages: [{title: Intro, pages: [setup]}]".to_vec(),
    );
    files.insert(
        "translations/ko/nav.yml".into(),
        b"- title: Demo\n  pages: [setup]".to_vec(),
    );
    let issues = ask(
        &mut files,
        json!({"action":"compare","lang":"ko","id":"setup"}),
    );
    assert_eq!(issues["status"], "stale");
    assert_eq!(
        issues["issues"],
        json!([
            "anchors",
            "outline",
            "code",
            "components",
            "help",
            "navigation",
            "images"
        ])
    );
}

#[test]
fn translation_review_tracks_linked_examples_and_permitted_component_data() {
    let mut files = data();
    files.get_mut("tora.yml").unwrap().extend_from_slice(
        b"components:\n  panel: {manifest: components/panel.yml, permissions: [source]}\n",
    );
    files.insert(
        "components/panel.yml".into(),
        b"version: 1\nneeds: [source]\n".to_vec(),
    );
    files.insert(
        "shared/snippets/Count.cs".into(),
        b"int count = 4;".to_vec(),
    );
    files.insert(
        "shared/setup.json".into(),
        br#"{"values":{"count":4}}"#.to_vec(),
    );
    for (path, title) in [
        ("docs/index.md", "Setup"),
        ("translations/ko/first.md", "설정"),
    ] {
        files.insert(path.into(),format!("---\nid: setup\n---\n# {title}\n\n:::snippet @shared/snippets/Count.cs\n\n:::diagram @shared/flow.mmd\n\n![Image](@shared/figure.png)\n\n:::panel\ntitle: {title}\nsource: '@shared/setup.json'\n:::\n").into_bytes());
    }
    let detail = json!({"action":"compare","lang":"ko","id":"setup"});
    for (path, changed) in [
        ("shared/snippets/Count.cs", "int count = 8;"),
        ("shared/flow.mmd", "flowchart LR\nA-->B"),
        ("shared/figure.png", "replaced"),
        ("shared/setup.json", r#"{"values":{"count":8}}"#),
    ] {
        let state = ask(&mut files, detail.clone());
        assert_eq!(state["issues"], json!([]));
        ask(
            &mut files,
            json!({"action":"review","lang":"ko","id":"setup","token":state["token"]}),
        );
        assert_eq!(ask(&mut files, detail.clone())["status"], "current");
        files.insert(path.into(), changed.as_bytes().to_vec());
        let stale = ask(&mut files, detail.clone());
        assert_eq!(stale["status"], "stale");
        assert_eq!(stale["changes"], json!([]));
    }
    files.insert("translations/ko/first.md".into(),b"---\nid: setup\n---\n# Setup\n\n:::snippet @shared/snippets/Other.cs\n\n:::diagram @shared/flow.mmd\n\n![Image](@shared/figure.png)\n\n:::panel\nsource: '@shared/setup.json'\n:::\n".to_vec());
    assert_eq!(ask(&mut files, detail)["issues"], json!(["code"]));
}

#[test]
fn edition_report_checks_add_remove_and_updates_in_either_direction() {
    let mut files = data();
    files
        .get_mut("tora.yml")
        .unwrap()
        .extend_from_slice(b"edition: v2\neditions: {v1: {label: First}, v2: {label: Second}}\n");
    files.insert(
        "editions/v1/docs/start.md".into(),
        b"---\nid: setup\n---\n# Intro\n\n## View {#view}\n\nOld menu.\n\nFinish.".to_vec(),
    );
    files.insert("editions/v1/docs/legacy.md".into(), b"# Legacy".to_vec());
    files.insert("docs/new.md".into(), b"# New".to_vec());
    let report = ask(
        &mut files,
        json!({"action":"translations","from":"v1","changes":true}),
    );
    let rows = &report["rows"];
    assert_eq!(rows[0]["status"], "removed");
    assert_eq!(rows[1]["status"], "added");
    assert_eq!(rows[2]["status"], "changed");
    assert_eq!(rows[2]["changes"][0]["before"], "Old menu.");
    assert_eq!(rows[2]["changes"][0]["after"], "Open menu.");
    let reverse = ask(
        &mut files,
        json!({"action":"compare","from":"v2","edition":"v1","id":"setup"}),
    );
    assert_eq!(reverse["changes"][0]["before"], "Open menu.");
    fail(
        &mut files,
        json!({"action":"review","from":"v1","lang":"ko","id":"setup"}),
    );
}

fn disk(root: &Path, q: Value) -> Value {
    request(root, &root.join("dist"), false, &q, &|_| Ok(())).unwrap()
}

#[test]
fn missing_locale_creation_is_exclusive_and_keeps_yaml_and_nested_sources() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("docs/topic")).unwrap();
    fs::write(root.join("docs/topic/index.md"), "# Hello").unwrap();
    let source = "\u{feff}locale: en # keep\r\ntitle: Help\r\n";
    fs::write(root.join("tora.yml"), source).unwrap();
    let query = json!({"action":"translations"});
    for language in ["ko", "ja"] {
        let report = disk(root, query.clone());
        disk(
            root,
            json!({"action":"locale-add","language":language,"version":report["version"]}),
        );
        let raw = fs::read_to_string(root.join("tora.yml")).unwrap();
        assert!(raw.starts_with(source));
        assert!(!raw.replace("\r\n", "").contains('\n'));
    }
    let cell = disk(
        root,
        json!({"action":"compare","id":"topic/index","lang":"ko"}),
    );
    let copy = json!({"action":"translate","id":"topic/index","lang":"ko","token":cell["token"]});
    let created = disk(root, copy.clone());
    assert_eq!(created["file"], "translations/ko/topic/index.md");
    assert_eq!(
        fs::read_to_string(root.join("translations/ko/topic/index.md")).unwrap(),
        "# Hello"
    );
    assert!(request(root, &root.join("dist"), false, &copy, &|_| Ok(())).is_err());
}

#[test]
fn no_untrusted_paths_and_no_overwriting_of_user_sidecars() {
    let mut files = data();
    fail(
        &mut files,
        json!({"action":"compare","id":"../index","lang":"ko"}),
    );
    fail(
        &mut files,
        json!({"action":"translate","id":"setup","lang":"../outside"}),
    );
    fail(
        &mut files,
        json!({"action":"locale-add","language":"../../etc"}),
    );
    files.insert(
        "translations/ko/first.md.tora-source".into(),
        b"Unrelated file".to_vec(),
    );
    fail(
        &mut files,
        json!({"action":"review","id":"setup","lang":"ko"}),
    );
}
