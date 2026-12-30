//! Document compiler shared by the native apps, command line and browser.
mod config;
mod snippets;
pub use snippets::{snippet_language, snippet_path, snippet_paths};
mod plugin;
pub use plugin::{BuildPlugin, Document};
mod compiler;
mod discovery;
mod navigation;
mod project;
pub use project::metadata;
pub use tora_markdown::inspect as inspect_markdown;
pub mod components;
mod panels;
mod tutorial;
#[cfg(not(target_arch = "wasm32"))]
pub use compiler::build;
pub use compiler::{compile, Options, Output};
mod assets;
mod theme;
pub use assets::{favicon, reader_assets, wordmark};
fn tr<'a>(lang: &str, ko: &'a str, en: &'a str, ja: &'a str) -> &'a str {
    match lang
        .split('-')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "ko" | "und" => ko,
        "ja" => ja,
        _ => en,
    }
}
pub use config::{config, safe_part, yaml};
mod source;
#[cfg(not(target_arch = "wasm32"))]
pub use source::{publish, Disk};
pub use source::{Files, Source};
pub type Result<T> = std::result::Result<T, String>;

use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
fn hash(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))[..12].into()
}
fn s(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn array(v: &V) -> &[V] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn keys(v: &V) -> impl Iterator<Item = &str> {
    v.as_object()
        .into_iter()
        .flat_map(|m| m.keys().map(String::as_str))
}
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn encode(v: &str) -> String {
    const COMPONENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'!')
        .remove(b'~')
        .remove(b'*')
        .remove(b'\'')
        .remove(b'(')
        .remove(b')');
    percent_encoding::utf8_percent_encode(v, COMPONENT).to_string()
}
fn script_json(data: &V) -> String {
    data.to_string().replace('<', "\\u003c")
}
fn omit_null(mut data: V) -> V {
    if let Some(m) = data.as_object_mut() {
        m.retain(|_, v| !v.is_null())
    }
    data
}
fn join(a: &str, b: &str) -> String {
    if a.is_empty() {
        b.into()
    } else if b.is_empty() {
        a.into()
    } else {
        format!("{a}/{b}")
    }
}
fn parent(a: &str) -> &str {
    a.rsplit_once('/').map_or("", |p| p.0)
}
fn clean(a: &str, help: bool) -> &str {
    if help {
        a
    } else if a == "index.html" {
        ""
    } else if a.ends_with("/index.html") {
        &a[..a.len() - 10]
    } else {
        a
    }
}
fn relative(from: &str, to: &str, help: bool) -> String {
    let dir: Vec<_> = parent(from).split('/').filter(|x| !x.is_empty()).collect();
    let dest: Vec<_> = to.split('/').collect();
    let n = dir.iter().zip(&dest).take_while(|(a, b)| a == b).count();
    let path = "../".repeat(dir.len() - n) + &dest[n..].join("/");
    let out = clean(&path, help);
    if out.is_empty() {
        "./".into()
    } else {
        out.into()
    }
}

mod authoring;

mod extensions;

mod api_demo;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod live_parity;
