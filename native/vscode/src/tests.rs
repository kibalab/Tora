use super::*;

fn request(source: &str, action: &str) -> V {
    let config = dispatch(
        &json!({"action":"config","text":"axes:\n  os:\n    label: 운영체제\n    options:\n      mac: {label: macOS}\n      win: {label: Windows}"}),
    );
    let axes = &config["axes"];
    let guide = parse::page(
        "guide.md",
        "# 설명\n## **설치** 방법\n## 설치 방법\n## 열기 {#open}",
        axes,
        &V::Null,
    );
    let page =
        dispatch(&json!({"action":"parse","file":"start/index.md","text":source,"axes":axes}));
    let mut lines = source.split('\n').rev();
    let before = lines.next().unwrap();
    let req = json!({"action":action,"page":page,"pages":{"start/index.md":page,"guide.md":guide},
      "files":{"start/index.md":true,"guide.md":true,"start/snippets/hello.py":true,"start/settings.yml":true,"photo.jpg":true},
      "axes":axes,"row":lines.count(),"before":before});
    dispatch(&req)
}
fn suggest(source: &str) -> V {
    request(source, "complete")
}
fn labels(source: &str) -> Vec<String> {
    array(&suggest(source))
        .iter()
        .map(|v| s(&v["label"]).to_owned())
        .collect()
}
fn errors(source: &str) -> V {
    request(source, "diagnose")
}
fn positions(source: &str) -> Vec<u64> {
    array(&errors(source))
        .iter()
        .map(|v| v["line"].as_u64().unwrap())
        .collect()
}

#[test]
fn unsaved_completions_use_relative_paths_and_heading_ids() {
    assert_eq!(suggest("---\ndes")[0]["insert"], "description: ");
    assert_eq!(suggest("[문서](../")[0]["label"], "../guide.md");
    assert_eq!(
        labels("[문서](../guide.md?os=win#"),
        ["설치-방법", "설치-방법-2", "open"]
    );
    assert_eq!(labels("## 내 문서\n[여기](#"), ["내-문서"]);
    assert_eq!(labels(":::snippet "), ["./snippets/hello.py"]);
    assert_eq!(labels(":::settings "), ["./settings.yml"]);
    assert_eq!(labels("![파일]("), ["../photo.jpg"]);
    assert!(labels("~~~md\n:::choice ").is_empty());
}

#[test]
fn contextual_choice_completions() {
    let items = suggest(":::");
    let choice = array(&items)
        .iter()
        .find(|v| v["label"] == ":::choice os")
        .unwrap();
    assert!(s(&choice["insert"]).contains("::case win\n${2:설명}\n:::"));
    assert_eq!(labels(":::choice "), ["os"]);
    assert_eq!(labels(":::choice os\n::case mac\n내용\n::case "), ["win"]);
    assert!(labels("::case ").is_empty());
}

#[test]
fn reports_original_positions_including_header_and_ignored_code() {
    let source="---\ntitle: 설명\n---\n~~~\n::case other\n~~~\n:::choice os required\n::case win\nA\n::case win\nB\n:::";
    assert_eq!(positions(source), [9, 11]);
    assert!(s(&errors(source)[1]["message"]).contains("mac"));
    assert_eq!(positions("# 설명\n:::choice os\n::case other\nA"), [2, 1]);
    assert_eq!(
        errors("# 설명\n:::choice os required\n::case mac\nA\n::case win\nB\n:::"),
        json!([])
    );
}

#[test]
fn invalid_metadata_anchors_and_paths_do_not_follow_links() {
    assert!(!positions("---\nid: ../bad\n---\n# 설명").is_empty());
    assert!(!positions("---\ntitle: [\n---\n# 설명").is_empty());
    assert_eq!(positions("# 문서\n## A {#open}\n## B {#open}"), [2]);
    assert_eq!(positions("# 설명\n[A](../guide.md#wrong)\n[A](../../oops.md)\n[A](missing.md)\n[A](%zz)\n[A](../wrong.png)"),[1,2,3,4,5]);
    assert_eq!(errors("# 설명\n[A](../guide.md#설치-방법-2)\n![B](../photo.jpg)\n[C](https://example.org)\n:::snippet ./snippets/hello.py"),json!([]));
    assert_eq!(positions("# 설명\n![B](https://example.org)"), [1]);
    assert_eq!(
        positions(
            "# 문서\n[A](..%2F..%2Foutside.md)\n[A](C:%5Cwindows)\n[A](data:text/html,foobar)"
        ),
        [1, 2, 3]
    );
}

#[test]
fn webassembly_request_limits_and_diagnostics() {
    assert!(tora_input(0).is_null());
    assert!(tora_input(32 * 1024 * 1024 + 1).is_null());
    let req = serde_json::to_vec(&json!({"action":"config","text":"axes: ["})).unwrap();
    assert!(!tora_input(req.len()).is_null());
    BUFFER.with_borrow_mut(|v| v.copy_from_slice(&req));
    assert!(!tora_run().is_null());
    let result: V = BUFFER.with_borrow(|v| serde_json::from_slice(v).unwrap());
    assert_eq!(result["issues"][0]["line"], 0);
    assert_eq!(tora_length(), serde_json::to_vec(&result).unwrap().len());
}

#[test]
fn nested_paths_isolate_editions_and_languages() {
    for folder in [
        "docs",
        "translations/en",
        "editions/old/docs",
        "editions/old/translations/ja",
    ] {
        let path = format!("my/project/{folder}/start/index.md");
        assert_eq!(
            locate(&path),
            json!({"root":"my/project","folder":format!("my/project/{folder}"),"file":"start/index.md"})
        );
        assert_eq!(locate(&format!("{folder}/index.md"))["root"], "");
    }
    assert_eq!(locate("tora.yml"), json!({"root":"","folder":"docs"}));
    assert_eq!(
        locate("foo/bar/tora.yml"),
        json!({"root":"foo/bar","folder":"foo/bar/docs"})
    );
    for bad in [
        "README.md",
        "../docs/index.md",
        "/docs/index.md",
        "docs/../x.md",
        ".hidden/docs/x.md",
        "docs/index.jpg",
    ] {
        assert!(locate(bad).is_null(), "{bad}");
    }
}

#[test]
fn opens_only_loopback_editor_urls() {
    let url = "http://127.0.0.1:42761/.tora/edit";
    assert_eq!(address(&format!("{url}?file=docs%2Fa.md")), url);
    for bad in [
        "https://example.org".to_string(),
        format!("{url}?redirect=https://example.org"),
        format!("{url}/other"),
        url.replace("42761", "0"),
        url.replace("42761", "65536"),
        url.replace("127.0.0.1", "localhost"),
    ] {
        assert!(address(&bad).is_null(), "{bad}")
    }
}

#[test]
fn every_guide_language_has_valid_local_links_and_sections() {
    use std::{fs, path::Path};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config = parse::axes(&fs::read_to_string(root.join("tora.yml")).unwrap());
    assert_eq!(config["issues"], json!([]));
    for folder in ["docs", "translations/en", "translations/ja"] {
        let base = root.join(folder);
        let mut pending = vec![base.clone()];
        let mut pages = json!({});
        let mut files = json!({});
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                let kind = entry.file_type().unwrap();
                if kind.is_dir() {
                    pending.push(path);
                    continue;
                }
                if !kind.is_file() {
                    continue;
                }
                let name = path
                    .strip_prefix(&base)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/");
                files[&name] = json!(true);
                if name.ends_with(".md") || name.ends_with(".mdx") {
                    pages[&name] = parse::page(
                        &name,
                        &fs::read_to_string(path).unwrap(),
                        &config["axes"],
                        &config["components"],
                    );
                }
            }
        }
        assert!(pages.get("index.md").is_some());
        let mut input = json!({"action":"diagnose","files":files,"pages":pages});
        for (file, page) in map(&pages) {
            input["page"] = page.clone();
            assert_eq!(dispatch(&input), json!([]), "{folder}/{file}");
        }
    }
}

#[test]
fn snippet_selectors_comparison_and_languages_share_compiler_rules() {
    let text="# Guide\n:::snippet ./snippets/a.compute method=Main compare=./snippets/b.hlsl\n:::snippet @shared/snippets/pass.shader class=Draw\n:::snippet @source/game.cs method=Game.Draw\n:::snippet ./snippets/b.draw lines=1-2";
    let cfg = parse::axes(
        "languages: {draw: {extensions: [draw], keywords: [move]}}\nsnippetRoots: {source: src}",
    );
    let mut req = json!({"action":"diagnose","page":parse::page("index.md",text,&V::Null,&V::Null),"files":{"index.md":true,"snippets/a.compute":true,"snippets/b.hlsl":true,"snippets/b.draw":true},"languages":cfg["languages"],"snippetRoots":cfg["snippetRoots"]});
    assert_eq!(dispatch(&req), json!([]));
    req["files"]
        .as_object_mut()
        .unwrap()
        .remove("snippets/b.hlsl");
    assert_eq!(dispatch(&req)[0]["href"], "./snippets/b.hlsl");
    req["action"] = json!("complete");
    req["row"] = json!(1);
    req["before"] = json!(":::snippet ");
    let result = dispatch(&req);
    assert_eq!(result[0]["label"], "./snippets/a.compute");
    assert_eq!(result[1]["label"], "./snippets/b.draw");
}

#[test]
fn only_registered_components_receive_block_completions() {
    assert!(labels(":::card-").is_empty());
    assert_eq!(labels("---\nside"), ["sidebar"]);
    assert_eq!(positions("# A\n:::hero"), [1]);
    let data = parse::axes("components: {unity-inspector: {manifest: components/inspector.yml}}");
    let page=parse::page("index.md","# Demo\n:::unity-inspector\nsource: '@shared/examples/demo.json'\ncomponent: Test\n:::\n\n:::diagram @shared/graph.mmd",&V::Null,&data["components"]);
    assert_eq!(
        dispatch(&json!({"action":"diagnose","page":page})),
        json!([])
    );
    let suggestions = dispatch(
        &json!({"action":"complete","page":page,"row":8,"before":":::unity-","components":data["components"]}),
    );
    assert_eq!(suggestions[0]["label"], ":::unity-inspector");
}
