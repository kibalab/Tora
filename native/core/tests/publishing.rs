//! Public metadata, crawlable output and safe replacement of a published site.
use regex::Regex;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use tora_core::{build, compile, config, publish, Files, Options, Output, Source};
use url::Url;

fn write(files: &mut Files, path: &str, content: &str) {
    files.insert(path.to_owned(), content.as_bytes().to_vec());
}

fn fixture(settings: &str) -> Files {
    let mut files = Files::new();
    write(&mut files, "tora.yml", settings);
    write(&mut files, "docs/index.md", "# Start");
    files
}

#[test]
fn unbranded_wiki_avoids_origin_icon_request() {
    for (settings, blank) in [("locale: en", true), ("locale: en\nlogo: tora", false)] {
        let output = compile(&fixture(settings), &Options::default()).unwrap();
        let html = std::str::from_utf8(&output.files["index.html"]).unwrap();
        assert_eq!(html.matches(r#"<link rel="icon""#).count(), 1);
        assert_eq!(html.contains(r#"href="data:,""#), blank);
    }
}

fn graph(html: &str) -> Value {
    let body = html
        .split_once(r#"<script type="application/ld+json">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    serde_json::from_str::<Value>(body).unwrap()["@graph"].clone()
}

fn alternates(text: &str) -> BTreeMap<String, String> {
    let mut links = BTreeMap::new();
    for m in Regex::new(r#"hreflang="([^"]+)" href="([^"]+)""#)
        .unwrap()
        .captures_iter(text)
    {
        assert!(links.insert(m[1].to_string(), m[2].to_string()).is_none());
    }
    links
}

#[test]
fn static_site_links_resolve_under_a_repository_subpath() -> Result<(), String> {
    let base = Url::parse("https://example.org/repo/").unwrap();
    let mut files =
        fixture("title: Manual\nlocale: en\nlogo: logo.svg\nredirects: {old/setup: guide/setup}\n");
    write(&mut files, "logo.svg", "<svg/>");
    write(&mut files, "docs/images/flow #1%.png", "image");
    write(
        &mut files,
        "docs/index.md",
        "# Start\n\n[Install](guide/setup.md#run)",
    );
    write(
        &mut files,
        "docs/guide/setup.md",
        "# Setup\n\n[Home](../index.md)\n\n## Run {#run}\n\n![Flow](../images/flow%20%231%25.png?rev=1)",
    );
    let site = compile(
        &files,
        &Options {
            url: Some(base.to_string()),
            ..Default::default()
        },
    )?;
    let setup = site.files.text("guide/setup/index.html")?;
    assert!(setup.contains(r#"src="../../media/current/en/images/flow%20%231%25.png?rev=1""#));
    assert!(setup.contains(r#"href="../../""#));
    assert!(site.files.text("index.html")?.contains("guide/setup/#run"));
    assert!(site
        .files
        .text("old/setup/index.html")?
        .contains("0;url=../../guide/setup/"));
    assert!(site
        .files
        .text("sitemap.xml")?
        .contains("<loc>https://example.org/repo/guide/setup/</loc>"));
    assert!(!site.files.contains_key("robots.txt"));

    // Model a plain directory-index host with no rewrite or fallback routes.
    let links = Regex::new(r#"(?:href|src)="([^"]+)""#).unwrap();
    for path in [
        "index.html",
        "guide/setup/index.html",
        "old/setup/index.html",
    ] {
        let page = base.join(path.strip_suffix("index.html").unwrap()).unwrap();
        for link in links.captures_iter(&site.files.text(path)?) {
            let target = page.join(&link[1]).unwrap();
            assert_eq!(target.origin(), base.origin());
            let local = target.path().strip_prefix(base.path()).unwrap();
            let mut filename = percent_encoding::percent_decode_str(local)
                .decode_utf8()
                .unwrap()
                .into_owned();
            if filename.is_empty() || filename.ends_with('/') {
                filename.push_str("index.html");
            }
            assert!(site.files.contains_key(&filename), "{path} → {target}");
        }
    }

    // The reader joins each search result to the current page's site.base.
    let data = setup
        .split_once(r#"<script id="kd-data" type="application/json">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    let data: Value = serde_json::from_str(data).unwrap();
    let search_root = base
        .join("guide/setup/")
        .unwrap()
        .join(data["site"]["base"].as_str().unwrap())
        .unwrap();
    assert_eq!(search_root, base);
    let index = site
        .files
        .keys()
        .find(|k| k.starts_with("assets/search-"))
        .unwrap();
    let script = site.files.text(index)?;
    assert!(setup.contains(&format!(r#"src="../../{index}""#)));
    let rows: Vec<Value> = serde_json::from_str(
        script
            .strip_prefix("window.__KD_INDEX=")
            .unwrap()
            .strip_suffix(';')
            .unwrap(),
    )
    .unwrap();
    for route in ["", "guide/setup/"] {
        let target = base.join(route).unwrap();
        assert!(rows
            .iter()
            .any(|row| search_root.join(row["url"].as_str().unwrap()).unwrap() == target));
    }
    Ok(())
}

#[test]
fn reciprocal_alternates_share_projects_editions_and_canonical_urls() -> Result<(), String> {
    let base = "https://docs.example.org/wiki/";
    let locales = "locale: ko\nlocales: {ko: {label: 한국어}, en: {label: English}, ja: {label: 日本語}}\nedition: v2\neditions: {v2: {label: v2}, v1: {label: v1}}\n";
    let mut files = fixture(&format!(
        "{locales}title: Books\nurl: {base}\nprojects: [{{path: child, slug: second}}]\n"
    ));
    write(
        &mut files,
        "child/tora.yml",
        &format!("{locales}title: Reader\nurl: https://other.invalid/\n"),
    );
    for root in ["", "child/"] {
        for (file, content) in [
            ("docs/index.md", "# 시작"),
            ("translations/en/index.md", "# Start"),
            ("translations/en/install.md", "# Install"),
            (
                "translations/ja/install.md",
                "---\nslug: setup\n---\n# インストール",
            ),
            ("editions/v1/docs/index.md", "# 과거"),
        ] {
            write(&mut files, &format!("{root}{file}"), content);
        }
    }
    let site = compile(&files, &Options::default())?;
    let xml = site.files.text("sitemap.xml")?;
    assert!(xml.contains(r#"xmlns:xhtml="http://www.w3.org/1999/xhtml""#));
    assert_eq!(site.pages.len(), 10);
    assert_eq!(xml.matches("<loc>").count(), site.pages.len());
    assert_eq!(
        site.files
            .text("second/sitemap.xml")?
            .matches("<loc>")
            .count(),
        5
    );
    for page in &site.pages {
        let path = page["url"].as_str().unwrap();
        let html = site.files.text(path)?;
        let url = format!("{base}{}", path.strip_suffix("index.html").unwrap());
        let prefix = if path.starts_with("second/") {
            format!("{base}second/")
        } else {
            base.to_owned()
        };
        let expected = if page["edition"] == "v1" {
            BTreeMap::new()
        } else if page["id"] == "install" {
            BTreeMap::from([
                (String::from("en"), format!("{prefix}en/install/")),
                (String::from("ja"), format!("{prefix}ja/setup/")),
            ])
        } else {
            BTreeMap::from([
                (String::from("ko"), prefix.clone()),
                (String::from("en"), format!("{prefix}en/")),
                (String::from("x-default"), prefix),
            ])
        };
        let row = xml
            .split("<url>")
            .find(|s| s.starts_with(&format!("<loc>{url}</loc>")))
            .unwrap();
        assert_eq!(alternates(row), expected, "{url}");
        assert_eq!(alternates(&html), expected, "{url}");
        assert!(html.contains(&format!(r#"rel="canonical" href="{url}""#)));
        assert!(html.contains(&format!(r#"property="og:url" content="{url}""#)));
        let data = graph(&html);
        assert_eq!(data[0]["url"], base);
        assert_eq!(data[1]["url"], url);
        assert_eq!(data[1]["inLanguage"], page["locale"]);
        assert_eq!(data[1]["version"], page["edition"]);
        assert_eq!(data[1]["isPartOf"]["@id"], data[0]["@id"]);
        assert!(!html.contains("other.invalid"));
    }
    Ok(())
}

#[test]
fn search_summaries_escape_metadata_and_follow_visible_breadcrumbs() -> Result<(), String> {
    let mut files = fixture(
        "title: Atlas\nurl: https://docs.example.org/\ndescription: Generic\ndocsLabel: Manual\n",
    );
    write(&mut files, "docs/index.md", "# Atlas");
    write(&mut files, "docs/start.md", "---\ngroup: Guides\norder: 1\n---\n# Start\n\n~~~txt\nnot prose\n~~~\n\nUse **the** CLI\nfor `build`.");
    write(
        &mut files,
        "docs/item.md",
        r#"---
title: 'X </script><b> & "Y"'
description: 'Use <File> & "Save"'
group: Guides
order: 2
---
Body"#,
    );
    let site = compile(&files, &Options::default())?;
    let homepage = site.files.text("index.html")?;
    assert!(homepage.contains("<title>Atlas · Manual</title>"));
    assert!(graph(&homepage)[1].get("breadcrumb").is_none());
    assert_eq!(
        graph(&site.files.text("start/index.html")?)[1]["description"],
        "Use the CLI for build."
    );
    let html = site.files.text("item/index.html")?;
    for unwanted in [
        "</script><b>",
        "hreflang=",
        "inLanguage\":",
        "\"version\":\"current\"",
    ] {
        assert!(!html.contains(unwanted), "unwanted {unwanted}");
    }
    assert!(html.contains(r#"content="Use &lt;File&gt; &amp; &quot;Save&quot;""#));
    let data = graph(&html);
    assert_eq!(data[1]["headline"], r#"X </script><b> & "Y""#);
    assert_eq!(data[1]["description"], r#"Use <File> & "Save""#);
    let trail = data[1]["breadcrumb"]["itemListElement"].as_array().unwrap();
    let targets: Vec<_> = trail
        .iter()
        .map(|v| json!([v["position"], v["item"]]))
        .collect();
    assert_eq!(
        json!(targets),
        json!([
            [1, "https://docs.example.org/"],
            [2, "https://docs.example.org/start/"],
            [3, "https://docs.example.org/item/"]
        ])
    );
    let offline = compile(
        &files,
        &Options {
            help: true,
            ..Default::default()
        },
    )?;
    let html = offline.files.text("item/index.html")?;
    for unwanted in ["rel=\"canonical\"", "ld+json", "og:url", "hreflang="] {
        assert!(!html.contains(unwanted), "offline metadata: {unwanted}");
    }
    Ok(())
}

#[test]
fn discovery_directory_contains_only_published_pages_and_stable_links() -> Result<(), String> {
    let mut files = fixture(
        r#"title: Manual
description: A manual for the map editor.
url: https://docs.example.org/
locale: ko
locales: {en: {label: English}, ko: {label: 한국어}}
edition: v2
editions: {v1: {label: Legacy}, v2: {label: Stable}}
projects: [{path: extras, slug: map, label: Map}]
redirects: {deprecated: index}
"#,
    );
    for (file, content) in [
        (
            "docs/index.md",
            "---\ndescription: 지도 편집기를 설치합니다.\n---\n# 시작\n\nBody outside the summary",
        ),
        ("docs/.private.md", "# Unpublished"),
        (
            "translations/en/index.md",
            "---\ndescription: Install the map editor.\n---\n# Start",
        ),
        ("editions/v1/docs/index.md", "# 이전 버전"),
        (
            "extras/tora.yml",
            "title: Addon\nurl: https://old.example.org/",
        ),
        ("extras/docs/index.md", "# Map tools"),
        ("extras/docs/지도.md", "# 지도"),
    ] {
        write(&mut files, file, content);
    }
    let site = compile(&files, &Options::default())?;
    assert_eq!(
        site.files.text("robots.txt")?,
        "User-agent: *\nAllow: /\n\nSitemap: https://docs.example.org/sitemap.xml\n"
    );
    assert!(!site.files.contains_key("map/robots.txt"));
    let directory = site.files.text("llms.txt")?;
    assert!(directory.starts_with("# Manual\n\n> A manual for the map editor.\n"));
    assert_eq!(
        directory
            .lines()
            .filter(|s| s.starts_with("## "))
            .collect::<Vec<_>>(),
        [
            "## Manual · 한국어 · Stable",
            "## Manual · English · Stable",
            "## Manual · 한국어 · Legacy",
            "## Map"
        ]
    );
    for expected in [
        "[시작](https://docs.example.org/): 지도 편집기를 설치합니다.",
        "[Start](https://docs.example.org/en/): Install the map editor.",
        "[지도](https://docs.example.org/map/%EC%A7%80%EB%8F%84/)",
    ] {
        assert!(directory.contains(expected), "{expected}\n{directory}");
    }
    let base = Url::parse("https://docs.example.org/").unwrap();
    let mut expected = site
        .pages
        .iter()
        .map(|p| {
            base.join(
                p["url"]
                    .as_str()
                    .unwrap()
                    .strip_suffix("index.html")
                    .unwrap(),
            )
            .unwrap()
            .to_string()
        })
        .collect::<Vec<_>>();
    let mut links = Regex::new(r"\]\(([^)]+)\)")
        .unwrap()
        .captures_iter(&directory)
        .map(|m| m[1].to_string())
        .collect::<Vec<_>>();
    links.sort();
    expected.sort();
    assert_eq!(links, expected);
    for excluded in [
        "Unpublished",
        "Body outside",
        "deprecated",
        "old.example",
        "index.html",
    ] {
        assert!(!directory.contains(excluded), "{excluded}");
    }
    assert_eq!(
        compile(&files, &Options::default())?
            .files
            .text("llms.txt")?,
        directory
    );
    Ok(())
}

fn no_discovery(site: &Output) {
    for filename in ["sitemap.xml", "robots.txt", "llms.txt"] {
        assert!(!site.files.contains_key(filename), "Unexpected {filename}");
    }
}

#[test]
fn subpaths_preserve_host_policy_and_keep_metadata_inert() -> Result<(), String> {
    let mut files = fixture("url: https://docs.example.org/manual(v2)/\ntitle: Help");
    write(
        &mut files,
        "docs/index.md",
        r#"---
title: "Help ](https://bad.example/) ["
description: |-
  First line
  ## Extra
  [hidden](https://bad.example/) <img src="malformed">
---
# Start
"#,
    );
    let public = compile(&files, &Options::default())?;
    assert!(!public.files.contains_key("robots.txt"));
    let directory = public.files.text("llms.txt")?;
    let rendered = markdown::to_html(&directory);
    assert_eq!(rendered.matches("<a ").count(), 1, "{rendered}");
    assert!(rendered.contains(r#"<a href="https://docs.example.org/manual%28v2%29/">"#));
    assert!(!rendered.contains("<h2>Extra") && !directory.contains("<img src=\"malformed\">"));
    no_discovery(&compile(
        &files,
        &Options {
            help: true,
            ..Default::default()
        },
    )?);
    no_discovery(&compile(
        &files,
        &Options {
            draft: Some(("docs/index.md".into(), "# Draft".into())),
            ..Default::default()
        },
    )?);
    write(&mut files, "tora.yml", "title: Help");
    no_discovery(&compile(&files, &Options::default())?);
    Ok(())
}

fn error<T>(result: Result<T, String>, includes: &str) {
    let message = result.err().expect("Expected publication to fail");
    assert!(
        message.contains(includes),
        "{message:?} should contain {includes:?}"
    );
}

#[test]
fn invalid_public_urls_and_discovery_collisions_leave_last_site_untouched() {
    for url in [
        "https://example.org/#x/",
        "https://username@example.org/",
        "file:///dir/",
        "https://example.org/path",
        "https://example.org/dir\nx/",
        "https://example.org/?query/",
    ] {
        error(config(&format!("url: {}", json!(url))), "absolute URL");
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dist = root.join("dist");
    let settings = root.join("tora.yml");
    let valid = "url: https://docs.example.org/";
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/index.md"), "# OK").unwrap();
    fs::write(&settings, valid).unwrap();
    let run = |opts| build(root, &dist, &opts);
    run(Options::default()).unwrap();
    let last = fs::read(dist.join("sitemap.xml")).unwrap();
    error(
        run(Options {
            url: Some("https://user@example.org/".into()),
            ..Default::default()
        }),
        "public URL",
    );
    for file in ["robots.txt", "LLMS.txt", "sitemap.xml"] {
        error(
            config(&format!("projects: [{{path: child, slug: {file}}}]")),
            "reserved project slug",
        );
        fs::write(&settings, format!("{valid}\nredirects: {{{file}: index}}")).unwrap();
        error(run(Options::default()), "conflicts with generated output");
    }
    fs::write(&settings, valid).unwrap();
    fs::create_dir(root.join("docs/robots.txt")).unwrap();
    fs::write(root.join("docs/robots.txt/nested.md"), "# Collision").unwrap();
    error(run(Options::default()), "conflicts with generated output");
    assert_eq!(fs::read(dist.join("sitemap.xml")).unwrap(), last);
}

fn save(dest: &Path, roots: &[PathBuf], text: &str) -> Result<(), String> {
    publish(
        dest,
        roots,
        &Files::from([("index.html".into(), text.as_bytes().to_vec())]),
    )
}

#[test]
fn a_failed_stage_keeps_the_old_site_and_does_not_replace_source_or_manual_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let roots = [root.to_owned()];
    let dist = root.join("dist");
    save(&dist, &roots, "before").unwrap();
    let mut broken = Files::new();
    write(&mut broken, "index.html", "broken");
    write(&mut broken, "media", "file");
    write(&mut broken, "media/child.svg", "directory");
    assert!(publish(&dist, &roots, &broken).is_err());
    assert_eq!(fs::read(dist.join("index.html")).unwrap(), b"before");
    for target in ["docs/out", "translations/ko/site", "editions/v1/site"] {
        error(save(&root.join(target), &roots, "no"), "overlaps source");
    }
    let manual = root.join("manual");
    fs::create_dir(&manual).unwrap();
    fs::write(manual.join("index.html"), "private").unwrap();
    error(save(&manual, &roots, "no"), "unmarked");
    assert_eq!(fs::read(manual.join("index.html")).unwrap(), b"private");
    save(&dist, &roots, "after").unwrap();
    assert_eq!(fs::read(dist.join("index.html")).unwrap(), b"after");
    assert!(!fs::read_dir(root).unwrap().flatten().any(|row| row
        .file_name()
        .to_string_lossy()
        .starts_with(".tora-build-")));
}

#[cfg(windows)]
#[test]
fn locked_output_preserves_the_existing_site_and_retries_a_transient_windows_lock() {
    use std::{os::windows::fs::OpenOptionsExt, thread, time::Duration};
    let tmp = tempfile::tempdir().unwrap();
    let dist = tmp.path().join("dist");
    save(&dist, &[], "before").unwrap();
    // Open a directory handle without FILE_SHARE_DELETE so the rename sees
    // the same sharing violation as a running indexer or virus scanner.
    let lock = || {
        fs::OpenOptions::new()
            .read(true)
            .share_mode(3)
            .custom_flags(0x0200_0000)
            .open(&dist)
            .unwrap()
    };
    let persistent = lock();
    assert!(save(&dist, &[], "broken").is_err());
    drop(persistent);
    assert_eq!(fs::read(dist.join("index.html")).unwrap(), b"before");
    let transient = lock();
    let release = thread::spawn(move || {
        thread::sleep(Duration::from_millis(85));
        drop(transient);
    });
    save(&dist, &[], "after").unwrap();
    release.join().unwrap();
    assert_eq!(fs::read(dist.join("index.html")).unwrap(), b"after");
}
