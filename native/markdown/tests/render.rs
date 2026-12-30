//! Contracts shared by the portable reader, live editor, and web generator.
use serde_json::{json, Value};
use tora_markdown::{render, requires, topic_icon, Input};

fn preview(
    source: &str,
    body: &str,
    offset: usize,
    config: &Value,
    front: &Value,
) -> Result<Value, String> {
    render(Input {
        source,
        body,
        file: "docs/index.md",
        offset,
        config,
        front,
        locale: "ko",
        draft: true,
    })
}
fn page(source: &str) -> Result<Value, String> {
    preview(source, source, 0, &json!({}), &json!({}))
}
fn live(source: &str, data: &Value) -> Vec<(String, Option<u64>, String)> {
    let source: Vec<u16> = source.encode_utf16().collect();
    let mut offset = 0;
    let mut blocks = Vec::new();
    for block in data["live"].as_array().unwrap() {
        let start = block["start"].as_u64().unwrap() as usize;
        let end = block["end"].as_u64().unwrap() as usize;
        assert!(start >= offset && start < end && end <= source.len());
        assert!(String::from_utf16(&source[offset..start])
            .unwrap()
            .trim()
            .is_empty());
        blocks.push((
            block["tag"].as_str().unwrap().into(),
            block["index"].as_u64(),
            String::from_utf16(&source[start..end]).unwrap(),
        ));
        offset = end;
    }
    assert!(String::from_utf16(&source[offset..])
        .unwrap()
        .trim()
        .is_empty());
    blocks
}

#[test]
fn normalized_utf16_spans_preserve_repeats_fences_and_nested_blocks() {
    let expected = [
        ("yaml", None, "---\ndescription: 내용\n---"),
        ("p", Some(0), "📄 한글"),
        ("h1", None, "# 문서"),
        ("p", Some(1), "📄 한글"),
        ("h2", Some(2), "상세 {#anchor}\n---"),
        ("ul", Some(3), "- item\n  - nested"),
        ("table", Some(4), "| a | b |\n| - | - |\n| c | d |"),
        ("figure", Some(5), "~~~mermaid\nflowchart LR\nA --> B\n~~~"),
        ("pre", Some(6), "~~~md\n# heading\n~~~"),
        (
            "ul",
            Some(7),
            ":::directory\n- [Title](./page.md) Description",
        ),
    ];
    let source = expected.map(|row| row.2).join("\n\n");
    let body = &source[expected[0].2.len() + 1..];
    let data = preview(&source, body, 3, &json!({}), &json!({})).unwrap();
    assert_eq!(
        live(&source, &data),
        expected.map(|(tag, i, s)| (tag.into(), i, s.into()))
    );
    let only = "---\ntitle: Metadata\n---";
    let data = preview(only, "", 2, &json!({}), &json!({"title":"Metadata"})).unwrap();
    assert_eq!(live(only, &data), [("yaml".into(), None, only.into())]);
}

#[test]
fn generated_directives_and_matching_variants_remain_whole() {
    let choice = ":::choice os\n::case a\nApple\n::case b\nWindows\n:::";
    let same = choice.replace("Windows", "Apple");
    let source = [
        "# Intro",
        choice,
        &same,
        "~~~text\nexample\n~~~",
        "@generated",
        "End",
    ]
    .join("\n\n");
    let expanded = source.replace("@generated", "Hello\n\nWorld");
    let data = preview(
        &source,
        &expanded,
        0,
        &json!({"axes":{"os":{"dependsOn":[],"options":{"a":{},"b":{}}}}}),
        &json!({}),
    )
    .unwrap();
    let expected = [
        ("h1", None, "# Intro"),
        ("div", Some(0), choice),
        ("source", None, same.as_str()),
        ("pre", Some(2), "~~~text\nexample\n~~~"),
        ("source", None, "@generated"),
        ("p", Some(5), "End"),
    ];
    assert_eq!(
        live(&source, &data),
        expected.map(|(tag, i, s)| (tag.into(), i, s.into()))
    );
}

#[test]
fn directory_markup_preserves_inline_text_and_keyboard_access() {
    let src="# Guide\n\n## Examples {#examples}\n\n:::directory\n\n- [Desktop](https://example.org/desktop/) Read `setup` and **save**.\n- [Guide](#examples) Open <em>examples</em>.\n\nSeparate paragraph.\n\n- Plain list";
    let result = page(src).unwrap();
    let html = result["html"].as_str().unwrap();
    assert_eq!(html.matches("class=\"kd-directory\"").count(), 1);
    assert_eq!(html.matches("class=\"kd-directory-title\"").count(), 2);
    assert_eq!(html.matches("class=\"kd-directory-note\"").count(), 2);
    assert_eq!(html.matches("<a ").count(), 2);
    assert!(
        html.contains("<li><a href=\"https://example.org/desktop/\" rel=\"noopener noreferrer\">")
    );
    assert!(html.contains(&topic_icon("monitor", 20)));
    assert!(html.contains("<code>setup</code> and <strong>save</strong>"));
    assert!(html.contains(" Open &lt;em&gt;examples&lt;/em&gt;."));
    assert!(html.contains("<p>Separate paragraph.</p>\n<ul>\n<li>Plain list</li>"));
    let body = result["records"][0]["body"].as_str().unwrap();
    assert!(body.contains("Desktop Read setup and save"));
    assert!(!body.contains(":::directory"));
    assert_eq!(result["links"][0]["href"], "#examples");
    assert_eq!(result["links"][0]["line"], 8);
    assert_eq!(result["intro"], "Separate paragraph.");
}

#[test]
fn directory_and_links_have_precise_diagnostics() {
    for item in [
        "Missing list",
        "- [No description](./guide.md)",
        "- [Guide](./guide.md) Also [another](./more.md)",
        "- [Guide](./guide.md) ![image](./art.svg)",
        "- [Guide](./guide.md) Note\n  - Nested",
        "- [Broken](javascript:void(0)) Link",
    ] {
        let err = page(&format!("# Title\n\n:::directory\n\n{item}")).unwrap_err();
        assert!(
            err.contains("index.md:3 :::directory") || err.contains("index.md:5 :::directory"),
            "{item}: {err}"
        );
    }
    assert!(page("# Title\n\n![test](https://example.org/image.png)")
        .unwrap_err()
        .contains("index.md:3 use a local image"));
}

#[test]
fn inert_icons_ignore_edition_query_and_untrusted_input() {
    assert_eq!(
        topic_icon("https://example.org/sdk/v2/index.html#start", 17),
        topic_icon("terminal", 17)
    );
    assert_eq!(
        topic_icon("./guide/search.md?mode=all", 17),
        topic_icon("search", 17)
    );
    for bad in ["unlisted", "constructor", "\"></svg><script>"] {
        assert_eq!(topic_icon(bad, 17), topic_icon("file", 17));
    }
    assert!(topic_icon("pages", 42).contains("width=\"17\" height=\"17\""));
    assert_ne!(topic_icon("tutorial", 17), topic_icon("pages", 17));
}

#[test]
fn duplicate_anchors_have_stable_suffixes_and_explicit_anchors_are_checked() {
    let output = page("# Tora\n## 한 글! 1\n## 한 글! 1\n## !!!\n#### Hidden {#secret}").unwrap();
    assert_eq!(output["headings"][0]["id"], "한-글-1");
    assert_eq!(output["headings"][1]["id"], "한-글-1-2");
    assert_eq!(output["headings"][2]["id"], "section");
    assert_eq!(output["anchors"]["secret"]["level"], 4);
    assert_eq!(output["headings"].as_array().unwrap().len(), 3);
    for body in [
        "## A {#same}\n## B {#same}",
        "## A {#kd-data}",
        "## A {#__proto__}",
        "## A {#invalid/path}",
    ] {
        let err = page(&format!("# Tora\n{body}")).unwrap_err();
        assert!(err.contains("invalid or duplicate anchor"));
    }
    assert!(page("## A").unwrap_err().contains("missing title"));
    assert!(page("# A\n# B").unwrap_err().contains("unexpected H1"));
}

#[test]
fn choice_dependencies_and_symbols_keep_search_and_navigation_in_sync() {
    let axes = json!({"os":{"label":"System","options":{"win":{"label":"Windows"},"mac":{"label":"macOS"}}},
        "cpu":{"label":"CPU","scope":"block","labels":{"ko":"칩"},"dependsOn":["os"],"options":{
            "x64":{"label":"Intel","when":{"os":"win"}},"arm":{"label":"ARM","when":{"os":"mac"}}}}});
    let source="# Pick\n:::choice cpu required\n::case x64\n## Windows {#pc}\nUse x64\n::case arm\nApple\n:::";
    let data = preview(
        source,
        source,
        0,
        &json!({"axes":axes}),
        &json!({"symbols":[{"kind":"command","name":"run","anchor":"pc"}]}),
    )
    .unwrap();
    let expected = json!({"cpu":"x64","os":"win"});
    assert_eq!(data["records"][0]["when"], expected);
    assert_eq!(data["anchors"]["pc"]["when"], expected);
    assert_eq!(data["records"][0]["symbols"][0]["name"], "run");
    assert_eq!(data["records"][1]["section"], "");
    assert_eq!(
        data["conditions"][0],
        json!({"key":"cpu","required":true,"values":["x64","arm"]})
    );
    assert_eq!(data["used"], json!({"os":true,"cpu":true}));
    let html = data["html"].as_str().unwrap();
    assert!(html.contains("data-group=\"cpu\" data-required"));
    assert!(html.contains("data-control=\"cpu\""));
    assert!(html.contains("칩 · ARM"));
    assert_eq!(
        requires(&axes, "cpu", &json!("arm")).unwrap(),
        json!({"cpu":"arm","os":"mac"})
    );
    assert!(requires(&axes, "cpu", &json!(["arm", "z"])).is_err());
}

#[test]
fn malformed_choices_fail_at_the_directive() {
    let config = json!({"axes":{"os":{"options":{"a":{},"b":{}}}}});
    for (text, reason) in [
        (
            ":::choice os required\n::case a\nA\n:::",
            "missing required case b",
        ),
        (":::choice os\n::case a\n:::", "empty case a"),
        (
            ":::choice os\n::case a\nA\n::case a\nA\n:::",
            "duplicate case a",
        ),
        (":::choice os\n:::choice os", "nested choice"),
        (":::choice os\n::case a\nA", "unclosed choice"),
        ("::case a\nA", "case without choice"),
    ] {
        let err = preview(text, text, 0, &config, &json!({})).unwrap_err();
        assert!(err.contains(reason), "{err}");
    }
}

#[test]
fn source_code_and_unsafe_markup_are_always_inert() {
    let src="# Title\n\n~~~md\n:::choice missing\n~~~\n\n<script>hello()</script>\n\n[no](javascript:alert(1))\n\n~~~ts title=\"Example\" {1-2}\nconst x = '<&>'; \n~~~";
    let output = page(src).unwrap();
    let html = output["html"].as_str().unwrap();
    assert!(!html.contains("<script>"));
    assert!(!html.contains("href=\"javascript:"));
    assert!(html.contains("data-lines=\"1-2\" data-lang=\"ts\""));
    assert!(html.contains("hljs-keyword"));
    assert_eq!(output["records"][0]["code"], ":::choice missing");
    assert_eq!(output["records"][1]["code"], "const x = '<&>'; ");
}
