//! Restricted MDX is a source transformation, never an executable language.
//! Reuse original slices to keep whitespace, fenced examples and Unicode intact.
use crate::Result;
use markdown::{
    mdast::{AttributeContent, AttributeValue, Node},
    message::Place,
    MdxSignal, ParseOptions,
};
use regex::Regex;
use std::sync::LazyLock;

pub(crate) fn prepare(body: &str, file: &str, offset: usize) -> Result<String> {
    let mut options = ParseOptions::mdx();
    // Mark imports/exports as ESM to reject them below rather than letting
    // the parser treat them as ordinary Markdown paragraphs.
    options.mdx_esm_parse = Some(Box::new(|_| MdxSignal::Ok));
    let tree = markdown::to_mdast(body, &options).map_err(|e| {
        let line = match e.place.as_deref() {
            Some(Place::Position(p)) => p.start.line,
            Some(Place::Point(p)) => p.line,
            None => 1,
        };
        format!("{file}:{} {}", offset + line, e.reason)
    })?;
    visit(&tree, body, file, offset, 0)
}

fn visit(node: &Node, body: &str, file: &str, offset: usize, depth: usize) -> Result<String> {
    let pos = node
        .position()
        .ok_or_else(|| format!("{file}: unsupported MDX position"))?;
    let fail = |reason: &str| format!("{file}:{} {reason}", offset + pos.start.line);
    if depth > 96 {
        return Err(fail("MDX nesting limit"));
    }
    let component = match node {
        Node::MdxJsxFlowElement(el) => Some((el.name.as_deref(), el.attributes.as_slice(), true)),
        Node::MdxJsxTextElement(el) => Some((el.name.as_deref(), el.attributes.as_slice(), false)),
        Node::MdxFlowExpression(_) | Node::MdxTextExpression(_) | Node::MdxjsEsm(_) => {
            return Err(fail("MDX expressions and modules are disabled"))
        }
        _ => None,
    };
    let children = node.children().map_or(&[][..], Vec::as_slice);
    let mut cursor = pos.start.offset;
    let mut result = String::new();
    let mut title = "";
    if let Some((name, attrs, _)) = component {
        if !matches!(name, Some("Note" | "Key")) {
            return Err(fail(&format!(
                "unsupported MDX component {}",
                name.unwrap_or("")
            )));
        }
        let Some(first) = children.first().and_then(Node::position) else {
            return Err(fail("component content required"));
        };
        let invalid = || fail("only literal Note titles are supported");
        match attrs {
            [] => {}
            [AttributeContent::Property(p)] if p.name == "title" && name == Some("Note") => {
                let Some(AttributeValue::Literal(value)) = &p.value else {
                    return Err(invalid());
                };
                title = value;
            }
            _ => return Err(invalid()),
        }
        cursor = first.start.offset;
    }
    for child in children {
        let position = child
            .position()
            .ok_or_else(|| fail("unsupported MDX position"))?;
        result += body
            .get(cursor..position.start.offset)
            .ok_or_else(|| fail("invalid MDX range"))?;
        result += &visit(child, body, file, offset, depth + 1)?;
        cursor = position.end.offset;
    }
    let Some((name, _, flow)) = component else {
        result += body
            .get(cursor..pos.end.offset)
            .ok_or_else(|| fail("invalid MDX range"))?;
        return Ok(result);
    };
    if name == Some("Key") {
        if !matches!(children, [Node::Text(_)]) || result.contains(['\n', '`']) {
            return Err(fail("Key needs plain text"));
        }
        return Ok(format!("`{result}`"));
    }
    if !flow {
        return Err(fail("Note must be a block"));
    }
    static TITLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\p{L}\p{N} ._-]{1,80}$").unwrap());
    if !title.is_empty() && !TITLE.is_match(title) {
        return Err(fail("invalid Note title"));
    }
    let mut quote = if title.is_empty() {
        String::new()
    } else {
        format!("> **{title}**\n>\n")
    };
    quote += "> ";
    quote += &result.replace('\n', "\n> ");
    Ok(quote)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mdx_only_expands_literal_note_and_key() {
        let source="# 팁 📘\n\n<Note title=\"키\">\n\nPress <Key>Ctrl+K</Key> to search.\n\n</Note>\n\n~~~/\n{1}\n~~~";
        assert_eq!(
            prepare(source, "tips.mdx", 0).unwrap(),
            "# 팁 📘\n\n> **키**\n>\n> Press `Ctrl+K` to search.\n\n~~~/\n{1}\n~~~"
        );
        for bad in [
            "{1+2}",
            "import X from './module'",
            "export const x = true",
            "<Key onClick={demo}>Ctrl</Key>",
            "<Other>Hi</Other>",
            "<Key>**bad**</Key>",
            "<Key />",
        ] {
            let result = prepare(&format!("# T\n\n{bad}"), "tips.mdx", 3).unwrap_err();
            assert!(result.starts_with("tips.mdx:6 "), "{bad} {result}");
        }
    }
}
