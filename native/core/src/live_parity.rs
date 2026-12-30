//! End-to-end source position regression tests across expansion and Markdown.
use crate::{array, extensions, keys, s, yaml, Files, Result, Source, V};
use std::path::Path;
use tora_markdown::{render_prepared, Input};

fn preview(files: &dyn Source, file: &str, config: &V) -> Result<V> {
    let raw = files.text(file)?;
    let source = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let (header, markdown) = source
        .strip_prefix("---\n")
        .and_then(|text| text.split_once("\n---\n"))
        .ok_or_else(|| format!("{file} needs YAML front matter"))?;
    let front = yaml(header, file)?;
    let offset = header.lines().count() + 2;
    let folder = file.rsplit_once('/').unwrap().0;
    let locale = folder.strip_prefix("translations/").unwrap_or("ko");
    let expanded = extensions::expand(files, folder, file, markdown, offset, locale, ("", config))?;
    let output = render_prepared(
        Input {
            source: &source,
            body: &expanded.text,
            file,
            offset,
            config,
            front: &front,
            locale,
            draft: true,
        },
        Default::default(),
        markdown,
        &expanded.generated,
    )?;
    Ok(output["live"].clone())
}

#[test]
fn original_text_survives_snippet_and_code_expansion() {
    let raw="\u{feff}---\r\nid: intro\r\n---\r\n\r\n# Tora 📘\r\n\r\n설명\r\n\r\n:::snippet snippets/start.rs\r\n\r\n## 日本語 {#ja}\r\n\r\n```text\r\n📘\r\n```\r\n";
    let files = Files::from([
        ("docs/index.md".into(), raw.as_bytes().to_vec()),
        ("docs/snippets/start.rs".into(), b"fn main() {}".to_vec()),
    ]);
    let actual = preview(&files, "docs/index.md", &serde_json::json!({})).unwrap();
    let source = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .encode_utf16()
        .collect::<Vec<_>>();
    let rows = array(&actual)
        .iter()
        .map(|block| {
            let start = block["start"].as_u64().unwrap() as usize;
            let end = block["end"].as_u64().unwrap() as usize;
            (
                s(&block["tag"]),
                block["index"].as_u64(),
                String::from_utf16(&source[start..end]).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let expected = [
        ("yaml", None, "---\nid: intro\n---"),
        ("h1", None, "# Tora 📘"),
        ("p", Some(0), "설명"),
        ("source", None, ":::snippet snippets/start.rs"),
        ("h2", Some(2), "## 日本語 {#ja}"),
        ("pre", Some(3), "```text\n📘\n```"),
    ];
    assert_eq!(
        rows,
        expected.map(|(tag, index, text)| (tag, index, text.to_owned()))
    );
}

// An intentionally external regression oracle. Run on the archived guide,
// never a freshly regenerated version of the new renderer's own output.
#[test]
#[ignore = "requires the original 3635c5d guide and its recorded live.json"]
fn legacy_live_54() {
    let baseline =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-results/rust-baseline-3635c5d");
    let snapshot = std::fs::read(baseline.join("live.json")).unwrap();
    let expected: V = serde_json::from_slice(&snapshot).unwrap();
    let root = std::env::var_os("TORA_LEGACY_SOURCE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| baseline.join("source"));
    let disk = crate::Disk::new(&root).unwrap();
    let config = disk.settings("").unwrap();
    assert_eq!(keys(&expected).count(), 54);
    let mut count = 0;
    let mut problems = Vec::new();
    for name in keys(&expected) {
        let path = name.replace('\\', "/");
        let data = match preview(&disk, &path, &config) {
            Ok(actual) => actual,
            Err(e) => {
                problems.push(format!("{path}: {e}"));
                continue;
            }
        };
        let actual = array(&data);
        let mut wanted = array(&expected[name]["live"]).to_vec();
        // The old editor treated the entire span between two generated
        // regions as raw source. Reconstruct its five precise UTF-16 ranges
        // from the frozen Markdown, independently of the new renderer.
        if path.ends_with("/extensions.md") {
            let whole = &wanted[34];
            assert_eq!(whole["tag"], "source");
            let source = disk
                .text(&path)
                .unwrap()
                .trim_start_matches('\u{feff}')
                .replace("\r\n", "\n")
                .encode_utf16()
                .collect::<Vec<_>>();
            let mut start = whole["start"].as_u64().unwrap() as usize;
            let end = whole["end"].as_u64().unwrap() as usize;
            let raw = String::from_utf16(&source[start..end]).unwrap();
            let parts = raw.split("\n\n").collect::<Vec<_>>();
            assert_eq!(parts.len(), 5);
            assert!(parts[0].starts_with(":::snippet ") && parts[4].starts_with(":::openapi "));
            let expected_tags = [
                ("source", None),
                ("h2", Some(33)),
                ("p", Some(34)),
                ("pre", Some(35)),
                ("source", None),
            ];
            let expanded = parts
                .iter()
                .zip(expected_tags)
                .map(|(part, (tag, index))| {
                    let stop = start + part.encode_utf16().count();
                    let mut row = serde_json::json!({"tag":tag,"start":start,"end":stop});
                    if let Some(index) = index {
                        row["index"] = serde_json::json!(index);
                    }
                    start = stop + 2;
                    row
                })
                .collect::<Vec<_>>();
            assert_eq!(start - 2, end);
            wanted.splice(34..35, expanded);
        }
        let wanted = wanted.as_slice();
        count += wanted.len();
        if actual != wanted {
            let pos = actual
                .iter()
                .zip(wanted)
                .position(|(a, b)| a != b)
                .unwrap_or(actual.len().min(wanted.len()));
            problems.push(format!(
                "{path} block {pos}, got {:?} expected {:?}",
                actual.get(pos),
                wanted.get(pos)
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    eprintln!("All {count} live positions verified against the 54 archived guide pages, including the expanded OpenAPI sections.");
}
