//! Source mapping for the local compiler. Positions in the compiler response
//! count UTF-16 units on text normalized by readPage. The file itself is never
//! normalized, and HTML is never converted back into source text.
use super::*;
use scraper::{Html, Selector};

#[derive(serde::Deserialize)]
pub(super) struct Location {
    start: usize,
    end: usize,
    tag: String,
    index: Option<usize>,
}
pub(super) struct Block {
    pub range: Range<usize>,
    pub tag: String,
    pub article: Option<Article>,
    pub measured: Option<(f32, f32, f32)>,
}
impl Block {
    pub fn new(tag: &str, range: Range<usize>) -> Self {
        Self {
            range,
            tag: tag.into(),
            article: None,
            measured: None,
        }
    }
    pub fn heading(&self) -> bool {
        matches!(self.tag.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
    }
    // A title should behave like a title even when its entire visible text
    // is selected. Keep ATX markers and explicit anchors outside the field.
    pub fn field(&self, source: &str) -> Range<usize> {
        let raw = &source[self.range.clone()];
        if !self.heading() || raw.contains(['\r', '\n']) {
            return self.range.clone();
        }
        let trimmed = raw.trim_start_matches(' ');
        let body = trimmed.trim_start_matches('#');
        if body.len() == trimmed.len() || !body.starts_with([' ', '\t']) {
            return self.range.clone();
        }
        let head = body.trim_start();
        let start = self.range.end - head.len();
        let end = if head.ends_with('}') {
            head.rsplit_once(" {#")
                .map_or(self.range.end, |(text, _)| start + text.len())
        } else {
            self.range.end
        };
        start..end
    }
}

pub(super) fn bom(text: &str) -> usize {
    text.len() - text.trim_start_matches('\u{feff}').len()
}

fn locate(source: &str, locations: Vec<Location>) -> Option<Vec<(Block, Option<usize>)>> {
    // Walk monotonically, so a page with many small paragraphs still maps in
    // linear time. Refuse overlaps, truncated surrogate pairs and dropped text.
    let (mut offset, mut byte) = (0, bom(source));
    let mut advance = |target: usize| {
        while offset < target {
            let ch = source[byte..].chars().next()?;
            byte += ch.len_utf8();
            offset += ch.len_utf16();
            if ch == '\r' && source[byte..].starts_with('\n') {
                byte += 1;
            }
        }
        (target == offset).then_some(byte)
    };
    let mut last = bom(source);
    let mut blocks = Vec::with_capacity(locations.len());
    for loc in locations {
        let start = advance(loc.start)?;
        let end = advance(loc.end)?;
        if !source[last..start].trim().is_empty() || start >= end {
            return None;
        }
        blocks.push((Block::new(&loc.tag, start..end), loc.index));
        last = end;
    }
    if !source[last..].trim().is_empty() {
        return None;
    }
    Some(blocks)
}

pub(super) fn render(source: &str, locations: Vec<Location>, doc: &Html) -> Vec<Block> {
    let Some(blocks) = locate(source, locations) else {
        return fallback(source);
    };
    let select = |q: &str| Selector::parse(q).expect("built-in live selector");
    let content: Vec<_> = doc.select(&select("#kd-content > *")).collect();
    let header = doc.select(&select(".kd-page-head")).next();
    let has_title = blocks.iter().any(|(b, _)| b.tag == "h1");
    blocks
        .into_iter()
        .map(|(mut b, index)| {
            let title = b.tag == "h1" || (b.tag == "yaml" && !has_title);
            let node = if title {
                header
            } else {
                index
                    .and_then(|i| content.get(i).copied())
                    .filter(|n| n.value().name() == b.tag)
            };
            if let Some(node) = node {
                // Only compiled, validated media and HTML enter the native viewer.
                let id = Id::new((index, &source[b.range.clone()]));
                let mut article = Article::from_element(doc, node, id);
                article.editor_mode(true);
                b.article = Some(article);
            }
            b
        })
        .collect()
}

pub(super) fn fallback(source: &str) -> Vec<Block> {
    if source.trim().is_empty() {
        Vec::new()
    } else {
        vec![Block::new("source", bom(source)..source.len())]
    }
}

pub(super) fn cursor_at(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

pub(super) fn shift(mut range: CCursorRange, delta: isize, limit: usize) -> CCursorRange {
    for pt in [&mut range.primary, &mut range.secondary] {
        pt.index = pt.index.saturating_add_signed(delta).min(limit);
    }
    range
}

impl Live {
    #[cfg(test)]
    pub(in crate::window::edit) fn accept(&mut self, source: &str, data: &Value) {
        let doc = Html::parse_document(data["html"].as_str().unwrap_or_default());
        self.receive(Prepared::new(source.to_owned(), data, &doc));
    }

    pub(in crate::window::edit) fn blur(&mut self) {
        self.active = None;
        self.composing = false;
        self.last_edit = None;
    }

    pub(super) fn refresh(&mut self, source: &str) {
        if self.mapped != source {
            // E.g. a source-view edit before the new preview is ready. Keep
            // every byte editable and never apply an earlier file's ranges.
            self.blur();
            self.blocks = fallback(source);
            self.deferred = None;
            source.clone_into(&mut self.mapped);
        }
        if let Some(prepared) = self.incoming.take() {
            if prepared.source == source {
                self.deferred = Some(prepared.blocks);
            }
        }
        if let Some(next) = self.deferred.as_mut() {
            // Keep the active text and IME selection intact while updating
            // neighbours. A split or merge under the caret waits for blur.
            if let Some(active) = &mut self.active {
                let old = &self.blocks[active.index];
                let index = next.partition_point(|b| b.range.end <= old.range.start);
                if old.range.is_empty()
                    && next
                        .get(index)
                        .is_none_or(|b| b.range.start >= old.range.start)
                {
                    next.insert(index, Block::new(&old.tag, old.range.clone()));
                } else if next.get(index).is_none_or(|b| b.range != old.range) {
                    return;
                }
                active.index = index;
            }
            self.blocks = self.deferred.take().unwrap();
        }
        if self.active.is_none() {
            self.blocks.retain(|b| !b.range.is_empty());
        }
    }

    // Accept one local edit. All adjacent ranges shift by exactly its delta,
    // independent of Unicode width, inserted line breaks or Markdown syntax.
    pub(super) fn rebase(&mut self, index: usize, source: &str) -> bool {
        let original = self.blocks[index].range.clone();
        let tail = self.mapped.len() - original.end;
        if source.len() < original.start + tail
            || !source.starts_with(&self.mapped[..original.start])
            || !source.ends_with(&self.mapped[original.end..])
        {
            return false;
        }
        let delta = source.len() as isize - self.mapped.len() as isize;
        self.deferred = None;
        self.blocks[index].range.end = source.len() - tail;
        self.blocks[index].article = None;
        self.blocks[index].measured = None;
        if let Some(active) = self.active.as_mut().filter(|a| a.index == index) {
            active.field.end = active.field.end.saturating_add_signed(delta);
            if active.field.end < active.field.start || source.get(active.field.clone()).is_none() {
                active.field = self.blocks[index].range.clone();
            }
        }
        for block in &mut self.blocks[index + 1..] {
            block.range.start = block.range.start.saturating_add_signed(delta);
            block.range.end = block.range.end.saturating_add_signed(delta);
        }
        source.clone_into(&mut self.mapped);
        true
    }

    pub(super) fn activate(&mut self, mut index: usize, focus: Focus) {
        self.blur();
        // A cancelled insertion is not a hidden Tab stop.
        for n in (0..self.blocks.len()).rev() {
            if n != index && self.blocks[n].range.is_empty() {
                self.blocks.remove(n);
                if n < index {
                    index -= 1;
                }
            }
        }
        self.active = Some(Editing {
            index,
            field: self.blocks[index].field(&self.mapped),
            focus: Some(focus),
        });
    }

    // Insert an initially empty paragraph in memory. The document only
    // changes on the first keystroke, not when the user clicks '+' or Esc.
    pub(super) fn add_after(&mut self, index: Option<usize>) {
        let at = index.map_or(0, |i| i + 1);
        let byte = index.map_or(bom(&self.mapped), |i| self.blocks[i].range.end);
        self.blocks.insert(at, Block::new("new", byte..byte));
        self.activate(at, Focus::Start);
    }

    pub(super) fn replace(&mut self, source: &mut String, text: &str) -> usize {
        let active = self.active.as_ref().unwrap();
        let i = active.index;
        let range = active.field.clone();
        let mut start = range.start;
        if !text.is_empty() && self.blocks[i].tag == "new" {
            let sep = if source.contains("\r\n") {
                "\r\n\r\n"
            } else {
                "\n\n"
            };
            let before = if i == 0 { "" } else { sep };
            let after = if i + 1 < self.blocks.len() && !source[range.end..].starts_with(sep) {
                sep
            } else {
                ""
            };
            source.replace_range(range, &format!("{before}{text}{after}"));
            start += before.len();
            self.rebase(i, source);
            let inserted = start..start + text.len();
            self.blocks[i].range = inserted.clone();
            self.blocks[i].tag = "p".into();
            self.active.as_mut().unwrap().field = inserted;
        } else {
            source.replace_range(range, text);
            self.rebase(i, source);
        }
        start
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mapped(source: &str, ranges: Value) -> Live {
        let mut live = Live::default();
        let info = json!({"live":ranges,"html":"<header class=\"kd-page-head\"><h1>Title</h1></header><article id=\"kd-content\"><p>Text</p></article>"});
        live.accept(source, &info);
        live.refresh(source);
        live
    }
    #[test]
    fn normalized_offsets_preserve_bom_crlf_yaml_anchor_and_astral_text() {
        let mut source =
            "\u{feff}---\r\nid: a\r\n---\r\n\r\n# 한🌿 {#id}\r\n\r\nText\r\n".to_owned();
        let mut live = mapped(
            &source,
            json!([
                {"start":0,"end":13,"tag":"yaml"},
                {"start":15,"end":26,"tag":"h1"},
                {"start":28,"end":32,"tag":"p","index":0}
            ]),
        );
        assert_eq!(live.blocks.len(), 3);
        live.activate(1, Focus::Start);
        assert_eq!(&source[live.active.as_ref().unwrap().field.clone()], "한🌿");
        live.replace(&mut source, "更新🐾");
        assert_eq!(
            source,
            "\u{feff}---\r\nid: a\r\n---\r\n\r\n# 更新🐾 {#id}\r\n\r\nText\r\n"
        );
        assert_eq!(&source[live.blocks[2].range.clone()], "Text");
        assert!(live.blocks[2].article.is_some());
    }

    #[test]
    fn adding_paragraph_does_not_edit_until_typing() {
        let mut source = "# A\n\nText\n".to_owned();
        let mut live = mapped(
            &source,
            json!([
                {"start":0,"end":3,"tag":"h1"},
                {"start":5,"end":9,"tag":"p","index":0}
            ]),
        );
        live.add_after(Some(0));
        assert_eq!(source, live.mapped);
        live.replace(&mut source, "한글 🌼");
        assert_eq!(source, "# A\n\n한글 🌼\n\nText\n");
        assert_eq!(&source[live.blocks[2].range.clone()], "Text");
    }

    #[test]
    fn refreshing_while_editing_and_retyping_preserve_ranges() {
        let mut source = "# A\n\nText\n".to_owned();
        let ranges = json!([
            {"start":0,"end":3,"tag":"h1"},
            {"start":5,"end":9,"tag":"p","index":0}
        ]);
        let mut live = mapped(&source, ranges.clone());
        live.activate(1, Focus::Start);
        live.replace(&mut source, "");
        live.replace(&mut source, "Next");
        assert_eq!(source, "# A\n\nNext\n");
        live.activate(0, Focus::Start);
        let draft =
            json!({"live":ranges,"html":"<article id=\"kd-content\"><p>Next</p></article>"});
        live.accept(&source, &draft);
        live.refresh(&source);
        assert!(live.blocks[1].article.is_some());
        live.replace(&mut source, "제목");
        assert_eq!(source, "# 제목\n\nNext\n");
        live.add_after(Some(0));
        live.blur();
        live.refresh(&source);
        assert_eq!(live.blocks.len(), 2);
    }

    #[test]
    fn stale_or_bad_mappings_degrade_to_editable_source() {
        let text = "📝 first\n\nsecond";
        let mut live = mapped(text, json!([{"start":0,"end":1,"tag":"p","index":0}]));
        assert_eq!(live.blocks[0].tag, "source");
        live.refresh("other");
        assert_eq!(live.blocks[0].range, 0..5);
        assert_eq!(live.mapped, "other");
    }
}
