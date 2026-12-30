#![cfg(not(target_arch = "wasm32"))]
use serde_json::{json, Value};
use std::{fs, path::Path};
use tora_core::config;
use tora_editor_core::{
    create, preview_memory, preview_source, request, request_memory, starter, starter_for_import,
    templates, Files, Result,
};

fn put(root: &Path, name: &str, data: impl AsRef<[u8]>) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}
fn api(root: &Path, q: Value) -> Result<Value> {
    request(root, &root.join("result"), false, &q, &|_| Ok(()))
}
fn browser(files: &mut Files, q: Value) -> Result<Value> {
    request_memory(files, "guide", false, &q, &|_, _| Ok(()))
}
fn guide() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "docs/index.md", "# 우리 위키");
    put(dir.path(), "docs/guide.md", "# 길잡이");
    put(dir.path(), "plugins/chat/docs/index.md", "# 채팅");
    dir
}
fn settings(files: &Files) -> Value {
    config(std::str::from_utf8(&files["tora.yml"]).unwrap()).unwrap()
}

#[test]
fn create_with_existing_metadata_only_adds_wiki_sources() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    put(root, ".git/HEAD", "ref: refs/heads/main\n");
    create(root, "blank", "Wiki", "en").unwrap();
    assert_eq!(fs::read_dir(root).unwrap().count(), 3);
    assert!(root.join("tora.yml").is_file());
    assert!(root.join("docs/index.md").is_file());
    assert_eq!(
        fs::read_to_string(root.join(".git/HEAD")).unwrap(),
        "ref: refs/heads/main\n"
    );
}

#[test]
fn create_and_edit_preserve_existing_project_files() {
    for metadata in [".git/HEAD", ".git"] {
        let checkout = tempfile::tempdir().unwrap();
        let root = checkout.path();
        let files = [
            (metadata, "existing metadata"),
            (".config/build.yml", "name: Build"),
            (".editorconfig", "root = true"),
            ("README.md", "# Project"),
            ("src/main.rs", "fn main() {}"),
        ];
        for (path, text) in files {
            put(root, path, text);
        }
        create(root, "blank", "위키", "ko").unwrap();
        let file = api(root, json!({"action":"read","file":"docs/index.md"})).unwrap();
        api(
            root,
            json!({"action":"save","file":"docs/index.md","version":file["version"],"text":"# 수정한 위키\n"}),
        )
        .unwrap();
        assert!(root.join("tora.yml").is_file());
        assert_eq!(
            fs::read_to_string(root.join("docs/index.md")).unwrap(),
            "# 수정한 위키\n"
        );
        for (path, text) in files {
            assert_eq!(fs::read_to_string(root.join(path)).unwrap(), text);
        }
    }
}

#[test]
fn create_rejects_reserved_directories_and_existing_tora_paths() {
    for (existing, absent) in [("docs/page.md", "tora.yml"), ("tora.yml", "docs")] {
        let checkout = tempfile::tempdir().unwrap();
        let root = checkout.path();
        put(root, ".git/objects/keep", "keep");
        put(root, existing, "original");
        assert_eq!(create(root, "blank", "Wiki", "en").unwrap_err().status, 409);
        assert_eq!(fs::read_to_string(root.join(existing)).unwrap(), "original");
        assert!(!root.join(absent).exists());
        let objects = root.join(".git/objects");
        assert!(create(&objects, "blank", "Wiki", "en").is_err());
        assert_eq!(fs::read_dir(objects).unwrap().count(), 1);
    }
}

#[cfg(unix)]
#[test]
fn create_rejects_linked_project_and_linked_docs() {
    use std::os::unix::fs::symlink;
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), root.join("docs")).unwrap();
    assert!(create(root, "blank", "Wiki", "en").is_err());
    assert!(create(&root.join("docs"), "blank", "Wiki", "en").is_err());
    assert!(!root.join("tora.yml").exists());
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn local_and_hosted_templates_use_the_same_text_and_settings() {
    assert_eq!(templates().as_object().unwrap().len(), 7);
    for (template, axes) in [
        ("blank", vec![]),
        ("plain", vec![]),
        ("desktop", vec!["os", "cpu"]),
        ("web", vec!["audience"]),
        ("game", vec!["audience"]),
        ("sdk", vec!["example"]),
        ("interactive", vec![]),
    ] {
        for locale in ["ko", "en-US", "ja"] {
            let dir = tempfile::tempdir().unwrap();
            let title = "작업 공간: [beta](file) #1";
            let files = starter(template, title, locale).unwrap();
            let c = settings(&files);
            assert_eq!(c["title"], title);
            assert_eq!(c["locale"], locale);
            assert_eq!(
                c["axes"].as_object().unwrap().keys().collect::<Vec<_>>(),
                axes
            );
            assert_eq!(
                files.len(),
                if matches!(template, "web" | "interactive") {
                    3
                } else {
                    2
                }
            );
            if template == "interactive" {
                assert_eq!(
                    c["components"]["frame-inspector"]["permissions"],
                    json!(["compute", "tutorial"])
                );
                let output = tora_core::compile(
                    &files,
                    &tora_core::Options {
                        help: true,
                        ..Default::default()
                    },
                )
                .unwrap();
                let html = std::str::from_utf8(&output.files["index.html"]).unwrap();
                let label = match locale {
                    "ko" => "샘플 수",
                    "ja" => "サンプル数",
                    _ => "Sample count",
                };
                assert!(html.contains("data-tora-panel=") && html.contains(label));
                assert!(!output.files.contains_key("components/frame-inspector.yml"));
            }
            if template == "blank" {
                assert_eq!(
                    files["docs/index.md"],
                    "# 작업 공간: \\[beta\\](file) \\#1\n".as_bytes()
                );
            }
            create(dir.path(), template, title, locale).unwrap();
            for (path, bytes) in &files {
                assert_eq!(fs::read(dir.path().join(path)).unwrap(), *bytes);
            }
            assert!(create(dir.path(), template, title, locale).is_err());
        }
    }
    for (id, title, locale) in [
        ("other", "T", "ko"),
        ("plain", "T", "bad_code"),
        ("game", "\n", "ko"),
        ("web", "A\nB", "en"),
    ] {
        assert!(starter(id, title, locale).is_err());
    }
    let sdk = starter_for_import("sdk", "SDK", "en").unwrap();
    assert_eq!(sdk.len(), 1);
    assert_eq!(
        settings(&sdk)["axes"]["tool"]["dependsOn"],
        json!(["example"])
    );
}

#[test]
fn interactive_template_never_replaces_an_existing_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = "components/frame-inspector.yml";
    put(root, file, "original");
    assert!(create(root, "interactive", "Demo", "en").is_err());
    assert_eq!(fs::read_to_string(root.join(file)).unwrap(), "original");
    assert!(!root.join("tora.yml").exists());
    assert!(!root.join("docs").exists());
}

#[test]
fn document_operations_obey_language_and_edition_roots() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root,"tora.yml","locale: ko\nlocales:\n  ko: {label: Korean}\n  en: {label: English}\nedition: v2\neditions:\n  v2: {label: Current}\n  v1: {label: Previous}\n");
    for file in [
        "docs/index.md",
        "docs/.private/hidden.md",
        "docs/sub/page.mdx",
        "outside/other.md",
        "editions/v1/docs/one.md",
        "translations/en/index.md",
        "docs/A guide.md",
    ] {
        put(root, file, "\u{FEFF}# Before\r\n");
    }
    let q = json!({"action":"list"});
    let index = api(root, q.clone()).unwrap();
    assert_eq!(
        index["files"],
        json!([
            "docs/A guide.md",
            "docs/index.md",
            "editions/v1/docs/one.md",
            "translations/en/index.md"
        ])
    );
    let mdx = request(root, &root.join("result"), true, &q, &|_| Ok(())).unwrap();
    assert_eq!(mdx["files"][2], "docs/sub/page.mdx");
    for file in [
        "docs/../outside/other.md",
        "docs\\..\\outside\\other.md",
        "docs/.private/hidden.md",
        "docs/config.json",
        "docs/sub/page.mdx",
        "docs/COM1.md",
        "outside/other.md",
        "docs/file:stream.md",
        "translations/en/../en/index.md",
        "docs/Bad name.md",
    ] {
        assert!(
            api(
                root,
                json!({"action":"create","file":file,"text":"# Unsafe"})
            )
            .is_err(),
            "{file}"
        );
    }
    let q = json!({"action":"read","file":"docs/index.md"});
    let before = api(root, q.clone()).unwrap();
    assert_eq!(before["text"], "# Before\n");
    let save = json!({"action":"save","file":"docs/index.md","version":before["version"],"text":"# After\n"});
    let saved = api(root, save.clone()).unwrap();
    assert_eq!(saved["version"], api(root, q).unwrap()["version"]);
    assert_eq!(
        fs::read_to_string(root.join("docs/index.md")).unwrap(),
        "\u{FEFF}# After\r\n"
    );
    assert_eq!(api(root, save).unwrap_err().status, 409);
    assert_eq!(
        api(
            root,
            json!({"action":"create","file":"docs/index.md","text":"bad"})
        )
        .unwrap_err()
        .status,
        409
    );
    api(
        root,
        json!({"action":"create","file":"docs/sub/새글.md","text":"# 새 글"}),
    )
    .unwrap();
    assert_eq!(fs::read_dir(root.join("docs/sub")).unwrap().count(), 2);
    assert_eq!(
        api(
            root,
            json!({"action":"create","file":"docs/h.md","text":"x".repeat(1048577)})
        )
        .unwrap_err()
        .status,
        400
    );
}

#[test]
fn hidden_links_hardlinks_and_oversize_settings_are_not_editable() {
    let dir = guide();
    let root = dir.path();
    for field in ["tora.yml", "docs/index.md"] {
        put(root, field, "title: Home");
        let alias = root.join("alias");
        fs::hard_link(root.join(field), &alias).unwrap();
        let q = if field == "tora.yml" {
            json!({"action":"projects"})
        } else {
            json!({"action":"read","file":field})
        };
        assert_eq!(api(root, q).unwrap_err().status, 400);
        assert_eq!(fs::read_to_string(&alias).unwrap(), "title: Home");
        fs::remove_file(alias).unwrap();
    }
    let q = json!({"action":"projects"});
    put(root, "tora.yml", vec![255, 0]);
    assert_eq!(api(root, q.clone()).unwrap_err().status, 400);
    put(root, "tora.yml", "x".repeat(1048577));
    assert_eq!(api(root, q).unwrap_err().status, 413);
}

#[test]
fn workspace_selection_and_non_destructive_project_removal() {
    let dir = guide();
    let root = dir.path();
    let mut files = Files::from([
        ("docs/index.md".into(), "# 우리 위키".as_bytes().to_vec()),
        ("docs/guide.md".into(), "# 길잡이".as_bytes().to_vec()),
        (
            "plugins/chat/docs/index.md".into(),
            "# 채팅".as_bytes().to_vec(),
        ),
    ]);
    let mut both = |q: Value| {
        let disk = api(root, q.clone());
        let mem = browser(&mut files, q.clone());
        match (&disk, &mem) {
            (Ok(a), Ok(b)) => assert_eq!(a, b, "{q}"),
            (Err(a), Err(b)) => assert_eq!(a.status, b.status, "{q}"),
            _ => panic!("{q}: {disk:?} {mem:?}"),
        }
        disk
    };
    let path = "plugins/chat";
    let first = both(json!({"action":"projects"})).unwrap();
    assert_eq!(first["candidates"], json!([{"path":path,"label":"채팅"}]));
    assert_eq!(first["version"], "absent");
    assert_eq!(first["items"][0]["label"], "우리 위키");
    assert_eq!(first["templates"][0]["value"], "blank");
    assert_eq!(
        both(json!({"action":"projects","discover":false})).unwrap()["candidates"],
        json!([])
    );
    for action in ["list", "read", "save", "create"] {
        assert_eq!(
            both(json!({"action":action,"project":path,"file":"docs/index.md"}))
                .unwrap_err()
                .status,
            404
        );
    }
    let attach = json!({"action":"project","op":"attach","version":first["version"],"path":path});
    let state = both(attach.clone()).unwrap();
    assert_eq!(state["items"][1]["slug"], "chat");
    assert_eq!(both(attach).unwrap_err().status, 409);
    let selected = json!({"action":"read","project":path,"file":"docs/index.md"});
    assert_eq!(
        both(json!({"action":"list","project":path})).unwrap()["files"],
        json!(["docs/index.md"])
    );
    let old = both(selected.clone()).unwrap();
    let text = "# 실시간 대화";
    both(json!({"action":"save","file":"docs/index.md","project":path,"text":text,"version":old["version"]})).unwrap();
    both(json!({"action":"create","file":"docs/faq.md","project":path,"text":"# FAQ"})).unwrap();
    let end =
        both(json!({"action":"project","op":"remove","path":path,"version":state["version"]}))
            .unwrap();
    assert_eq!(end["items"].as_array().unwrap().len(), 1);
    assert_eq!(end["candidates"][0]["path"], path);
    assert_eq!(both(selected).unwrap_err().status, 404);
    assert_eq!(
        fs::read_to_string(root.join("plugins/chat/docs/index.md")).unwrap(),
        text
    );
    assert_eq!(
        fs::read_to_string(root.join("plugins/chat/docs/faq.md")).unwrap(),
        "# FAQ"
    );
    assert_eq!(files["plugins/chat/docs/index.md"], text.as_bytes());
    assert!(!root.join("docs/faq.md").exists());
}
#[test]
fn preview_paths_require_registered_sources_and_never_write() {
    let dir = guide();
    let root = dir.path();
    let file = "docs/index.md";
    let mut files = Files::from([(file.into(), "# 우리 위키".as_bytes().to_vec())]);
    let mut q = json!({"action":"preview","project":"plugins/chat","file":file,"text":"# Draft"});
    assert_eq!(preview_source(root, false, &q).unwrap_err().status, 404);
    assert_eq!(preview_memory(&files, false, &q).unwrap_err().status, 404);
    q["project"] = json!("");
    let (folder, source) = preview_source(root, false, &q).unwrap();
    assert_eq!(folder, root);
    assert_eq!(source, root.join(file));
    assert_eq!(
        preview_memory(&files, false, &q).unwrap(),
        (String::new(), file.to_owned())
    );
    assert_eq!(
        browser(&mut files, json!({"action":"read","file":file})).unwrap()["text"],
        "# 우리 위키"
    );
    assert_eq!(fs::read_to_string(source).unwrap(), "# 우리 위키");
    q["text"] = json!("bad\0");
    assert_eq!(preview_source(root, false, &q).unwrap_err().status, 400);
}

#[test]
fn create_move_edit_and_remove_preserve_unrelated_yaml() {
    let dir = guide();
    let root = dir.path();
    let initial = "# site\ntitle: Hub\nlocale: en\naccent: \"#ff0033\"  # brand\n";
    put(root, "tora.yml", initial);
    let mut version = api(root, json!({"action":"projects"})).unwrap()["version"].clone();
    let mut change = |mut q: Value| {
        q["action"] = json!("project");
        q["version"] = version.clone();
        let state = api(root, q).unwrap();
        version = state["version"].clone();
        state
    };
    change(json!({"op":"create","path":"apps/지도","template":"game","label":"Map","slug":"map"}));
    assert!(fs::read_to_string(root.join("apps/지도/tora.yml"))
        .unwrap()
        .contains("locale: en"));
    assert!(fs::read_to_string(root.join("apps/지도/docs/index.md"))
        .unwrap()
        .contains("/home"));
    change(json!({"op":"attach","path":"plugins/chat"}));
    change(json!({"op":"move","path":"","index":2}));
    change(json!({"op":"move","path":"plugins/chat","index":0}));
    let state =
        change(json!({"op":"update","path":"apps/지도","label":"Find a map","slug":"atlas"}));
    assert_eq!(state["items"][0]["label"], "채팅");
    assert_eq!(state["items"][1]["label"], "Find a map");
    assert_eq!(state["items"][2]["label"], "Hub");
    let current = fs::read_to_string(root.join("tora.yml")).unwrap();
    assert!(current.starts_with(initial));
    assert_eq!(config(&current).unwrap()["projectPosition"], 2);
    change(json!({"op":"remove","path":"plugins/chat"}));
    change(json!({"op":"remove","path":"apps/지도"}));
    assert_eq!(fs::read_to_string(root.join("tora.yml")).unwrap(), initial);
}

#[test]
fn failed_validation_or_conflict_rolls_back_only_the_new_starter() {
    let dir = guide();
    let root = dir.path();
    let original = "title: Hub\n";
    put(root, "tora.yml", original);
    let state = api(root, json!({"action":"projects"})).unwrap();
    let q = json!({"action":"project","op":"create","path":"apps/map","label":"Map","version":state["version"]});
    let err = request(root, &root.join("result"), false, &q, &|proposed| {
        assert!(proposed.contains("apps/map"));
        assert!(root.join("apps/map/tora.yml").is_file());
        Err("Project slug conflicts with an existing page".into())
    })
    .unwrap_err();
    assert_eq!(err.status, 400);
    assert!(!root.join("apps").exists());
    let mut files = Files::from([("tora.yml".into(), original.as_bytes().to_vec())]);
    let before = files.clone();
    let err = request_memory(&mut files, "T", false, &q, &|_, map| {
        assert!(map.contains_key("apps/map/docs/index.md"));
        Err("invalid".into())
    });
    assert!(err.is_err());
    assert_eq!(files, before);

    let err = request(root, &root.join("result"), false, &q, &|_| {
        put(root, "tora.yml", "title: Changed\n");
        Ok(())
    })
    .unwrap_err();
    assert_eq!(err.status, 409);
    assert_eq!(
        fs::read_to_string(root.join("tora.yml")).unwrap(),
        "title: Changed\n"
    );
    assert!(!root.join("apps").exists());

    put(root, "tora.yml", original);
    let _ = request(root, &root.join("result"), false, &q, &|_| {
        put(root, "apps/map/docs/index.md", "external data");
        Err("reject".into())
    })
    .unwrap_err();
    assert_eq!(
        fs::read_to_string(root.join("apps/map/docs/index.md")).unwrap(),
        "external data"
    );
    assert!(!root.join("apps/map/tora.yml").exists());
}

#[test]
fn invalid_targets_or_inputs_leave_projects_unchanged() {
    let dir = guide();
    let root = dir.path();
    put(
        root,
        "tora.yml",
        "title: Hub\nprojects: [{path: plugins/chat}]\n",
    );
    put(root, "generated/.tora-output", "Tora v1\n");
    let initial = fs::read_to_string(root.join("tora.yml")).unwrap();
    let state = api(root, json!({"action":"projects"})).unwrap();
    let base = json!({"action":"project","op":"create","path":"apps/map","label":"Map","version":state["version"]});
    for path in [
        "result/app",
        "generated/app",
        "docs/app",
        "plugins/chat/docs/sub",
        "../other",
        "/tmp",
        "apps/COM1",
        "apps/.git",
        "apps\\bad",
        "node_modules/app",
    ] {
        let mut q = base.clone();
        q["path"] = json!(path);
        assert!(api(root, q).is_err(), "{path}");
    }
    for (k, v) in [
        ("slug", "assets"),
        ("slug", "CHAT"),
        ("slug", "../path"),
        ("label", "  "),
        ("template", "other"),
    ] {
        let mut q = base.clone();
        q[k] = json!(v);
        assert!(api(root, q).is_err(), "{k} {v}");
    }
    assert_eq!(fs::read_to_string(root.join("tora.yml")).unwrap(), initial);
    assert!(!root.join("apps").exists());
}

#[test]
fn detached_missing_projects_can_be_repaired_without_compilation() {
    let dir = guide();
    let root = dir.path();
    put(
        root,
        "tora.yml",
        "projects: [{path: one}, {path: two}]\nprojectPosition: 1",
    );
    let mut state = api(root, json!({"action":"projects"})).unwrap();
    assert_eq!(state["items"][0]["missing"], true);
    assert_eq!(state["items"][1]["missing"], false);
    for path in ["one", "two"] {
        let q = json!({"action":"project","op":"remove","version":state["version"],"path":path});
        state = request(root, &root.join("result"), false, &q, &|_| {
            panic!("removal must work independently")
        })
        .unwrap();
    }
    assert_eq!(state["items"].as_array().unwrap().len(), 1);
}
