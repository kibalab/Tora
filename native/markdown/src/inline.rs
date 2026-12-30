use super::{
    esc, topic_icon,
    tree::{plain, Node},
};
use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
use pulldown_cmark::{Event, LinkType, Tag};
use serde_json::{json, Value};
use std::fmt::Write;

// Keep already-escaped references, URLs with queries, and fragment IDs intact.
// Tokens are NUL delimited. Source NULs are replaced before parsing.
const URI: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'<')
    .add(b'>')
    .add(b'`')
    .add(b'{')
    .add(b'}')
    .add(b'|')
    .add(b'\\')
    .add(b'^');

pub(super) struct Links<'a> {
    pub file: &'a str,
    pub entries: Vec<Value>,
}

fn unsafe_protocol(href: &str) -> bool {
    let Some((scheme, _)) = href.split_once(':') else {
        return false;
    };
    matches!(
        scheme.trim().to_ascii_lowercase().as_str(),
        "javascript" | "vbscript" | "data" | "file"
    )
}

impl Links<'_> {
    fn attributes(
        &mut self,
        out: &mut String,
        url: &str,
        title: &str,
        attr: &str,
        at: usize,
    ) -> Result<(), String> {
        let line = at + 1;
        if url.is_empty() {
            return Err(format!("{}:{line} empty URL", self.file));
        }
        let href = utf8_percent_encode(url, URI).to_string();
        let external = url.starts_with("//")
            || url.split_once(':').is_some_and(|(scheme, _)| {
                matches!(
                    scheme.to_ascii_lowercase().as_str(),
                    "https" | "http" | "mailto" | "tel"
                )
            });
        if external && attr == "src" {
            return Err(format!("{}:{line} use a local image", self.file));
        }
        if external {
            write!(out, " {attr}=\"{}\"", esc(&href)).unwrap();
        } else {
            let token = format!("\0link:{}\0", self.entries.len());
            write!(out, " {attr}=\"{token}\"").unwrap();
            self.entries
                .push(json!({"href":href,"attr":attr,"line":line,"token":token,
                "download":attr=="href" && title=="download"}));
        }
        if !title.is_empty() {
            write!(out, " title=\"{}\"", esc(title)).unwrap()
        }
        if external {
            out.push_str(" rel=\"noopener noreferrer\"");
        }
        Ok(())
    }

    pub fn inline(
        &mut self,
        out: &mut String,
        nodes: &[Node<'_>],
        at: usize,
    ) -> Result<(), String> {
        for (idx, node) in nodes.iter().enumerate() {
            match &node.event {
                Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => out.push_str(&esc(t)),
                Event::Code(t) => write!(out, "<code>{}</code>", esc(t)).unwrap(),
                Event::SoftBreak => out.push('\n'),
                Event::HardBreak => out.push_str("<br>\n"),
                Event::TaskListMarker(checked) => {
                    let label = plain(&nodes[idx + 1..], false);
                    write!(out,"<input class=\"task-list-item-checkbox\" aria-label=\"{}\" type=\"checkbox\" disabled{}> ",esc(&label),if *checked{" checked"}else{""}).unwrap();
                }
                Event::Start(Tag::Link {
                    dest_url,
                    title,
                    link_type,
                    ..
                }) => {
                    if unsafe_protocol(dest_url) {
                        write!(
                            out,
                            "[{}]({})",
                            esc(&plain(&node.children, false)),
                            esc(dest_url)
                        )
                        .unwrap();
                    } else {
                        let href = if *link_type == LinkType::Email {
                            format!("mailto:{dest_url}")
                        } else {
                            dest_url.to_string()
                        };
                        out.push_str("<a");
                        self.attributes(out, &href, title, "href", at)?;
                        out.push('>');
                        self.inline(out, &node.children, at)?;
                        out.push_str("</a>");
                    }
                }
                Event::Start(Tag::Image {
                    dest_url, title, ..
                }) => {
                    if unsafe_protocol(dest_url) {
                        return Err(format!("{}:{} use a local image", self.file, at + 1));
                    }
                    out.push_str("<img");
                    self.attributes(out, dest_url, title, "src", at)?;
                    write!(out, " alt=\"{}\">", esc(&plain(&node.children, true))).unwrap();
                }
                Event::Start(tag) => {
                    let tag = match tag {
                        Tag::Strong => "strong",
                        Tag::Emphasis => "em",
                        Tag::Strikethrough => "s",
                        _ => return Err(format!("{}:{} invalid inline", self.file, at + 1)),
                    };
                    write!(out, "<{tag}>").unwrap();
                    self.inline(out, &node.children, at)?;
                    write!(out, "</{tag}>").unwrap();
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn directory_row(&mut self, out: &mut String, item: &Node<'_>) -> Result<String, String> {
        let mut nodes = item.children.as_slice();
        if nodes.len() == 1 && matches!(nodes[0].tag(), Some(Tag::Paragraph)) {
            nodes = &nodes[0].children;
        }
        let invalid = || {
            format!("{}:{} :::directory expected one link and description, e.g. - [Title](./page.md) Description",self.file,item.line+1)
        };
        let Some(link) = nodes.first() else {
            return Err(invalid());
        };
        let Some(Tag::Link {
            dest_url, title, ..
        }) = link.tag()
        else {
            return Err(invalid());
        };
        let note = &nodes[1..];
        if unsafe_protocol(dest_url)
            || dest_url.is_empty()
            || plain(&link.children, false).trim().is_empty()
            || plain(note, false).trim().is_empty()
            || link
                .children
                .iter()
                .chain(note)
                .any(|n| !n.is_inline() || n.mentions_link())
        {
            return Err(invalid());
        }
        out.push_str("<li><a");
        self.attributes(out, dest_url, title, "href", item.line)?;
        out.push('>');
        out.push_str(&topic_icon(dest_url, 20));
        out.push_str("<span class=\"kd-directory-copy\"><span class=\"kd-directory-title\">");
        self.inline(out, &link.children, item.line)?;
        out.push_str("</span><span class=\"kd-directory-note\">");
        self.inline(out, note, item.line)?;
        out.push_str("</span></span>");
        out.push_str(&topic_icon("arrow", 16));
        out.push_str("</a></li>\n");
        Ok(plain(nodes, false))
    }
}
