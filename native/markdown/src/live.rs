//! Keep offsets compatible with HTML textarea selection (UTF-16 code units).
//! The desktop editor maps these back to UTF-8 including CRLF and BOM bytes.
use serde_json::{json, Value};

pub(crate) struct Block {
    pub line: usize,
    pub after: usize,
    pub tag: &'static str,
    pub index: Option<usize>,
}

pub(crate) fn blocks(
    source: &str,
    mut offset: usize,
    body: &str,
    blocks: &[Block],
    generated: &[std::ops::Range<usize>],
) -> Vec<Value> {
    let lines: Vec<_> = source.split('\n').collect();
    let mut positions = Vec::with_capacity(lines.len() + 1);
    let mut at = 0;
    positions.push(at);
    for line in &lines {
        at += line.encode_utf16().count() + 1;
        positions.push(at)
    }
    let mut out = Vec::new();
    let mut cursor = 0;
    let mut range = |mut first: usize, mut after: usize, tag: &str, index: Option<usize>| {
        while first < after && lines[first].trim().is_empty() {
            first += 1;
        }
        while after > first && lines[after - 1].trim().is_empty() {
            after -= 1;
        }
        if first == after {
            return;
        }
        let mut block = json!({"start":positions[first],"end":positions[after]-1,"tag":tag});
        if let Some(i) = index {
            block["index"] = json!(i)
        }
        out.push(block);
    };
    if offset > 0 {
        offset = offset.min(lines.len());
        if body.is_empty() && lines.get(offset) == Some(&"---") {
            offset += 1
        }
        range(0, offset, "yaml", None);
        cursor = offset;
    }
    // A third-party build transform may rewrite arbitrary text. Keep the
    // conservative common prefix/suffix policy only for those changes.
    let before = &lines[offset..];
    let expanded: Vec<_> = body.split('\n').collect();
    let prefix = before
        .iter()
        .zip(&expanded)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = before[prefix..]
        .iter()
        .rev()
        .zip(expanded[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let delta = before.len() as isize - expanded.len() as isize;
    // Walk in render order. A generated block has a real DOM index, but
    // only its source directive is editable. Ignore any intersecting block
    // and retain the original indices of the surrounding authored blocks.
    let mut inserted = generated.iter().peekable();
    let mut extra = 0;
    for block in blocks {
        while inserted.peek().is_some_and(|range| range.end <= block.line) {
            let replaced = inserted.next().unwrap();
            extra += replaced.len().saturating_sub(1);
        }
        if inserted
            .peek()
            .is_some_and(|range| range.start < block.after)
        {
            continue;
        }
        let line = block.line.saturating_sub(extra);
        let end = block.after.saturating_sub(extra);
        let (first, after) = if end <= offset + prefix {
            (line, end)
        } else if line >= offset + expanded.len() - suffix {
            (
                line.saturating_add_signed(delta),
                end.saturating_add_signed(delta),
            )
        } else {
            continue;
        };
        if first < cursor || after > lines.len() || first >= after {
            continue;
        }
        range(cursor, first, "source", None);
        range(first, after, block.tag, block.index);
        cursor = after;
    }
    range(cursor, lines.len(), "source", None);
    out
}
