use crate::{
    choices::{parts, requires, Part, Text},
    esc,
    inline::Links,
    live::{self, Block},
    tree::parse,
    Input,
};
use serde_json::{json, Value};
use std::fmt::Write;

/// Compiler-generated markup attached to a single source block, never read from front matter.
pub struct PreparedBlock {
    pub html: String,
    pub text: String,
}
type Prepared = std::collections::BTreeMap<usize, PreparedBlock>;

pub(super) struct Page<'a> {
    pub title: Option<String>,
    pub prepared: Prepared,
    pub intro: String,
    pub anchors: Value,
    pub headings: Vec<Value>,
    pub records: Vec<Value>,
    pub links: Links<'a>,
    pub diagrams: bool,
    pub head: (String, String),
    pub has_h1: bool,
    pub html: String,
    pub blocks: Vec<Block>,
    pub index: usize,
    pub locale: &'a str,
    pub languages: &'a Value,
}

impl<'a> Page<'a> {
    pub fn new(input: &Input<'a>) -> Self {
        Self {
            prepared: Prepared::new(),
            title: input.front["title"].as_str().map(str::to_string),
            intro: String::new(),
            anchors: json!({}),
            headings: Vec::new(),
            records: Vec::new(),
            links: Links {
                file: input.file,
                entries: vec![],
            },
            diagrams: false,
            head: Default::default(),
            has_h1: false,
            html: String::new(),
            blocks: vec![],
            index: 0,
            locale: input.locale,
            languages: &input.config["languages"],
        }
    }

    pub fn block(&mut self, line: usize, after: usize, tag: &'static str) {
        let index = (!matches!(tag, "h1" | "source")).then(|| {
            self.index += 1;
            self.index - 1
        });
        self.blocks.push(Block {
            line,
            after,
            tag,
            index,
        });
    }

    fn symbols(&mut self, front: &Value, axes: &Value) -> Result<(), String> {
        if self.records.is_empty() {
            self.records
                .push(json!({"section":"","label":"","body":"","code":"","when":{}}));
        }
        let Some(symbols) = front.get("symbols") else {
            return Ok(());
        };
        let symbol_list = symbols
            .as_array()
            .ok_or_else(|| format!("{}: expected symbols", self.links.file))?;
        for sym in symbol_list {
            let anchor = sym["anchor"].as_str().unwrap_or("");
            let heading = &self.anchors[anchor];
            let name = sym["name"].as_str().unwrap_or("");
            let kind = sym["kind"].as_str().unwrap_or("");
            if name.is_empty() || kind.is_empty() || (!anchor.is_empty() && heading.is_null()) {
                return Err(format!("{}: invalid symbol {name}", self.links.file));
            }
            let mut when = heading["when"].as_object().cloned().unwrap_or_default();
            if let Some(conditions) = sym["when"].as_object() {
                for (k, v) in conditions {
                    let Value::Object(more) = requires(axes, k, v)? else {
                        unreachable!()
                    };
                    when.extend(more);
                }
            }
            let when = Value::Object(when);
            let idx=self.records.iter().position(|r|r["section"]==anchor&&r["when"]==when).unwrap_or_else(||{
                let idx=self.records.len();
                self.records.push(json!({"section":anchor,"label":heading["label"].as_str().unwrap_or(""),"when":when,"body":"","code":""}));
                idx
            });
            let item = &mut self.records[idx];
            if item.get("symbols").is_none() {
                item["symbols"] = json!([])
            }
            item["symbols"]
                .as_array_mut()
                .unwrap()
                .push(json!({"kind":kind,"name":name}));
        }
        Ok(())
    }

    fn parse(&mut self, text: &Text<'_>, shared: bool) -> Result<(), String> {
        let mut tree = parse(text.text, self.links.file, text.line)?;
        let mut piece = Piece {
            head: self.head.clone(),
            when: &text.when,
            shared,
            record: None,
        };
        piece.blocks(self, &mut tree, true)
    }
}

pub(super) struct Piece<'a> {
    pub head: (String, String),
    pub when: &'a Value,
    pub shared: bool,
    pub record: Option<usize>,
}

impl Piece<'_> {
    pub fn record<'p>(&mut self, page: &'p mut Page<'_>) -> &'p mut Value {
        let index=*self.record.get_or_insert_with(||{
            let i=page.records.len();
            page.records.push(json!({"section":self.head.0,"label":self.head.1,"when":self.when,"body":"","code":""}));
            i
        });
        &mut page.records[index]
    }

    pub fn body(&mut self, page: &mut Page<'_>, text: &str) {
        if let Value::String(value) = &mut self.record(page)["body"] {
            value.push_str(text);
            value.push(' ');
        }
    }
}

fn label<'a>(item: &'a Value, locale: &str) -> &'a str {
    item["labels"][locale]
        .as_str()
        .filter(|v| !v.is_empty())
        .or_else(|| item["label"].as_str())
        .unwrap_or("")
}

fn use_axis<'a>(
    used: &mut Value,
    axes: &'a Value,
    key: &'a str,
    stack: &mut Vec<&'a str>,
) -> Result<(), String> {
    if used.get(key).is_some() {
        return Ok(());
    }
    if stack.len() >= 128 || stack.contains(&key) {
        return Err(format!("choice dependency cycle {key}"));
    }
    stack.push(key);
    if let Some(list) = axes[key]["dependsOn"].as_array() {
        for k in list {
            use_axis(used, axes, k.as_str().unwrap_or(""), stack)?;
        }
    }
    stack.pop();
    // The order of controls on the page is the topological dependency order.
    used[key] = json!(true);
    Ok(())
}

pub fn render(input: Input<'_>) -> Result<Value, String> {
    let body = input.body;
    render_prepared(input, Prepared::new(), body, &[])
}

/// `live_source` is the text after build plugins and before expanding
/// single-line directives. Each generated range replaces one source line.
pub fn render_prepared(
    input: Input<'_>,
    prepared: Prepared,
    live_source: &str,
    generated: &[std::ops::Range<usize>],
) -> Result<Value, String> {
    let axes = &input.config["axes"];
    let mut used = json!({});
    let mut conditions = Vec::new();
    let mut page = Page::new(&input);
    page.prepared = prepared;
    let body;
    let text = if input.body.contains('\0') {
        body = input.body.replace('\0', "\u{FFFD}");
        &body
    } else {
        input.body
    };
    for part in parts(text, input.file, axes, input.offset)? {
        let group = match part {
            Part::Shared(text) => {
                page.parse(&text, true)?;
                continue;
            }
            Part::Group(group) => group,
        };
        let key = group.key;
        let axis = &axes[key];
        let options = axis["options"]
            .as_object()
            .ok_or_else(|| format!("{}: expected choices for {key}", input.file))?;
        let first = options
            .keys()
            .next()
            .and_then(|id| group.variants.iter().find(|(v, _)| v == id));
        if let Some((_, same)) = first.filter(|(_, first)| {
            group.variants.len() == options.len()
                && group
                    .variants
                    .iter()
                    .all(|(_, s)| s.text.trim() == first.text.trim())
        }) {
            let keep = page.blocks.len();
            page.parse(
                &Text {
                    line: group.line,
                    text: same.text,
                    when: json!({}),
                },
                true,
            )?;
            page.blocks.truncate(keep);
            page.block(group.line, group.after, "source");
            continue;
        }
        use_axis(&mut used, axes, key, &mut Vec::new())?;
        let values: Vec<_> = group.variants.iter().map(|(k, _)| *k).collect();
        conditions.push(json!({"key":key,"values":values,"required":group.required}));
        page.block(group.line, group.after, "div");
        let key_html = esc(key);
        let required = if group.required { " data-required" } else { "" };
        write!(
            page.html,
            r#"<div class="kd-variants" data-group="{key_html}"{required}>"#
        )
        .unwrap();
        if axis["scope"] == "block" {
            write!(page.html, r#"<div data-control="{key_html}" hidden></div>"#).unwrap()
        }
        for (v, variant) in &group.variants {
            write!(
                page.html,
                r#"<div data-case="{}"><strong class="kd-fallback">{} · {}</strong>"#,
                esc(v),
                esc(label(axis, input.locale)),
                esc(label(&axis["options"][v], input.locale))
            )
            .unwrap();
            page.parse(variant, false)?;
            page.html.push_str("</div>");
        }
        page.html.push_str("</div>");
    }
    if let Some(line) = page.prepared.keys().next() {
        return Err(format!(
            "{}:{} component must be a standalone block",
            input.file,
            line + 1
        ));
    }
    if page.title.as_deref().is_none_or(str::is_empty) {
        return Err(format!("{}: missing title or H1", input.file));
    }
    page.symbols(input.front, axes)?;
    let blocks = input.draft.then(|| {
        live::blocks(
            input.source,
            input.offset,
            live_source,
            &page.blocks,
            generated,
        )
    });
    Ok(
        json!({"title":page.title,"intro":page.intro,"headings":page.headings,"anchors":page.anchors,
        "records":page.records,"used":used,"conditions":conditions,"diagrams":page.diagrams,
        "live":blocks,"links":page.links.entries,"html":page.html}),
    )
}
