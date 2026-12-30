//! Tokenize Python logical lines. Never import modules, execute code, include
//! initializers or interpret declaration-like text inside string literals.
use super::{
    page::{compact, plain, Page},
    Result,
};

struct Token<'a> {
    text: &'a str,
    depth: usize,
    doc: Option<&'a str>,
    spaced: bool,
}
struct Statement<'a> {
    indent: usize,
    line: usize,
    tokens: Vec<Token<'a>>,
}
struct Declaration<'a> {
    name: &'a str,
    class: bool,
    signature: String,
    end: usize,
}

fn statements(source: &str) -> Result<Vec<Statement<'_>>> {
    let mut rows: Vec<Statement> = Vec::new();
    let mut brackets = Vec::new();
    let mut i = 0;
    let mut start = 0;
    let mut line = 1;
    let mut count = 0;
    let mut fresh = true;
    while i < source.len() {
        let input = &source[i..];
        let c = input.chars().next().unwrap();
        if c == '\n' || input.starts_with("\\\n") {
            if c == '\n' && brackets.is_empty() {
                fresh = true;
            }
            i += if c == '\n' { 1 } else { 2 };
            start = i;
            line += 1;
            continue;
        }
        if c == '#' {
            i += input.find('\n').unwrap_or(input.len());
            continue;
        }
        if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        }
        count += 1;
        if count > 120000 {
            return Err(format!("line {line}: too many Python tokens"));
        }
        if fresh {
            let indent = source[start..i]
                .replace('\t', "        ")
                .encode_utf16()
                .count();
            rows.push(Statement {
                indent,
                line,
                tokens: vec![],
            });
            fresh = false;
        }
        let begin = i;
        let depth = brackets.len();
        let spaced = source[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_whitespace);
        let mut doc = None;
        if let Some(m) = re!(r#"(?i)^([rubf]{0,2})("""|'''|"|')"#).captures(input) {
            let edge = &m[2];
            i += m[0].len();
            let content = i;
            while i < source.len() && !source[i..].starts_with(edge) {
                let escape = source[i..].starts_with('\\');
                if escape {
                    i += 1;
                }
                let Some(ch) = source[i..].chars().next() else {
                    break;
                };
                if ch == '\n' {
                    if !escape && edge.len() == 1 {
                        return Err(format!("line {line}: unclosed string"));
                    }
                    start = i + 1;
                    line += 1;
                }
                i += ch.len_utf8();
            }
            if i >= source.len() {
                return Err(format!("line {line}: unclosed string"));
            }
            if !m[1].contains(['b', 'f', 'B', 'F']) {
                doc = Some(&source[content..i]);
            }
            i += edge.len();
        } else {
            let word = re!(r"^(?:[\p{L}\p{N}_\p{M}]+|->|\*\*|.)")
                .find(input)
                .ok_or_else(|| format!("line {line}: unsupported character"))?
                .as_str();
            i += word.len();
            if let Some(pos) = ["(", "[", "{"].iter().position(|s| *s == word) {
                if depth >= 64 {
                    return Err(format!("line {line}: too many nested brackets"));
                }
                brackets.push([")", "]", "}"][pos]);
            } else if matches!(word, ")" | "]" | "}") && brackets.pop() != Some(word) {
                return Err(format!("line {line}: mismatched brackets"));
            }
        }
        rows.last_mut().unwrap().tokens.push(Token {
            text: &source[begin..i],
            depth,
            doc,
            spaced,
        });
    }
    if !brackets.is_empty() {
        return Err(format!("line {line}: unclosed brackets"));
    }
    Ok(rows)
}
fn declaration<'a>(row: &Statement<'a>) -> Result<Option<Declaration<'a>>> {
    let tokens = &row.tokens;
    let at = usize::from(tokens[0].text == "async");
    let kind = tokens.get(at).map_or("", |t| t.text);
    if !matches!(kind, "def" | "class") {
        return Ok(None);
    }
    let invalid = || format!("line {}: malformed declaration", row.line);
    let name = tokens.get(at + 1).ok_or_else(invalid)?.text;
    let end = tokens
        .iter()
        .position(|t| t.depth == 0 && t.text == ":")
        .ok_or_else(invalid)?;
    if !re!(r"^[\p{L}_][\p{L}\p{N}_\p{M}]*$").is_match(name) || end < at + 2 {
        return Err(invalid());
    }
    if kind == "class" {
        return Ok(Some(Declaration {
            name,
            class: true,
            signature: format!("class {name}"),
            end,
        }));
    }
    if !tokens[at + 2..end]
        .iter()
        .any(|t| t.text == "(" && t.depth == 0)
    {
        return Err(format!("line {}: expected function parameters", row.line));
    }
    let mut signature = String::new();
    let mut hidden = false;
    for token in &tokens[..end] {
        if hidden {
            if token.depth != 1 || !matches!(token.text, "," | ")") {
                if token.depth == 1 && token.text == "lambda" {
                    return Err(format!(
                        "line {}: wrap a lambda default in parentheses",
                        row.line
                    ));
                }
                continue;
            }
            hidden = false;
        }
        if token.depth == 1 && token.text == "=" {
            signature += "=...";
            hidden = true;
            continue;
        }
        if token.spaced && !matches!(token.text, ")" | ",") && !signature.ends_with('(') {
            signature.push(' ');
        }
        signature += token.text;
    }
    Ok(Some(Declaration {
        name,
        class: false,
        signature: compact(&signature),
        end,
    }))
}

pub fn parse(page: &mut Page, source: &str, file: &str) -> Result<()> {
    page.add(format!("# {} API", plain(file)))?;
    let rows = statements(source)?;
    let mut owner = "";
    let mut indent = 0;
    for (i, row) in rows.iter().enumerate() {
        if row.indent == 0 {
            owner = "";
        } else if owner.is_empty() || row.indent != indent {
            continue;
        }
        let Some(item) = declaration(row)? else {
            continue;
        };
        if (!owner.is_empty() && item.class)
            || item.name.starts_with('_') && (owner.is_empty() || item.name != "__init__")
        {
            continue;
        }
        let next = rows.get(i + 1);
        let body = row.tokens.get(item.end + 1).or_else(|| {
            next.filter(|n| n.indent > row.indent)
                .and_then(|n| n.tokens.first())
        });
        if owner.is_empty() {
            page.section(item.name, "", 2)?;
        } else {
            page.section(&format!("{owner}.{}", item.name), "", 3)?;
        }
        page.snippet("python", &item.signature)?;
        if let Some(doc) = body.and_then(|t| t.doc) {
            for paragraph in re!(r"\n[ \t]*\n").split(doc) {
                page.add(plain(paragraph))?;
            }
        }
        if let Some(next) = next.filter(|n| item.class && n.indent > 0) {
            owner = item.name;
            indent = next.indent;
        }
    }
    Ok(())
}
