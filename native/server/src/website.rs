//! Build-time assembly of the official site. The standalone server ships no
//! website templates, translations, guide content or site-specific artwork.
use crate::Result;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

const ORIGIN: &str = "https://tora.kiba.red";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const LANGS: [(&str, &str); 3] = [("ko", "/"), ("en", "/en/"), ("ja", "/ja/")];
const PAGES: [(&str, &str); 3] = [
    ("home", ""),
    ("showcase", "showcase/"),
    ("releases", "releases/"),
];

fn copy_guide(source: &Path, dest: &Path) -> Result<()> {
    fs::create_dir(dest)?;
    for item in fs::read_dir(source)? {
        let item = item?;
        let kind = item.file_type()?;
        let target = dest.join(item.file_name());
        if kind.is_dir() {
            copy_guide(&item.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(item.path(), target)?;
        } else {
            return Err(
                format!("Unexpected entry in guide build: {}", item.path().display()).into(),
            );
        }
    }
    Ok(())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// Resolve tokens exactly once. Neither localized text nor example content
// is treated as a second template.
fn render(mut html: &str, tokens: &BTreeMap<String, String>) -> Result<String> {
    let mut out = String::new();
    while let Some((before, rest)) = html.split_once("{{") {
        let (key, after) = rest
            .split_once("}}")
            .ok_or("Unclosed site template token")?;
        out.push_str(before);
        out.push_str(
            tokens
                .get(key)
                .ok_or_else(|| format!("Unknown site token {key}"))?,
        );
        html = after;
    }
    Ok(out + html)
}

// The guide compiler emits self-contained sections for these examples.
// Reuse the translated HTML, control models and no-script fallbacks verbatim.
fn example(guide: &Path, page: &str, anchor: &str, marker: &str) -> Result<String> {
    let html = fs::read_to_string(guide.join(page).join("index.html"))?;
    let (_, html) = html
        .split_once(&format!("id=\"{anchor}\""))
        .ok_or_else(|| format!("Missing {page}#{anchor}"))?;
    let start = html
        .find(marker)
        .ok_or_else(|| format!("Missing {marker} in {page}"))?;
    let (section, _) = html[start..]
        .split_once("</section>")
        .ok_or("Unclosed guide example")?;
    Ok(format!("{section}</section>"))
}

fn assemble(root: &Path, guide: &Path) -> Result<()> {
    let mut tokens = BTreeMap::new();
    let logo = fs::read_to_string("design/brand/tora-logo.svg")?;
    tokens.insert("logo".into(), logo.replace("#111317", "currentColor"));
    tokens.insert("version".into(), VERSION.into());
    for line in fs::read_to_string("web/symbols.txt")?.lines() {
        let (id, path) = line.split_once(' ').ok_or("Invalid symbol")?;
        tokens.insert(format!("icon.{id}"), format!(
            r#"<svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d="{path}"/></svg>"#
        ));
    }
    let assets = root.join("site");
    fs::create_dir(&assets)?;
    fs::write(
        assets.join("tora.svg"),
        logo.replace(
            "</title>",
            "</title><style>@media(prefers-color-scheme:dark){g{fill:#f6f7f8}}</style>",
        ),
    )?;
    for source in [
        "site/site.css",
        "site/site.js",
        "site/examples.js",
        "web/appearance.js",
        "web/components.js",
        "web/components.css",
        "web/api-demo.js",
        "web/api-demo.css",
        "web/i18n.js",
    ] {
        fs::copy(source, assets.join(Path::new(source).file_name().unwrap()))?;
    }

    let labels: BTreeMap<String, [String; 3]> =
        serde_json::from_str(&fs::read_to_string("site/labels.json")?)?;
    let layout = fs::read_to_string("site/layout.html")?;
    let mut sitemap = fs::read_to_string(guide.join("sitemap.xml"))?;
    sitemap.truncate(sitemap.find("</urlset>").ok_or("Invalid guide sitemap")?);
    let mut links = String::new();
    for (index, (lang, base)) in LANGS.into_iter().enumerate() {
        let locale = guide.join(base.trim_matches('/'));
        tokens.insert("lang".into(), lang.into());
        tokens.insert("base".into(), base.into());
        tokens.insert("docs".into(), format!("/docs{base}"));
        tokens.insert(
            "downloads".into(),
            if lang == "ko" {
                "/downloads/".into()
            } else {
                format!("/downloads/?lang={lang}")
            },
        );
        tokens.insert(
            "projection".into(),
            example(
                &locale,
                "components",
                "projection",
                r#"<section class="tc-panel" data-tora-panel="#,
            )?,
        );
        tokens.insert(
            "api".into(),
            example(
                &locale,
                "api-demo",
                "try",
                r#"<section class="ka-demo" data-api-demo"#,
            )?,
        );
        for (key, values) in &labels {
            tokens.insert(key.clone(), escape(&values[index]));
        }
        for (page, slug) in PAGES {
            let path = format!("{base}{slug}");
            let url = format!("{ORIGIN}{path}");
            let target = root.join(path.trim_matches('/'));
            fs::create_dir_all(&target)?;
            let mut alternates = String::new();
            let mut languages = String::new();
            for (code, prefix) in LANGS.into_iter().chain([("x-default", "/")]) {
                alternates.push_str(&format!(
                    r#"<link rel="alternate" hreflang="{code}" href="{ORIGIN}{prefix}{slug}"/>"#
                ));
                if code != "x-default" {
                    let active = if lang == code {
                        r#" aria-current="page""#
                    } else {
                        ""
                    };
                    languages.push_str(&format!(
                        r#"<a href="{prefix}{slug}" lang="{code}" hreflang="{code}"{active}>{}</a>"#,
                        tokens[&format!("language.{code}")]
                    ));
                }
            }
            let xml = alternates.replace("<link ", "<xhtml:link ");
            sitemap.push_str(&format!("<url><loc>{url}</loc>{xml}</url>\n"));
            let title = tokens[&format!("{page}.title")].clone();
            let metadata = serde_json::json!({
                "@context":"https://schema.org",
                "@type":"WebPage",
                "name":labels[&format!("{page}.title")][index],
                "url":url,
                "inLanguage":lang,
                "isPartOf":{"@type":"WebSite","url":format!("{ORIGIN}/"),"name":"Tora"}
            });
            tokens.insert(
                "metadata".into(),
                metadata.to_string().replace('<', "\\u003c"),
            );
            links.push_str(&format!("- [{title}]({url})\n"));
            tokens.insert("title".into(), title);
            tokens.insert(
                "description".into(),
                tokens[&format!("{page}.description")].clone(),
            );
            tokens.insert("page".into(), page.into());
            tokens.insert("url".into(), url);
            tokens.insert("alternates".into(), alternates);
            tokens.insert("languages".into(), languages);
            let body = fs::read_to_string(format!("site/{page}.html"))?;
            let html = render(&layout.replace("{{body}}", &body), &tokens)?;
            let html = html.replace(
                &format!(r#"href="{path}" data-nav"#),
                &format!(r#"href="{path}" aria-current="page" data-nav"#),
            );
            fs::write(target.join("index.html"), html)?;
        }
    }
    fs::write(root.join("sitemap.xml"), sitemap + "</urlset>\n")?;
    fs::write(
        root.join("llms.txt"),
        fs::read_to_string(guide.join("llms.txt"))? + "\n## Tora\n\n" + &links,
    )?;
    fs::write(
        root.join("robots.txt"),
        format!("User-agent: *\nAllow: /\n\nSitemap: {ORIGIN}/sitemap.xml\n"),
    )?;
    Ok(())
}

pub fn prepare(args: Vec<OsString>) -> Result<()> {
    let [guide, flag, output] = args.as_slice() else {
        return Err("Usage: tora-server --prepare-site GUIDE --output NEW_DIR".into());
    };
    if flag != "--output" || output.is_empty() || guide.is_empty() {
        return Err("Expected --prepare-site GUIDE --output NEW_DIR".into());
    }
    let guide = PathBuf::from(guide);
    let root = PathBuf::from(output);
    if !fs::symlink_metadata(&guide)?.is_dir()
        || guide.join("tora.yml").exists()
        || fs::read(guide.join(".tora-output")).as_deref().ok() != Some(b"Tora v1\n")
        || !guide.join("index.html").is_file()
        || !fs::read_to_string(guide.join("sitemap.xml"))?
            .contains(&format!("<loc>{ORIGIN}/docs/</loc>"))
    {
        return Err("Expected the built official guide for https://tora.kiba.red/docs/".into());
    }
    let pages: Vec<Value> = serde_json::from_str(&fs::read_to_string(guide.join("pages.json"))?)?;
    let mut legacy = String::new();
    for page in pages {
        let url = page["url"].as_str().ok_or("Invalid pages.json entry")?;
        if matches!(url, "index.html" | "en/index.html" | "ja/index.html") {
            continue;
        }
        let slug = url
            .strip_suffix("/index.html")
            .ok_or("Expected a guide page")?;
        if slug.split('/').any(str::is_empty)
            || !slug
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-/".contains(&b))
        {
            return Err(format!("Invalid official guide slug: {slug}").into());
        }
        legacy += slug;
        legacy.push('\n');
    }
    if legacy.is_empty() {
        return Err("Missing guide pages".into());
    }
    if let Some(parent) = root.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(&root)
        .map_err(|e| format!("Expected a new output directory {}: {e}", root.display()))?;
    if root.canonicalize()?.starts_with(guide.canonicalize()?) {
        fs::remove_dir(&root)?;
        return Err("The website must be built outside the guide directory".into());
    }
    let docs = root.join("docs");
    copy_guide(&guide, &docs)?;
    assemble(&root, &docs)?;
    fs::write(root.join(".tora-site"), legacy)?;
    println!("Built Tora website and guide at {}", root.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_tokens_once_and_rejects_missing_labels() {
        let tokens = BTreeMap::from([("example".to_owned(), "{{literal}}".to_owned())]);
        assert_eq!(
            render("<pre>{{example}}</pre>", &tokens).unwrap(),
            "<pre>{{literal}}</pre>"
        );
        assert!(render("{{missing}}", &tokens).is_err());
        assert!(render("{{example", &tokens).is_err());
    }
}
