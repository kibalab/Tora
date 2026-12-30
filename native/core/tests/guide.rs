//! End-to-end compiler contracts. The optional migration audit also compares
//! both outputs with the frozen 0.10.1 reference worktree, without a JS engine.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tora_core::{compile, Disk, Files, Options, Source};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}
fn data(bytes: &[u8]) -> Value {
    let html = std::str::from_utf8(bytes).unwrap();
    let text = html
        .split_once(r#"<script id="kd-data" type="application/json">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    serde_json::from_str(text).unwrap()
}
#[test]
fn guide_in_three_languages_and_both_targets() -> Result<(), String> {
    let source = Disk::new(&root())?;
    let originals = source.documents("docs")?;
    let count = originals.len();
    assert!(count > 0);
    let relative = |folder: &str| -> Result<std::collections::BTreeSet<String>, String> {
        Ok(source
            .documents(folder)?
            .iter()
            .map(|name| name[folder.len() + 1..].to_owned())
            .collect())
    };
    for folder in ["translations/en", "translations/ja"] {
        assert_eq!(
            relative("docs")?,
            relative(folder)?,
            "untranslated file in {folder}"
        );
    }
    for help in [true, false] {
        let site = compile(
            &source,
            &Options {
                help,
                mdx: true,
                studio: true,
                downloads: true,
                ..Default::default()
            },
        )?;
        let pages = json(&site.files["pages.json"]);
        assert!(site
            .files
            .text("assets/tora-license.txt")?
            .contains("KIBA_Labs"));
        let pages = pages.as_array().unwrap();
        assert_eq!(pages.len(), count * 3);
        let ids = |lang: &str| {
            pages
                .iter()
                .filter(|p| p["locale"] == lang)
                .map(|p| p["id"].as_str().unwrap().to_owned())
                .collect::<std::collections::BTreeSet<_>>()
        };
        let expected = ids("ko");
        assert_eq!(expected.len(), count);
        assert_eq!(ids("en"), expected);
        assert_eq!(ids("ja"), expected);
        assert!(pages.iter().all(|p| p["id"] != "layouts"));
        assert!(!site
            .files
            .keys()
            .any(|path| path.starts_with("shared/layouts/")));
        for page in pages {
            let url = page["url"].as_str().unwrap();
            let bytes = &site.files[url];
            let view = data(bytes);
            assert_eq!(view["page"]["id"], page["id"]);
            assert_eq!(view["page"]["edition"], env!("CARGO_PKG_VERSION"));
            assert_eq!(view["site"]["lang"], page["locale"]);
            assert_eq!(view["pages"].as_array().unwrap().len(), count);
            assert_eq!(view["locales"].as_array().unwrap().len(), 3);
            assert_eq!(view["editions"].as_array().unwrap().len(), 1);
            let html = std::str::from_utf8(bytes).unwrap();
            assert!(
                html.contains("kd-progress") && html.contains("kd-content") && !html.contains('\0')
            );
            assert_eq!(html.contains("rel=\"canonical\""), !help);
            assert_eq!(html.contains("href=\"/studio/\""), !help);
            assert_eq!(html.contains("href=\"/downloads/"), !help);
            assert_eq!(html.matches("class=\"kd-pop kd-switch\"").count(), 1);
            assert!(!html.contains("data-switch=\"edition\""));
        }
        let map = json(&site.files["help-map.json"]);
        assert_eq!(map["topics"]["guide.start"], "index.html#create");
        // The parent site owns robots.txt when the guide lives under /docs/.
        assert!(!site.files.contains_key("robots.txt"));
        for key in ["sitemap.xml", "llms.txt"] {
            assert_eq!(site.files.contains_key(key), !help)
        }
        if help {
            assert_eq!(site.reader["pages"].as_array().unwrap().len(), pages.len());
            assert_eq!(site.reader["pages"][0]["url"], "index.html")
        }
    }
    Ok(())
}

#[test]
fn optional_features_hidden_and_drafts_isolated() -> Result<(), String> {
    let mut files = Files::new();
    files.insert(
        "docs/index.md".into(),
        "# Hello\n\n[Second](second.md)\n".as_bytes().to_vec(),
    );
    files.insert(
        "docs/second.md".into(),
        "# Second\n\n## Page".as_bytes().to_vec(),
    );
    let web = compile(&files, &Options::default())?;
    let html = std::str::from_utf8(&web.files["index.html"]).unwrap();
    assert!(!html.contains("kd-switch") && !html.contains("kd-projects"));
    assert!(html.contains("href=\"second/\""));
    let draft = compile(
        &files,
        &Options {
            help: true,
            draft: Some(("docs/index.md".into(), "# Test\n\n안녕 🦀".into())),
            ..Default::default()
        },
    )?;
    assert_eq!(draft.draft["url"], "index.html");
    assert_eq!(draft.draft["pages"]["second/index.html"], "docs/second.md");
    assert!(!draft.files.contains_key("second/index.html"));
    assert!(files.text("docs/index.md")?.starts_with("# Hello"));
    Ok(())
}
#[test]
fn multi_project_and_anchor_validation() -> Result<(), String> {
    let mut files = Files::new();
    for (name, value) in [
        (
            "tora.yml",
            "title: Parent\nprojects: [{path: manual, slug: child}]\nprojectPosition: 1\n",
        ),
        (
            "manual/docs/index.md",
            "# Child\n\n## Introduction {#intro}",
        ),
        (
            "docs/index.md",
            "# Parent\n\n[Read](#intro)\n\n## Introduction {#intro}\n",
        ),
    ] {
        files.insert(name.into(), value.as_bytes().to_vec());
    }
    let result = compile(&files, &Options::default())?;
    let child = data(&result.files["child/index.html"]);
    assert_eq!(child["site"]["projects"][0]["label"], "Child");
    assert_eq!(child["site"]["projects"][1]["url"], "../");
    files.insert(
        "docs/index.md".into(),
        b"# Parent\n\n[Fail](#lost)".to_vec(),
    );
    assert!(compile(&files, &Options::default())
        .err()
        .unwrap()
        .contains("missing section"));
    Ok(())
}

#[test]
#[ignore = "requires the original guide and the two 3635c5d output snapshots"]
fn compare_legacy_sites() -> Result<(), String> {
    let base = root().join("test-results/rust-baseline-3635c5d");
    let original = base.join("source");
    let source = Disk::new(if original.exists() { original } else { root() }.as_path())?;
    let mut differences = vec![];
    for mode in ["web", "help"] {
        let help = mode == "help";
        let reference = base.join(mode);
        let site = compile(
            &source,
            &Options {
                help,
                mdx: help,
                studio: !help,
                downloads: !help,
                ..Default::default()
            },
        )?;
        let target = root()
            .join("test-results")
            .join(format!("rust-comparison-{mode}"));
        tora_core::publish(&target, &[source.root().into()], &site.files)?;
        for name in ["pages.json", "help-map.json"] {
            let expected = json(&fs::read(reference.join(name)).unwrap());
            let actual = json(&site.files[name]);
            if actual != expected {
                differences.push(format!("{mode}/{name}"))
            }
        }
        if !help {
            for name in ["robots.txt", "sitemap.xml", "llms.txt"] {
                if fs::read(reference.join(name)).unwrap() != site.files[name] {
                    differences.push(name.to_owned())
                }
            }
        }
        fn search_records(bytes: &[u8]) -> (String, Value) {
            let raw = std::str::from_utf8(bytes)
                .unwrap()
                .strip_prefix("window.__KD_INDEX=")
                .unwrap()
                .strip_suffix(';')
                .unwrap();
            let data: Value = serde_json::from_str(raw).unwrap();
            (data[0]["locale"].as_str().unwrap().to_owned(), data)
        }
        let expected: std::collections::BTreeMap<_, _> = fs::read_dir(reference.join("assets"))
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().starts_with("search-"))
            .map(|f| search_records(&fs::read(f.path()).unwrap()))
            .collect();
        let actual: std::collections::BTreeMap<_, _> = site
            .files
            .iter()
            .filter(|(k, _)| k.starts_with("assets/search-"))
            .map(|(_, bytes)| search_records(bytes))
            .collect();
        if expected != actual {
            differences.push(format!("{mode} search index"))
        }
        for p in &site.pages {
            let url = p["url"].as_str().unwrap();
            let mut expected = data(&fs::read(reference.join(url)).unwrap());
            // Every page in the frozen guide had exactly one named group.
            // The new path must be the one-element projection of that group.
            for key in ["page", "pages"] {
                let add_path = |entry: &mut Value| {
                    let group = entry["group"]
                        .as_str()
                        .filter(|x| !x.is_empty())
                        .unwrap()
                        .to_owned();
                    entry["navPath"] = serde_json::json!([group]);
                };
                if key == "page" {
                    add_path(&mut expected[key]);
                } else {
                    expected[key]
                        .as_array_mut()
                        .unwrap()
                        .iter_mut()
                        .for_each(add_path);
                }
            }
            let actual = data(&site.files[url]);
            for key in expected.as_object().unwrap().keys() {
                if actual[key] != expected[key] {
                    differences.push(format!("{mode}/{url} {key}"))
                }
            }
        }
    }
    assert!(differences.is_empty(), "{differences:?}");
    Ok(())
}
