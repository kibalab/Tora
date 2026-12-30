//! Block and inline events retain source ranges. The same events drive
//! HTML, search, link validation, and the editor's block locations.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::sync::LazyLock;

pub(super) struct Node<'a> {
    pub event: Event<'a>,
    pub children: Vec<Node<'a>>,
    pub line: usize,
    pub after: usize,
}

impl Node<'_> {
    pub fn tag(&self) -> Option<&Tag<'_>> {
        match &self.event {
            Event::Start(tag) => Some(tag),
            _ => None,
        }
    }
    pub fn is_inline(&self) -> bool {
        match self.tag() {
            Some(tag) => matches!(
                tag,
                Tag::Emphasis
                    | Tag::Strong
                    | Tag::Strikethrough
                    | Tag::Link { .. }
                    | Tag::Image { .. }
            ),
            None => !matches!(self.event, Event::Rule),
        }
    }
    pub fn is_marker(&self) -> bool {
        matches!(self.tag(), Some(Tag::Paragraph))
            && self.children.len() == 1
            && matches!(&self.children[0].event, Event::Text(t) if t.trim()==":::directory")
    }
    pub fn mentions_link(&self) -> bool {
        matches!(self.tag(), Some(Tag::Image { .. } | Tag::Link { .. }))
            || self.children.iter().any(Node::mentions_link)
    }
    pub fn code(&self) -> String {
        let mut text = String::new();
        for child in &self.children {
            if let Event::Text(t) = &child.event {
                text.push_str(t);
            }
        }
        if text.ends_with('\n') {
            text.pop();
        }
        text
    }
}

pub(super) fn plain(nodes: &[Node<'_>], breaks: bool) -> String {
    fn write(out: &mut String, nodes: &[Node<'_>], breaks: bool) {
        for node in nodes {
            match &node.event {
                Event::Code(text)
                | Event::Text(text)
                | Event::InlineHtml(text)
                | Event::Html(text) => out.push_str(text),
                Event::SoftBreak | Event::HardBreak if breaks => out.push(' '),
                Event::TaskListMarker(done) => out.push_str(if *done { "[x] " } else { "[ ] " }),
                _ => write(out, &node.children, breaks),
            }
        }
    }
    let mut s = String::new();
    write(&mut s, nodes, breaks);
    s
}

pub(super) fn parse<'a>(text: &'a str, file: &str, line: usize) -> Result<Vec<Node<'a>>, String> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let mut tree = Vec::new();
    let mut parents: Vec<Node<'a>> = Vec::new();
    // Read the optional anchor directly from the heading source, before
    // Markdown can interpret underscores in an ID as emphasis.
    static SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[ \t]*\{#([^{}\s]+)\}(?:[ \t]+#+)?[ \t]*(?:\n[ \t]*[-=]+[ \t]*)?\n?$").unwrap()
    });
    let mut anchor_start = None;
    for (mut event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match &mut event {
            Event::Start(Tag::Heading { id, .. }) => {
                if let Some(c) = SUFFIX.captures(&text[range.clone()]) {
                    *id = Some(c.get(1).unwrap().as_str().into());
                    anchor_start = Some(range.start + c.get(0).unwrap().start());
                }
            }
            Event::End(TagEnd::Heading(_)) => anchor_start = None,
            _ => {
                if let Some(end) = anchor_start {
                    if range.start >= end {
                        continue;
                    }
                    if let Event::Text(t) = &mut event {
                        if range.end > end {
                            *t = text[range.start..end].into();
                        }
                    }
                }
            }
        }
        let node = if let Event::End(_) = event {
            parents.pop().expect("pulldown emits balanced tags")
        } else {
            let first = line + starts.partition_point(|&p| p <= range.start) - 1;
            let after = line + starts.partition_point(|&p| p < range.end);
            let node = Node {
                event,
                children: Vec::new(),
                line: first,
                after,
            };
            if let Event::Start(_) = node.event {
                if parents.len() >= 96 {
                    return Err(format!("{file}:{} Markdown nesting limit", first + 1));
                }
                parents.push(node);
                continue;
            }
            node
        };
        if let Some(parent) = parents.last_mut() {
            parent.children.push(node);
        } else {
            tree.push(node);
        }
    }
    Ok(tree)
}
