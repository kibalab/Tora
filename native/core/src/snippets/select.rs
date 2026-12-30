//! Excerpt selectors for line ranges, nested regions, braced declarations and
//! Python suites. Never execute, import, or run a compiler over a source file.
use super::{Request, Result};
use regex::Regex;
use std::sync::LazyLock;

pub(super) fn excerpt(text: &str, lang: &str, request: &Request<'_>) -> Result<String> {
    if let Some(range) = request.get("lines") {
        let rows: Vec<_> = text.lines().collect();
        let (first, last) = range.split_once('-').unwrap_or((range, range));
        let parse = |s: &str| {
            s.parse::<usize>()
                .ok()
                .filter(|n| *n > 0 && *n <= rows.len())
                .ok_or_else(|| format!("lines={range} outside 1..{}", rows.len()))
        };
        let (a, b) = (parse(first)?, parse(last)?);
        if a > b {
            return Err("expected increasing line numbers".into());
        }
        return Ok(rows[a - 1..b].join("\n"));
    }
    if let Some(name) = request.get("region") {
        return region(text, name);
    }
    let mut class = request.get("class");
    let mut method = request.get("method");
    if let Some((owner, name)) = method.and_then(|v| v.rsplit_once('.')) {
        if class.is_some() && class != Some(owner) {
            return Err("conflicting class and method names".into());
        }
        class = Some(owner);
        method = Some(name);
    }
    if class.is_none() && method.is_none() {
        return Ok(text.strip_suffix('\n').unwrap_or(text).to_owned());
    }
    for name in [class, method].into_iter().flatten() {
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(format!("invalid declaration name {name}"));
        }
    }
    let python = lang == "python";
    let masked = mask(text, python);
    let mut result = text;
    let mut view = masked.as_str();
    for (kind, name) in [("class", class), ("method", method)] {
        let Some(name) = name else { continue };
        let (start, end) = if python {
            suite(view, kind, name)?
        } else {
            braced(view, kind, name)?
        };
        result = &result[start..end];
        view = &view[start..end];
    }
    Ok(dedent(result))
}

fn dedent(raw: &str) -> String {
    let n = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(indent)
        .min()
        .unwrap_or(0);
    raw.lines()
        .map(|l| &l[indent(l).min(n)..])
        .collect::<Vec<_>>()
        .join("\n")
}
fn indent(s: &str) -> usize {
    s.bytes().take_while(|b| matches!(b, b' ' | b'\t')).count()
}

fn region(text: &str, name: &str) -> Result<String> {
    static MARKER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^\s*(?://\s*)?#\s*(?:pragma\s+)?(region|endregion)\b(.*)$").unwrap()
    });
    let mut stack = vec![];
    let mut result = None;
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        if let Some(c) = MARKER.captures(line.trim_end()) {
            if c[1].eq_ignore_ascii_case("region") {
                stack.push((c[2].trim() == name, end));
            } else if let Some((true, begin)) = stack.pop() {
                if result.is_some() {
                    return Err(format!("ambiguous region {name}"));
                }
                result = Some(dedent(&text[begin..start]));
            }
        }
        start = end;
    }
    if stack.iter().any(|(matching, _)| *matching) {
        return Err(format!("unclosed region {name}"));
    }
    result.ok_or_else(|| format!("missing region {name}"))
}

/// Replace comments and literals with spaces while preserving byte offsets,
/// line breaks, and all punctuation outside them.
fn mask(text: &str, python: bool) -> String {
    let input = text.as_bytes();
    let mut result = input.to_vec();
    let mut i = 0;
    while i < input.len() {
        let start = i;
        let rest = &input[i..];
        if python && input[i] == b'#' || !python && rest.starts_with(b"//") {
            i += rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
        } else if !python && rest.starts_with(b"/*") {
            i += rest[2..]
                .windows(2)
                .position(|p| p == b"*/")
                .map_or(rest.len(), |n| n + 4);
        } else if matches!(input[i], b'"' | b'\'' | b'`') {
            let quote = input[i];
            let width = if rest.starts_with(&[quote; 3]) { 3 } else { 1 };
            let delimiter = &input[i..i + width];
            let verbatim = i > 0 && input[i - 1] == b'@' && quote == b'"';
            i += width;
            while i < input.len() {
                if verbatim && input[i..].starts_with(b"\"\"") {
                    i += 2;
                    continue;
                }
                if input[i..].starts_with(delimiter) {
                    i += width;
                    break;
                }
                if !verbatim && width == 1 && quote != b'`' && input[i] == b'\n' {
                    break;
                }
                let skip = if input[i] == b'\\' && !verbatim { 2 } else { 1 };
                i = (i + skip).min(input.len());
            }
        } else {
            i += 1;
            continue;
        }
        for b in &mut result[start..i] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    }
    String::from_utf8(result).expect("masking only whole tokens preserves UTF-8")
}

fn unique(matches: &[(usize, usize)], kind: &str, name: &str) -> Result<(usize, usize)> {
    match matches {
        [] => Err(format!("missing {kind} {name}")),
        [one] => Ok(*one),
        _ => Err(format!(
            "ambiguous {kind} {name}, select a class, region or line range"
        )),
    }
}
fn suite(masked: &str, kind: &str, name: &str) -> Result<(usize, usize)> {
    static DECL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?m)^[ \t]*(?:async[ \t]+)?(class|def)[ \t]+(\w+)\b").unwrap()
    });
    let keyword = if kind == "class" { "class" } else { "def" };
    let mut found = vec![];
    for c in DECL.captures_iter(masked) {
        if &c[1] != keyword || &c[2] != name {
            continue;
        }
        let start = c.get(0).unwrap().start();
        let pad = indent(&masked[start..]);
        let mut end = start;
        let mut depth = 0i32;
        let mut header = true;
        for line in masked[start..].split_inclusive('\n') {
            if end > start
                && !header
                && depth == 0
                && !line.trim().is_empty()
                && indent(line) <= pad
            {
                break;
            }
            for b in line.bytes() {
                match b {
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth -= 1,
                    b':' if depth == 0 => header = false,
                    _ => {}
                }
            }
            end += line.len();
        }
        if header {
            return Err(format!("incomplete {kind} {name}"));
        }
        found.push((start, end));
        if found.len() > 1 {
            break;
        }
    }
    unique(&found, kind, name)
}

fn closing(text: &str, open: usize, left: u8, right: u8) -> Option<usize> {
    let mut depth = 0;
    for (i, b) in text.bytes().enumerate().skip(open) {
        if b == left {
            depth += 1;
        }
        if b == right {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}
fn braced(text: &str, kind: &str, name: &str) -> Result<(usize, usize)> {
    let class = kind == "class";
    let pattern = if class {
        format!(
            r"\b(?:class|interface|record|struct|enum|impl)\s+{}\b",
            regex::escape(name)
        )
    } else {
        format!(r"\b{}\s*(?:<[^;{{}}()<>]+>\s*)?\(", regex::escape(name))
    };
    let signature = Regex::new(&pattern).map_err(|e| e.to_string())?;
    let mut found = vec![];
    for m in signature.find_iter(text) {
        let start = text[..m.start()]
            .rfind(['\n', ';', '{', '}'])
            .map_or(0, |i| i + 1);
        let prefix = text[start..m.start()].trim_end();
        let end = if class {
            // "where T : class" is a generic constraint, not a declaration.
            if prefix.ends_with(':') {
                continue;
            }
            let Some(pos) = text[m.end()..].find(['{', ';', '}']).map(|i| i + m.end()) else {
                continue;
            };
            if text.as_bytes()[pos] != b'{' {
                continue;
            }
            closing(text, pos, b'{', b'}').map(|i| i + 1)
        } else {
            if prefix.ends_with(['.', ':', '=', '(', '!'])
                || prefix
                    .split_whitespace()
                    .last()
                    .is_some_and(|v| matches!(v, "new" | "return" | "throw" | "await" | "yield"))
            {
                continue;
            }
            let Some(close) = closing(text, m.end() - 1, b'(', b')') else {
                continue;
            };
            let suffix = text[close + 1..].trim_start();
            let pos = text.len() - suffix.len();
            if let Some(body) = suffix.strip_prefix("=>") {
                body.find(';').map(|n| pos + 2 + n + 1)
            } else {
                let brace = if suffix.starts_with('{') {
                    pos
                } else if suffix.starts_with([':', '-'])
                    || suffix.starts_with("where ")
                    || suffix.starts_with("const")
                    || suffix.starts_with("throws ")
                {
                    let Some(next) = suffix.find([';', '{', '}']) else {
                        continue;
                    };
                    if suffix.as_bytes()[next] != b'{' {
                        continue;
                    }
                    pos + next
                } else {
                    continue;
                };
                closing(text, brace, b'{', b'}').map(|i| i + 1)
            }
        };
        found.push((start, end.ok_or_else(|| format!("unclosed {kind} {name}"))?));
        if found.len() > 1 {
            break;
        }
    }
    unique(&found, kind, name)
}
