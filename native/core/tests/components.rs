use serde_json::{json, Value};
use tora_core::{
    compile,
    components::{evaluate, normalize, passed, recompute},
    Files, Options,
};

const CONFIG:&str="title: Manual\nlocale: en\ncomponents:\n  unity-inspector:\n    manifest: components/panel.yml\n    permissions: [source, tutorial, compute, draw]\n";
const MODEL:&str="version: 1\nneeds: [source, tutorial, compute, draw]\ntarget: inspector.setup\noutputs:\n  pixels: {expr: 'width height *'}\nactions:\n  - label: Half\n    set: {width: {expr: 'width 2 /'}}\nscene:\n  items:\n    - {kind: rect, x: 20, y: 10, w: 'width 5 /', h: 'height 6 /'}\n";
const DATA: &str = r#"{"components":{"TSMPSetup":{"fields":{
"width":{"type":"integer","value":800,"tab":"Frame","min":1,"max":4096},
"height":{"type":"integer","value":600,"tab":"Frame","min":1,"max":2160},
"samples":{"type":"integer","label":"Sample Size","value":2,"tab":"Frame","min":1,"max":8}
}}}}"#;
const PAGE: &str = r#"---
tutorial:
  steps:
    - id: configure-frame
      title: Change resolution
      target: inspector.setup
      highlight: [width, height]
      initial: {width: 640, height: 480}
      feedback: Check width and height
      check:
        all:
          - field: width
            equals: 1920
          - field: height
            equals: 1080
---
# Manual

:::unity-inspector
source: ./examples/controller.json
component: TSMPSetup
unity: 6000.1.13f1
tab: Frame
height: auto
:::

## Notes

Read on."#;
fn source() -> Files {
    [
        ("tora.yml", CONFIG),
        ("docs/index.md", PAGE),
        ("components/panel.yml", MODEL),
        ("docs/examples/controller.json", DATA),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.as_bytes().to_vec()))
    .collect()
}
fn html(src: &Files, opts: Options) -> String {
    let o = compile(src, &opts).unwrap();
    String::from_utf8(o.files["index.html"].clone()).unwrap()
}
fn model(doc: &str) -> Value {
    let data = doc
        .split_once("data-tora-panel=\"")
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0;
    serde_json::from_str(
        &data
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
    .unwrap()
}
#[test]
fn one_panel_contract_across_draft_server_and_offline() {
    let files = source();
    let content = html(&files, Options::default());
    assert!(content.contains("data-check=\"component\""));
    assert!(content.contains("assets/components-"));
    let fallback = content
        .split_once("data-tora-panel=")
        .unwrap()
        .1
        .split_once("</section>")
        .unwrap()
        .0;
    assert!(fallback.contains("aria-label=") && fallback.contains("<dt>Sample Size</dt>"));
    assert!(!fallback.contains("<strong>") && !fallback.contains("<button"));
    assert!(!content.contains("Reset progress"));
    let panel = model(&content);
    let offline = html(
        &files,
        Options {
            help: true,
            ..Default::default()
        },
    );
    assert_eq!(panel, model(&offline));
    let preview = compile(
        &files,
        &Options {
            draft: Some(("docs/index.md".into(), PAGE.into())),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        model(&String::from_utf8_lossy(&preview.files["index.html"])),
        panel
    );
    let slot = preview.draft["live"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["tag"] == "section")
        .unwrap();
    assert_eq!(
        &PAGE[slot["start"].as_u64().unwrap() as usize..slot["end"].as_u64().unwrap() as usize],
        PAGE.split("\n\n").nth(1).unwrap()
    );
    let mut values = json!({"width":1920,"height":720});
    let check = &panel["steps"][0]["check"];
    assert!(!passed(check, &values));
    values["height"] = json!(1080);
    recompute(&panel, &mut values).unwrap();
    assert_eq!(values["pixels"], 2073600.);
    assert!(passed(check, &values));
    assert_eq!(
        normalize(&panel["fields"]["samples"], &json!(99)).unwrap(),
        8.
    );
    assert_eq!(evaluate("width 2 /", &values).unwrap(), 960.);
    assert!(evaluate("1 0 /", &values).is_err());
    assert!(evaluate("eval", &values).is_err());
    assert!(evaluate(&"1 ".repeat(150), &values).is_err());
}
#[test]
fn former_page_blocks_are_unregistered_and_available_to_project_plugins() {
    let mut files = source();
    for name in [
        "hero",
        "card-grid",
        "columns",
        "feature-list",
        "compatibility-matrix",
        "full-width",
        "image-compare",
    ] {
        files.insert(
            "docs/index.md".into(),
            format!("# Manual\n\n:::{name}\n:::\n").into_bytes(),
        );
        let error = compile(&files, &Options::default()).err().expect(name);
        assert!(
            error.contains(&format!("docs/index.md:3 :::{name}")),
            "{error}"
        );
        assert!(error.contains("unregistered block"), "{error}");
    }
    files.insert(
        "tora.yml".into(),
        CONFIG.replace("unity-inspector", "hero").into_bytes(),
    );
    files.insert(
        "docs/index.md".into(),
        PAGE.replace(":::unity-inspector", ":::hero").into_bytes(),
    );
    assert_eq!(model(&html(&files, Options::default()))["plugin"], "hero");
}

#[test]
fn panels_require_grants_valid_paths_and_known_fields() {
    for (name, pattern, replacement, expected) in [
        ("tora.yml", "source, ", "", "permission"),
        ("tora.yml", "compute, ", "", "permission"),
        ("tora.yml", "draw", "network", "permission"),
        (
            "tora.yml",
            "components/panel.yml",
            "../panel.yml",
            "manifest",
        ),
        ("components/panel.yml", "compute, ", "", "permission"),
        ("docs/index.md", "width, height", "width, bad", "highlight"),
        (
            "docs/index.md",
            "field: width",
            "field: bad",
            "unknown field",
        ),
        (
            "docs/index.md",
            "inspector.setup",
            "absent",
            "missing target",
        ),
        (
            "docs/index.md",
            "./examples/controller.json",
            "../private.json",
            "outside",
        ),
        (
            "docs/index.md",
            "unity-inspector",
            "custom-plugin",
            "unregistered",
        ),
        ("docs/index.md", "tab: Frame", "tab: Other", "unknown tab"),
        (
            "docs/index.md",
            "height: auto",
            "src: /etc",
            "unknown property",
        ),
    ] {
        let mut src = source();
        let raw = String::from_utf8_lossy(&src[name]).replace(pattern, replacement);
        src.insert(name.into(), raw.into_bytes());
        let error = compile(&src, &Options::default())
            .err()
            .unwrap_or_else(|| panic!("accepted {replacement}"));
        assert!(error.contains(expected), "{pattern} {error}");
    }
}
#[test]
fn shared_assets_preserve_links_and_only_publish_referenced_content() {
    let mut files = source();
    files.insert(
        "shared/examples/controller.json".into(),
        DATA.as_bytes().to_vec(),
    );
    files.insert("shared/figure.svg".into(), b"<svg/>".to_vec());
    files.insert("shared/flow.mmd".into(), b"flowchart LR\nA-->B".to_vec());
    let page=PAGE.replace("./examples/controller.json","\"@shared/examples/controller.json\"").replace("Read on.","![image](@shared/figure.svg)\n\n:::diagram @shared/flow.mmd\n\n```md\n:::unity-inspector\nsource: nope\n:::\n```");
    files.insert("docs/index.md".into(), page.into_bytes());
    let output = compile(&files, &Options::default()).unwrap();
    let page = String::from_utf8_lossy(&output.files["index.html"]);
    assert!(
        page.contains("shared/figure.svg")
            && page.contains("data-diagram-expand")
            && page.contains("source: nope"),
        "missing diagram or figure"
    );
    assert!(output.files.contains_key("shared/figure.svg"));
    assert!(!output.files.contains_key("shared/examples/controller.json"));
    assert!(!output.files.contains_key("components/panel.yml"));
}
#[test]
fn rendering_does_not_evaluate_source_code_or_inline_html() {
    let mut files = source();
    files.insert(
        "docs/examples/controller.json".into(),
        DATA.replace("Sample Size", "</section><script>alert(1)</script>")
            .into_bytes(),
    );
    let out = html(&files, Options::default());
    assert!(!out.contains("<script>alert(1)"));
    assert!(out.contains("&lt;script&gt;"));
}

#[test]
fn local_changes_to_plugin_inputs_are_independent_of_autosave_and_outputs() {
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    for (key, bytes) in source() {
        let path = temp.path().join(key);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let disk = tora_core::Disk::new(temp.path()).unwrap();
    let initial = disk.change_stamp(false);
    let pages = disk.change_stamp(true);
    fs::write(temp.path().join("docs/index.md"), "# New page").unwrap();
    assert_ne!(pages, disk.change_stamp(true));
    assert_eq!(initial, disk.change_stamp(false));
    fs::create_dir(temp.path().join("dist")).unwrap();
    fs::write(temp.path().join("dist/test.txt"), "output").unwrap();
    assert_eq!(initial, disk.change_stamp(false));
    for key in [
        "components/panel.yml",
        "docs/examples/controller.json",
        "shared/example.yml",
    ] {
        let path = temp.path().join(key);
        let before = disk.change_stamp(false);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "changed").unwrap();
        assert_ne!(before, disk.change_stamp(false));
    }
}

#[test]
fn any_ranges_programs_and_inline_controls_are_portable() {
    let mut src = source();
    src.insert(
        "docs/index.md".into(),
        b"# Test\n\n:::unity-inspector\n:::".to_vec(),
    );
    src.insert("components/panel.yml".into(),b"version: 1\nneeds: [compute]\nfields:\n  flag: {type: toggle, value: true}\n  mode: {type: select, value: B, options: [A, B]}\n  calc: {type: program, value: 'flag 1 2 if'}\n".to_vec());
    let panel = model(&html(&src, Options::default()));
    assert_eq!(
        evaluate(
            panel["fields"]["calc"]["value"].as_str().unwrap(),
            &json!({"flag":false})
        )
        .unwrap(),
        2.
    );
    let check = json!({"any":[{"field":"x","min":2,"max":4},{"field":"mode","equals":"A"}]});
    assert!(passed(&check, &json!({"x":3})));
    assert!(passed(&check, &json!({"mode":"A"})));
    assert!(!passed(&check, &json!({"x":5,"mode":"B"})));
}

#[test]
fn inspector_snapshot_exports_only_named_editable_fields() {
    let mut src = source();
    let spec=format!("{MODEL}sourceFormat: inspector-v1\nfields:\n  width: {{tab: Frame}}\n  height: {{tab: Frame}}\n  sampleSize: {{min: 1, max: 8}}\n");
    src.insert("components/panel.yml".into(), spec.as_bytes().to_vec());
    let data = json!({"version":"6000.1.13f1","skin":{"textures":["ignore-skin"]},"il":"ignore-code","objects":[{"type":"Test.TSMPSetup","fields":[
        {"name":"width","kind":"Integer","value":"640"},{"name":"height","kind":"Integer","value":"360"},
        {"name":"sampleSize","kind":"Integer","label":"Sample Size","value":"99"},{"name":"secret","kind":"String","value":"ignore-field","hidden":true}
    ]}]});
    src.insert(
        "docs/examples/controller.json".into(),
        data.to_string().into_bytes(),
    );
    let out = html(&src, Options::default());
    assert!(!out.contains("ignore-"));
    let fields = &model(&out)["fields"];
    assert_eq!(fields["sampleSize"]["value"], 8.);
    assert_eq!(fields["height"]["value"], 360.);
    assert_eq!(fields["sampleSize"]["label"], "Sample Size");
    src.insert(
        "components/panel.yml".into(),
        format!("{spec}  secret: {{}}\n").into_bytes(),
    );
    assert!(compile(&src, &Options::default())
        .err()
        .unwrap()
        .contains("missing editable field"));
    src.insert("components/panel.yml".into(), spec.into_bytes());
    src.insert(
        "docs/index.md".into(),
        PAGE.replace("6000.1.13f1", "2022.3.22f1").into_bytes(),
    );
    assert!(compile(&src, &Options::default())
        .err()
        .unwrap()
        .contains("expected Unity"));
}
