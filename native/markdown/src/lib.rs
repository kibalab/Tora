//! Rendering and live editing share one source-aware Markdown parser.
mod blocks;
mod choices;
mod highlight;
mod icons;
mod inline;
mod live;
mod page;
mod tree;

pub use choices::requires;
pub use icons::topic_icon;
pub use page::{render, render_prepared, PreparedBlock};
use serde_json::Value;
pub use tora_diagrams::render as render_diagram;

pub struct Input<'a> {
    pub source: &'a str,
    pub body: &'a str,
    pub file: &'a str,
    pub offset: usize,
    pub config: &'a Value,
    pub front: &'a Value,
    pub locale: &'a str,
    pub draft: bool,
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\0' => out.push('\u{FFFD}'),
            _ => out.push(ch),
        }
    }
    out
}

pub use blocks::inspect;
