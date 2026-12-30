//! Render and edit the original source, including repeated prose and non-BMP
//! characters. Generated paragraphs consume DOM indices, never source ranges.
use tora_core::{compile, Files, Options};

#[test]
fn repeated_snippets_preserve_utf16_interactive_block_positions() {
    let panel = ":::unity-inspector\ntitle: 영상 📘\ncomponent: Camera\n:::";
    let snippet = ":::snippet ./snippets/demo.txt";
    let repeated = "반복 📗";
    let fenced = format!("```text\n{snippet}\n```");
    let text=format!("---\nid: index\n---\n# 실습 📘\n\n{repeated}\n\n{snippet}\n\n{repeated}\n\n{panel}\n\n{repeated}\n\n{snippet}\n\n{repeated}\n\n{fenced}\n");
    let raw = format!("\u{feff}{}", text.replace('\n', "\r\n"));
    let files = Files::from([
        (
            "tora.yml".to_owned(),
            b"title: Lab\ncomponents:\n  unity-inspector:\n    manifest: components/panel.yml\n"
                .to_vec(),
        ),
        (
            "components/panel.yml".into(),
            b"version: 1\nfields: {samples: {type: integer, value: 4, min: 1, max: 8}}\n".to_vec(),
        ),
        ("docs/index.md".into(), raw.as_bytes().to_vec()),
        (
            "docs/snippets/demo.txt".into(),
            format!("{repeated}\n{panel}\n{repeated}").into_bytes(),
        ),
    ]);
    let output = compile(
        &files,
        &Options {
            draft: Some(("docs/index.md".into(), raw)),
            ..Default::default()
        },
    )
    .unwrap();
    let source = text.encode_utf16().collect::<Vec<_>>();
    let ranges = output.draft["live"].as_array().unwrap();
    let expected = [
        ("yaml", None, "---\nid: index\n---"),
        ("h1", None, "# 실습 📘"),
        ("p", Some(0), repeated),
        ("source", None, snippet),
        ("p", Some(2), repeated),
        ("section", Some(3), panel),
        ("p", Some(4), repeated),
        ("source", None, snippet),
        ("p", Some(6), repeated),
        ("pre", Some(7), fenced.as_str()),
    ];
    assert_eq!(ranges.len(), expected.len(), "{ranges:?}");
    let mut previous = 0;
    for (entry, (tag, index, expected_text)) in ranges.iter().zip(expected) {
        let start = entry["start"].as_u64().unwrap() as usize;
        let end = entry["end"].as_u64().unwrap() as usize;
        assert!(start >= previous);
        assert_eq!(entry["tag"], tag);
        assert_eq!(entry["index"].as_u64(), index);
        assert_eq!(
            String::from_utf16(&source[start..end]).unwrap(),
            expected_text
        );
        previous = end;
    }
}
