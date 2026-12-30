use super::*;
use std::io::{Cursor, Read};

fn invoke(files: &mut Files, request: Value) -> Result<(Value, Vec<u8>)> {
    let sizes = files
        .iter()
        .map(|(key, v)| json!([key, v.len()]))
        .collect::<Vec<_>>();
    let mut input =
        frame(&json!({"name":"한글","command":request,"base":"/manual/studio/","sizes":sizes}));
    for data in files.values() {
        input.extend(data);
    }
    let wire = command(&input)?;
    let len = u32::from_le_bytes(wire[..4].try_into().unwrap()) as usize;
    let response: Value = serde_json::from_slice(&wire[4..4 + len]).unwrap();
    let mut offset = 4 + len;
    if let Some(sizes) = response["sizes"].as_array() {
        files.clear();
        for pair in sizes {
            let n = pair[1].as_u64().unwrap() as usize;
            files.insert(
                pair[0].as_str().unwrap().into(),
                wire[offset..offset + n].to_vec(),
            );
            offset += n;
        }
    }
    Ok((response["result"].clone(), wire[offset..].to_vec()))
}

fn api(files: &mut Files, q: Value) -> Value {
    invoke(files, q).unwrap().0
}

#[test]
fn isolated_frames_validate_paths_sizes_and_boundaries() {
    for path in [
        "../outside",
        "/absolute",
        "docs\\index.md",
        "docs/../../text",
        "docs/.private.md",
        "a//b",
    ] {
        assert!(command(&frame(
            &json!({"sizes":[[path,0]],"command":{"action":"workspaces"}})
        ))
        .is_err());
    }
    assert!(command(&[0xff, 0xff, 0xff, 0xff]).is_err());
    assert!(command(&frame(&json!({"sizes":[["docs/index.md",32]]}))).is_err());
    assert!(command(&frame(&json!({"sizes":[["x",0],["x",0]]}))).is_err());
    assert!(command(&frame(&json!({"sizes":[["dir/a",0],["dir",0]]}))).is_err());
    let files: Files = (0..500)
        .map(|i| (format!("docs/{i}.md"), Vec::new()))
        .collect();
    let mut state = files.clone();
    state.insert("docs/page.md".into(), vec![]);
    assert_eq!(
        invoke(&mut state, json!({"action":"list"}))
            .unwrap_err()
            .status,
        413
    );
    assert_eq!(
        invoke(&mut state, json!({"action":"workspaces"}))
            .unwrap_err()
            .status,
        413
    );
    assert_eq!(tora_input(0), std::ptr::null_mut());
    assert_eq!(tora_input(MAX_BUFFER + 1), std::ptr::null_mut());
    assert!(!tora_input(4).is_null());
    assert!(!tora_run().is_null());
    assert!(tora_length() > 4);
}

#[test]
fn all_templates_use_real_compiler_for_home_and_nested_previews() {
    for template in [
        "blank",
        "plain",
        "game",
        "web",
        "sdk",
        "desktop",
        "interactive",
    ] {
        let mut project = Files::new();
        let state = api(
            &mut project,
            json!({"action":"start","title":"My wiki","template":template,"locale":"en"}),
        );
        assert_eq!(state["templates"].as_object().unwrap().len(), 7);
        let list = api(&mut project, json!({"action":"list"}));
        for path in list["files"].as_array().unwrap() {
            let mut req = api(&mut project, json!({"action":"read","file":path}));
            req["action"] = json!("preview");
            let result = api(&mut project, req);
            let html = result["html"].as_str().unwrap();
            assert_eq!(result["prefix"], "/manual/studio/__preview__/");
            assert!(html.contains("<base href=\"/manual/studio/__preview__/"));
            assert!(html.contains("id=\"kd-content\""));
            assert!(html.contains("src=\"/manual/studio/assets/reader.js\""));
            assert!(html.contains("href=\"/manual/studio/assets/style.css\""));
            assert!(html.contains("href=\"/manual/studio/editor-frame.css\""));
            if template == "interactive" {
                assert!(html.contains("src=\"/manual/studio/assets/components.js\""));
                assert!(html.contains("data-tora-panel="));
            }
            assert!(!html.contains("/search-"));
            assert_eq!(result["pages"][result["path"].as_str().unwrap()], *path);
        }
    }
}

#[test]
fn translation_review_and_shared_resources_survive_archive_export() {
    let mut files = Files::new();
    api(
        &mut files,
        json!({"action":"start","title":"Atlas","locale":"en"}),
    );
    let report = api(&mut files, json!({"action":"translations"}));
    api(
        &mut files,
        json!({"action":"locale-add","language":"ko","label":"한국어","version":report["version"]}),
    );
    let query = json!({"action":"compare","id":"index","lang":"ko"});
    for action in ["translate", "review"] {
        let row = api(&mut files, query.clone());
        api(
            &mut files,
            json!({"action":action,"id":"index","lang":"ko","token":row["token"]}),
        );
    }
    assert_eq!(api(&mut files, query)["status"], "current");
    files.insert("components/panel.yml".into(), b"title: Demo".to_vec());
    files.insert(
        "shared/snippets/example.cs".into(),
        b"int count = 1;".to_vec(),
    );
    files.insert("shared/model.json".into(), b"{}".to_vec());
    files
        .get_mut("tora.yml")
        .unwrap()
        .extend_from_slice(b"\nlogo: image.png\nsnippetRoots: {game: game/src}\n");
    files.insert("image.png".into(), b"image bytes".to_vec());
    files.insert("game/src/Before.cs".into(), b"// previous".to_vec());
    files.insert("game/src/Now.cs".into(), b"// now".to_vec());
    files.insert("game/src/Other.cs".into(), b"// unrelated".to_vec());
    files.insert("docs/examples.md".into(), b"# Examples\n\n:::snippet @game/Now.cs compare=@game/Before.cs\n\n~~~markdown\n:::snippet @game/Other.cs\n~~~\n".to_vec());
    let (_, bytes) = invoke(&mut files, json!({"action":"export"})).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert!(archive.by_name("game/src/Other.cs").is_err());
    files.remove("game/src/Other.cs");
    for (name, data) in &files {
        let mut restored = Vec::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_end(&mut restored)
            .unwrap();
        assert_eq!(&restored, data, "{name}");
    }
}

#[test]
fn multitab_conflict_preview_and_export_recompile_with_projects() {
    let mut db = Files::new();
    api(&mut db, json!({"action":"start","title":"한글"}));
    let file = "docs/index.md";
    let index = api(&mut db, json!({"action":"read","file":file}));
    let text = "# Live\n\n[Next](two.md)\n\n~~~mermaid\nflowchart LR\nA --> B\n~~~\n";
    api(
        &mut db,
        json!({"action":"create","file":"docs/two.md","text":"# Next"}),
    );
    let save = json!({"action":"save","version":index["version"],"file":file,"text":text});
    api(&mut db, save.clone());
    assert_eq!(invoke(&mut db, save).unwrap_err().status, 409);
    let before = db.clone();
    let preview = api(&mut db, json!({"action":"preview","file":file,"text":text}));
    assert_eq!(preview["pages"]["two/index.html"], "docs/two.md");
    assert!(preview["html"].as_str().unwrap().contains("md-svg"));
    assert!(preview["live"]
        .as_array()
        .unwrap()
        .iter()
        .any(|b| b["tag"] == "figure"));
    assert_eq!(before, db);
    let mut menu = api(&mut db, json!({"action":"projects"}));
    for name in ["web", "game", "sdk", "plain", "desktop", "interactive"] {
        menu = api(
            &mut db,
            json!({"action":"project","op":"create","template":name,"path":name,"label":format!("Child {name}"),"version":menu["version"]}),
        );
        let page = api(&mut db, json!({"action":"read","project":name,"file":file}));
        let draft = api(
            &mut db,
            json!({"action":"preview","project":name,"file":file,"text":page["text"]}),
        );
        assert!(draft["html"]
            .as_str()
            .unwrap()
            .contains("id=\"kd-content\""));
    }
    let detach = api(
        &mut db,
        json!({"action":"project","op":"remove","path":"plain","version":menu["version"]}),
    );
    assert_eq!(detach["candidates"][0]["path"], "plain");
    assert!(db.contains_key("plain/docs/index.md"));
    let (info, zip) = invoke(&mut db, json!({"action":"export"})).unwrap();
    assert_eq!(info["name"], "한글.zip");
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut restored = Files::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        restored.insert(entry.name().into(), data);
    }
    assert!(!restored.contains_key("plain/docs/index.md"));
    assert_eq!(restored[".gitignore"], b"/dist/\n");
    assert_eq!(restored[file], text.as_bytes());
    let out = tora_core::compile(&restored, &Default::default()).unwrap();
    for name in ["web", "game", "sdk", "desktop", "interactive"] {
        assert!(out.files.contains_key(&format!("{name}/index.html")));
    }
}
#[test]
fn invalid_workspace_creation_does_not_mutate_sources() {
    let mut db = Files::new();
    for command in [
        json!({"action":"start","title":" "}),
        json!({"action":"start","title":"invalid\nname"}),
        json!({"action":"start","title":"A","locale":"unknown"}),
        json!({"action":"start","title":"A","template":"bad"}),
    ] {
        assert_eq!(invoke(&mut db, command).unwrap_err().status, 400);
        assert!(db.is_empty());
    }
}
