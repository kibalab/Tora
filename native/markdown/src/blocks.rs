use crate::{
    esc, highlight,
    page::{Page, Piece},
    tree::{plain, Node},
};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, Tag};
use regex::Regex;
use serde_json::json;
use std::{fmt::Write, sync::LazyLock};

fn automatic_anchor(title: &str) -> String {
    static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}_-]+").unwrap());
    let lower = title.to_lowercase();
    let slug = NON_WORD.replace_all(&lower, "-");
    let s = slug.trim_matches('-');
    if s.is_empty() {
        "section".into()
    } else {
        s.into()
    }
}

fn safe_anchor(name: &str) -> bool {
    static SAFE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}_-][\p{L}\p{N}._-]*$").unwrap());
    SAFE.is_match(name)
        && !name.starts_with("kd-")
        && !name.ends_with('.')
        && !matches!(
            name,
            "constructor"
                | "toString"
                | "toLocaleString"
                | "valueOf"
                | "isPrototypeOf"
                | "hasOwnProperty"
                | "propertyIsEnumerable"
                | "__proto__"
                | "__defineGetter__"
                | "__defineSetter__"
                | "__lookupGetter__"
                | "__lookupSetter__"
        )
}

fn table(
    page: &mut Page<'_>,
    piece: &mut Piece<'_>,
    rows: &[Node<'_>],
    align: &[Alignment],
) -> Result<(), String> {
    page.html.push_str("<table>\n");
    for (i, row) in rows.iter().enumerate() {
        if i == 0 {
            page.html.push_str("<thead>\n")
        } else if i == 1 {
            page.html.push_str("<tbody>\n")
        }
        page.html.push_str("<tr>\n");
        let tag = if i == 0 { "th" } else { "td" };
        for (n, cell) in row.children.iter().enumerate() {
            let style = match align.get(n) {
                Some(Alignment::Left) => " style=\"text-align:left\"",
                Some(Alignment::Center) => " style=\"text-align:center\"",
                Some(Alignment::Right) => " style=\"text-align:right\"",
                _ => "",
            };
            write!(page.html, "<{tag}{style}>").unwrap();
            piece.body(page, &plain(&cell.children, false));
            page.links
                .inline(&mut page.html, &cell.children, cell.line)?;
            writeln!(page.html, "</{tag}>").unwrap();
        }
        page.html.push_str("</tr>\n");
        if i == 0 {
            page.html.push_str("</thead>\n")
        }
    }
    if rows.len() > 1 {
        page.html.push_str("</tbody>\n")
    }
    page.html.push_str("</table>\n");
    Ok(())
}

impl Piece<'_> {
    fn heading(
        &mut self,
        page: &mut Page<'_>,
        line: usize,
        children: &[Node<'_>],
        explicit: Option<String>,
        level: usize,
    ) -> Result<&'static str, String> {
        let title = plain(children, false);
        let at = line + 1;
        let tag = ["", "h1", "h2", "h3", "h4", "h5", "h6"][level];
        if level == 1 {
            if page.has_h1 || !self.shared {
                return Err(format!("{}:{at} unexpected H1", page.links.file));
            }
            page.has_h1 = true;
            page.title.get_or_insert(title);
            return Ok(tag);
        }
        let base = explicit.clone().unwrap_or_else(|| automatic_anchor(&title));
        if !safe_anchor(&base) || (explicit.is_some() && page.anchors.get(&base).is_some()) {
            return Err(format!(
                "{}:{at} invalid or duplicate anchor {base}",
                page.links.file
            ));
        }
        let mut id = base.clone();
        let mut n = 2;
        while page.anchors.get(&id).is_some() {
            id = format!("{base}-{n}");
            n += 1;
        }
        let head = json!({"id":id,"label":title,"level":level,"when":self.when});
        if level <= 3 {
            page.headings.push(head.clone())
        }
        page.anchors[&id] = head;
        write!(page.html, "<{tag} id=\"{id}\">").unwrap();
        page.links.inline(&mut page.html, children, line)?;
        writeln!(page.html, "</{tag}>").unwrap();
        self.head = (id, title);
        if self.shared {
            page.head.clone_from(&self.head)
        }
        self.record = None;
        self.record(page);
        Ok(tag)
    }

    fn code(
        &mut self,
        page: &mut Page<'_>,
        node: &Node<'_>,
        kind: &CodeBlockKind<'_>,
    ) -> &'static str {
        static TITLE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"\btitle="([^"]*)""#).unwrap());
        static LINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{([0-9,-]+)\}").unwrap());
        let raw = node.code();
        if self.record(page)["code"] != "" {
            self.record = None;
        }
        self.record(page)["code"] = json!(raw);
        match kind {
            CodeBlockKind::Indented => {
                writeln!(page.html, "<pre><code>{}\n</code></pre>", esc(&raw)).unwrap();
            }
            CodeBlockKind::Fenced(info) => {
                let info = info.trim();
                let lang = info
                    .split(|c: char| !c.is_ascii_alphanumeric() && !"_#+.-".contains(c))
                    .next()
                    .filter(|x| !x.is_empty())
                    .unwrap_or("text");
                let title = TITLE
                    .captures(info)
                    .and_then(|c| c.get(1))
                    .map_or("", |s| s.as_str());
                let lines = LINES
                    .captures(info)
                    .and_then(|c| c.get(1))
                    .map_or("", |s| s.as_str());
                if info
                    .split_whitespace()
                    .next()
                    .is_some_and(|s| s.eq_ignore_ascii_case("mermaid"))
                {
                    page.diagrams = true;
                    page.html.push_str(&tora_diagrams::render(
                        &raw,
                        title,
                        page.locale,
                        node.line + 1,
                    ));
                    if !title.is_empty() {
                        self.body(page, title)
                    }
                    return "figure";
                }
                let html = highlight::render(&raw, lang, page.languages);
                writeln!(page.html,"<pre data-title=\"{}\" data-lines=\"{lines}\" data-lang=\"{lang}\"><code class=\"hljs language-{lang}\">{html}</code></pre>",esc(title)).unwrap();
            }
        }
        "pre"
    }

    fn paragraph(
        &mut self,
        page: &mut Page<'_>,
        nodes: &[Node<'_>],
        line: usize,
        top: bool,
    ) -> Result<(), String> {
        self.body(page, &plain(nodes, false));
        if top && self.shared && page.intro.is_empty() {
            page.intro = plain(nodes, true).trim().to_string()
        }
        page.links.inline(&mut page.html, nodes, line)
    }

    pub fn blocks(
        &mut self,
        page: &mut Page<'_>,
        nodes: &mut [Node<'_>],
        top: bool,
    ) -> Result<(), String> {
        let mut idx = 0;
        while idx < nodes.len() {
            let first = nodes[idx].line;
            if nodes[idx].is_marker() {
                let Some(list) = nodes
                    .get(idx + 1)
                    .filter(|n| matches!(n.tag(), Some(Tag::List(None))))
                else {
                    return Err(format!(
                        "{}:{} :::directory expected a bullet list",
                        page.links.file,
                        first + 1
                    ));
                };
                page.html
                    .push_str("<ul class=\"kd-directory\" role=\"list\">\n");
                for item in &list.children {
                    let body = page.links.directory_row(&mut page.html, item)?;
                    self.body(page, &body);
                }
                page.html.push_str("</ul>\n");
                if top && self.shared {
                    page.block(first, list.after, "ul")
                }
                idx += 2;
                continue;
            }
            // Tight list items have no paragraph start or end events.
            if nodes[idx].is_inline() {
                let start = idx;
                while idx < nodes.len() && nodes[idx].is_inline() {
                    idx += 1
                }
                self.paragraph(page, &nodes[start..idx], first, false)?;
                if idx < nodes.len() {
                    page.html.push('\n')
                }
                continue;
            }
            let node = &mut nodes[idx];
            let tag = match &node.event {
                Event::Start(Tag::Heading { level, id, .. }) => self.heading(
                    page,
                    node.line,
                    &node.children,
                    id.as_ref().map(ToString::to_string),
                    *level as usize,
                )?,
                Event::Start(Tag::Paragraph) => {
                    page.html.push_str("<p>");
                    self.paragraph(page, &node.children, node.line, top)?;
                    page.html.push_str("</p>\n");
                    "p"
                }
                Event::Start(Tag::HtmlBlock) if page.prepared.contains_key(&node.line) => {
                    let block = page.prepared.remove(&node.line).unwrap();
                    self.body(page, &block.text);
                    page.html.push_str(&block.html);
                    page.html.push('\n');
                    "section"
                }
                Event::Start(Tag::HtmlBlock) => {
                    // Raw HTML is literal text in Tora, including script tags.
                    let text = plain(&node.children, false);
                    let text = text.trim_end_matches('\n');
                    self.body(page, &text.replace('\n', ""));
                    if top && self.shared && page.intro.is_empty() {
                        page.intro = text.replace('\n', " ")
                    }
                    writeln!(page.html, "<p>{}</p>", esc(text)).unwrap();
                    "p"
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    if let Some(prepared) = page.prepared.remove(&node.line) {
                        self.body(page, &prepared.text);
                        page.html.push_str(&prepared.html);
                        page.html.push('\n');
                        "section"
                    } else {
                        self.code(page, node, kind)
                    }
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    page.html.push_str("<blockquote>\n");
                    self.blocks(page, &mut node.children, false)?;
                    page.html.push_str("</blockquote>\n");
                    "blockquote"
                }
                Event::Start(Tag::List(start)) => {
                    let tag = if start.is_some() { "ol" } else { "ul" };
                    if let Some(n) = start.filter(|n| *n != 1) {
                        writeln!(page.html, "<ol start=\"{n}\">").unwrap()
                    } else {
                        writeln!(page.html, "<{tag}>").unwrap()
                    }
                    self.blocks(page, &mut node.children, false)?;
                    writeln!(page.html, "</{tag}>").unwrap();
                    tag
                }
                Event::Start(Tag::Item) => {
                    page.html.push_str("<li>");
                    if node.children.first().is_some_and(|n| !n.is_inline()) {
                        page.html.push('\n')
                    }
                    self.blocks(page, &mut node.children, false)?;
                    page.html.push_str("</li>\n");
                    "li"
                }
                Event::Start(Tag::Table(align)) => {
                    table(page, self, &node.children, align)?;
                    "table"
                }
                Event::Rule => {
                    page.html.push_str("<hr>\n");
                    "hr"
                }
                _ => {
                    return Err(format!(
                        "{}:{} unsupported Markdown block",
                        page.links.file,
                        first + 1
                    ))
                }
            };
            if self.shared && top {
                page.block(first, node.after, tag)
            }
            idx += 1;
        }
        Ok(())
    }
}

/// A tolerant view of an unfinished Markdown buffer. Unlike rendering a whole
/// page, this collects every invalid anchor and does no disk access or syntax
/// highlighting. Language services can therefore index partially typed files.
pub fn inspect(body: &str, offset: usize) -> Result<serde_json::Value, String> {
    use std::collections::HashMap;
    #[derive(Default)]
    struct Metadata {
        headings: Vec<usize>,
        title: String,
        anchors: serde_json::Map<String, serde_json::Value>,
        links: Vec<serde_json::Value>,
        code: Vec<usize>,
        issues: Vec<serde_json::Value>,
        counts: HashMap<String, usize>,
    }
    fn walk(meta: &mut Metadata, nodes: &[Node<'_>]) {
        for node in nodes {
            let line = node.line;
            match node.tag() {
                Some(Tag::Heading { level, id, .. }) => {
                    let label = plain(&node.children, false);
                    if *level as usize == 1 {
                        if meta.title.is_empty() {
                            meta.title = label
                        }
                        meta.headings.push(line);
                    } else {
                        let base = id
                            .as_ref()
                            .map(ToString::to_string)
                            .unwrap_or_else(|| automatic_anchor(&label));
                        if !safe_anchor(&base) || (id.is_some() && meta.anchors.contains_key(&base))
                        {
                            meta.issues.push(json!({"line":line,"message":format!("허용되지 않거나 중복된 섹션 ID입니다. {base}")}));
                        }
                        let next = meta.counts.entry(base.clone()).or_insert(2);
                        let mut key = base.clone();
                        while meta.anchors.contains_key(&key) {
                            key = format!("{base}-{next}");
                            *next += 1;
                        }
                        meta.anchors.insert(
                            key,
                            json!({"label":label,"line":line,"level":*level as usize}),
                        );
                    }
                }
                Some(Tag::CodeBlock(_)) => meta.code.extend(line..node.after),
                Some(Tag::Link {
                    dest_url,
                    link_type,
                    ..
                }) => {
                    let email = *link_type == pulldown_cmark::LinkType::Email;
                    let href = if email {
                        format!("mailto:{dest_url}")
                    } else {
                        dest_url.to_string()
                    };
                    meta.links
                        .push(json!({"line":line,"href":href,"image":false}));
                }
                Some(Tag::Image { dest_url, .. }) => meta
                    .links
                    .push(json!({"line":line,"href":dest_url.as_ref(),"image":true})),
                _ => {}
            }
            walk(meta, &node.children)
        }
    }
    let mut metadata = Metadata::default();
    let nodes = crate::tree::parse(body, "buffer", offset)?;
    walk(&mut metadata, &nodes);
    Ok(json!({
        "title":metadata.title,"headings":metadata.headings,"anchors":metadata.anchors,
        "links":metadata.links,"code":metadata.code,"issues":metadata.issues
    }))
}
