#![cfg(not(target_arch = "wasm32"))]
use std::{fs, path::Path};
use tora_editor_core::{publish, run_create, CreateOptions, Files, Result};

fn put(root: &Path, name: &str, data: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap()
}
fn read(dir: &Path, file: &str) -> String {
    fs::read_to_string(dir.join(file)).unwrap()
}
fn import(from: &Path, target: &Path) -> Result<()> {
    run_create(
        Some(target),
        CreateOptions {
            from: Some(from.into()),
            title: Some("Manual".into()),
            ..Default::default()
        },
        &|_| Ok(1),
    )
}
#[test]
fn readme_rewrite_preserves_links_code_and_referenced_media() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("source");
    let target = dir.path().join("site");
    let original="# Manual\n\n## Home {#home}\n\n[Start](<guides/First steps.md>)\n\n![Map][map]\n\n[map]: ./map.svg\n";
    put(&root, "README.md", original);
    let content="# Steps\n\n[Back](../README.md#home)\n[Intro][intro]\n\n[intro]: ../README.md\n\n```md\n[Back](../README.md#home)\n```\n\n`[Back](../README.md#home)`";
    put(&root, "guides/First steps.md", content);
    put(&root, "map.svg", "<svg/>");
    put(&root, "unused.txt", "keep private");
    put(&root, "node_modules/dep/README.md", "# Ignore");
    put(&root, ".drafts/private.md", "# Ignore");
    import(&root, &target).unwrap();
    assert_eq!(read(&target, "docs/index.md"), original);
    assert_eq!(read(&target, "docs/map.svg"), "<svg/>");
    assert!(!target.join("docs/unused.txt").exists());
    assert!(!target.join("docs/.drafts/private.md").exists());
    let steps = read(&target, "docs/guides/First steps.md");
    assert!(steps.contains("[Back](../index.md#home)"));
    assert!(steps.contains("[intro]: ../index.md"));
    assert_eq!(steps.matches("README.md").count(), 2);
    assert_eq!(read(&root, "README.md"), original);
    assert_eq!(read(&root, "guides/First steps.md"), content);
}
#[test]
fn single_page_follows_only_referenced_pages_and_extension_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("source");
    let target = dir.path().join("site");
    put(
        &root,
        "manual.md",
        "# Manual\n\n[Install](./setup.md)\n\n[Site](https://example.org)",
    );
    put(&root,"setup.md","[Return](manual.md)\n\n[Download](./files/read.txt)\n\n:::artifacts files/manifest.json\n\n:::snippet scripts/sample.js\n\n```\n:::snippet unsupported.txt\n```\n");
    put(&root, "other.md", "# Other");
    put(&root, "files/read.txt", "read");
    put(
        &root,
        "files/manifest.json",
        r#"{"artifacts":[{"file":"included.txt"}]}"#,
    );
    put(&root, "files/included.txt", "included");
    put(&root, "scripts/sample.js", "console.log(1)");
    import(&root.join("manual.md"), &target).unwrap();
    assert!(!target.join("docs/other.md").exists());
    assert!(read(&target, "docs/setup.md").starts_with("---\ntitle: setup"));
    assert!(read(&target, "docs/setup.md").contains("[Return](index.md)"));
    assert_eq!(read(&target, "docs/files/read.txt"), "read");
    assert_eq!(read(&target, "docs/files/included.txt"), "included");
    assert_eq!(read(&target, "docs/scripts/sample.js"), "console.log(1)");
}
#[test]
fn collection_without_home_generates_document_index() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("source");
    let target = dir.path().join("site");
    put(&root, "a.md", "# 예제");
    put(&root, "subfolder/사용법.md", "# 사용법");
    import(&root, &target).unwrap();
    let page = read(&target, "docs/index.md");
    assert!(page.contains("[a](./a.md)"));
    assert!(page.contains("[subfolder/사용법]"));
}
#[test]
fn escaping_missing_or_invalid_input_and_build_failure_leave_no_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("source");
    let target = dir.path().join("site");
    put(&root, ".private/key.txt", "unrelated");
    put(&root, "sample.exe", "unrelated");
    put(dir.path(), "elsewhere.md", "unrelated");
    for dest in [
        "missing.md",
        "./.private/key.txt",
        "../elsewhere.md",
        "%2e%2e/elsewhere.md",
        "sample.exe",
    ] {
        put(&root, "index.md", &format!("# Manual\n\n[Test]({dest})"));
        assert!(import(&root, &target.join("new")).is_err(), "{dest}");
        assert!(!target.exists());
    }
    let result = run_create(
        Some(&target),
        CreateOptions {
            yes: true,
            ..Default::default()
        },
        &|dir| {
            assert!(dir.join("docs/index.md").is_file());
            Err("compile failed".into())
        },
    );
    assert!(result.is_err());
    assert!(!target.exists());
}

#[test]
fn publishing_never_overwrites_existing_sources_or_unrelated_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "keep", "unrelated");
    let files = Files::from([
        ("docs/index.md".to_owned(), b"# Docs".to_vec()),
        ("tora.yml".to_owned(), b"schema: 1".to_vec()),
    ]);
    publish(root, &files).unwrap();
    put(root, "docs/index.md", "my content");
    assert!(publish(root, &files).is_err());
    assert_eq!(read(root, "docs/index.md"), "my content");
    assert_eq!(read(root, "keep"), "unrelated");
}

#[test]
fn imports_both_snippet_sources_with_selectors() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("source");
    let target = dir.path().join("site");
    let page = "# Render\n\n:::snippet ./snippets/frame.hlsl lines=1 compare=./snippets/old.hlsl\n";
    put(&root, "index.md", page);
    put(&root, "snippets/frame.hlsl", "float opacity = 0.5;");
    put(&root, "snippets/old.hlsl", "float opacity = 1.0;");
    put(&root, "snippets/private.hlsl", "private");
    import(&root.join("index.md"), &target).unwrap();
    assert_eq!(read(&target, "docs/index.md"), page);
    assert_eq!(
        read(&target, "docs/snippets/frame.hlsl"),
        "float opacity = 0.5;"
    );
    assert_eq!(
        read(&target, "docs/snippets/old.hlsl"),
        "float opacity = 1.0;"
    );
    assert!(!target.join("docs/snippets/private.hlsl").exists());
}
