//! Assemble the small, known browser modules into classic scripts. Local
//! file:// documentation must work offline with no ES module loader.
use crate::{hash, Files};
use std::sync::LazyLock;

const MARK: &str = include_str!("../../../design/brand/tora-logo.svg");
pub fn wordmark() -> String {
    let svg = MARK
        .trim()
        .replace("<svg ", "<svg class=\"tora-wordmark\" ")
        .replace("aria-label=\"TORA\"", "aria-label=\"Tora\"")
        .replace("fill=\"#111317\"", "fill=\"currentColor\"");
    regex::Regex::new(" id=\"tora-[a-z]\"")
        .unwrap()
        .replace_all(&svg, "")
        .to_string()
}
pub fn favicon() -> String {
    MARK.trim().replace(
        "</title>",
        "</title><style>@media(prefers-color-scheme:dark){g{fill:#f6f7f8}}</style>",
    )
}

fn module(source: &str) -> String {
    let mut exported = vec![];
    let mut body = String::new();
    for line in source.lines() {
        if line.starts_with("import ") {
            continue;
        }
        let line = if let Some(text) = line.strip_prefix("export ") {
            let signature = text
                .strip_prefix("function ")
                .expect("only named function exports in reader scripts");
            exported.push(signature.split_once('(').unwrap().0);
            text
        } else {
            line
        };
        body.push_str(line);
        body.push('\n');
    }
    if exported.is_empty() {
        return body;
    }
    let names = exported.join(",");
    format!("const {{{names}}}=(()=>{{\n{body}\nreturn {{{names}}};\n}})();\n")
}
fn bundle(modules: &[&str], entry: &str) -> Vec<u8> {
    let mut js = String::from("(()=>{\n'use strict';\n");
    for m in modules {
        js.push_str(&module(m))
    }
    js.push_str(entry);
    js.push_str("\n})();\n");
    js.into_bytes()
}
macro_rules! web {
    ($file:literal) => {
        include_str!(concat!("../../../web/", $file))
    };
}
fn scripts() -> Files {
    let mut out = Files::new();
    let i18n = web!("i18n.js");
    out.insert(
        "reader.js".into(),
        bundle(
            &[
                i18n,
                web!("code.js"),
                web!("rank.js"),
                web!("choices.js"),
                web!("navigation.js"),
                web!("reader.js"),
                web!("search.js"),
                web!("boot.js"),
            ],
            "",
        ),
    );
    out.insert(
        "style.css".into(),
        [
            web!("theme.css"),
            web!("navigation.css"),
            web!("choices.css"),
            web!("directory.css"),
            web!("code.css"),
            web!("search.css"),
            web!("motion.css"),
        ]
        .join("\n")
        .into_bytes(),
    );
    out.insert(
        "appearance.js".into(),
        web!("appearance.js").as_bytes().to_vec(),
    );
    for (name, src, css, init) in [
        (
            "components",
            web!("components.js"),
            web!("components.css"),
            "initComponents",
        ),
        (
            "diagrams",
            web!("diagrams.js"),
            web!("diagrams.css"),
            "initDiagrams",
        ),
        (
            "tutorial",
            web!("tutorial.js"),
            web!("tutorial.css"),
            "initTutorial",
        ),
        (
            "api-demo",
            web!("api-demo.js"),
            web!("api-demo.css"),
            "initApiDemo",
        ),
    ] {
        out.insert(
            format!("{name}.js"),
            bundle(
                &[i18n, src],
                &format!("{init}(JSON.parse(document.getElementById('kd-data').textContent));"),
            ),
        );
        out.insert(format!("{name}.css"), css.as_bytes().to_vec());
    }
    out
}
pub fn reader_assets() -> &'static Files {
    static ASSETS: LazyLock<Files> = LazyLock::new(scripts);
    &ASSETS
}
pub(crate) fn add(out: &mut Files, kind: &str, ext: &str) -> String {
    let name = format!("{kind}.{ext}");
    let bytes = reader_assets().get(&name).expect("known reader asset");
    let key = format!("assets/{kind}-{}.{ext}", hash(bytes));
    out.entry(key.clone()).or_insert_with(|| bytes.to_vec());
    key
}
