//! Narrow source edits for the two managed YAML fields. Keep comments, unknown
//! formatting, BOM and line endings outside these fields byte-for-byte. Always
//! reparse and compare the result with the intended document before publishing.
use super::*;
use projects::Entry;
use std::collections::BTreeSet;

fn unsupported() -> Error {
    Error::new(
        422,
        "tora.yml의 프로젝트 목록을 안전하게 수정할 수 없습니다.",
    )
}
fn parse(s: &str) -> Result<Value> {
    tora_core::yaml(s, "tora.yml").map_err(|_| unsupported())
}
fn encode(v: &Value) -> Result<String> {
    serde_yaml_ng::to_string(v).map_err(|_| unsupported())
}
fn key(line: &str) -> Option<(&str, &str)> {
    let (prefix, value) = line.trim_start().split_once(':')?;
    let k = prefix.trim().trim_matches(['\'', '"']);
    Some((k, value))
}
fn comment(line: &str) -> Option<usize> {
    let mut quote = None;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if c == '\\' && q == '"' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
        } else if matches!(c, '\'' | '"') {
            quote = Some(c);
        } else if c == '#' && (i == 0 || line[..i].ends_with(char::is_whitespace)) {
            return Some(i);
        }
    }
    None
}
// Alias expansion would silently change sharing when an entry is edited.
fn symbolic(s: &str) -> bool {
    for line in s.lines() {
        let line = &line[..comment(line).unwrap_or(line.len())];
        let mut quote = None;
        let mut escape = false;
        let mut boundary = true;
        for c in line.chars() {
            if escape {
                escape = false;
                continue;
            }
            if let Some(q) = quote {
                if c == '\\' && q == '"' {
                    escape = true;
                } else if c == q {
                    quote = None;
                }
            } else if matches!(c, '\'' | '"') && boundary {
                quote = Some(c);
            } else if matches!(c, '&' | '*') && boundary {
                return true;
            }
            boundary = c.is_whitespace() || "{}[],:".contains(c);
        }
    }
    false
}
fn note(s: &str) -> bool {
    s.trim().is_empty() || s.trim_start().starts_with('#')
}
fn indent(s: &str) -> usize {
    s.len() - s.trim_start().len()
}
fn sequence(s: &str) -> bool {
    s.trim_start()
        .strip_prefix('-')
        .is_some_and(|tail| tail.is_empty() || tail.starts_with(char::is_whitespace))
}

fn row_map<'a>(lines: &[&'a str], rows: &[Value]) -> BTreeMap<String, Vec<&'a str>> {
    let mut result = BTreeMap::new();
    let mut start = 0;
    let mut index = 0;
    let mut depth = None;
    for (i, line) in lines.iter().enumerate() {
        if !sequence(line) || depth.is_some_and(|d| indent(line) != d) {
            continue;
        }
        depth = Some(indent(line));
        if index > 0 {
            let mut end = i;
            while end > start && note(lines[end - 1]) {
                end -= 1;
            }
            if let Some(path) = rows.get(index - 1).and_then(|r| r["path"].as_str()) {
                result.insert(path.to_owned(), lines[start..end].to_vec());
            }
            start = end;
        }
        index += 1;
    }
    if index != rows.len() {
        return BTreeMap::new();
    }
    if index != 0 {
        if let Some(path) = rows[index - 1]["path"].as_str() {
            result.insert(path.to_owned(), lines[start..].to_vec());
        }
    }
    result
}
fn block_row(new: &Value, spaces: usize) -> Result<Vec<String>> {
    let line = encode(new)?;
    let pad = " ".repeat(spaces);
    Ok(line
        .lines()
        .enumerate()
        .map(|(i, s)| format!("{pad}{}{s}", if i == 0 { "- " } else { "  " }))
        .collect())
}
fn update_row(lines: &[&str], old: &Value, new: &Value, spaces: usize) -> Result<Vec<String>> {
    if old == new {
        return Ok(lines.iter().map(|s| s.to_string()).collect());
    }
    let mut values = Vec::new();
    let mut seen = BTreeSet::new();
    let mut plain = true;
    for line in lines {
        if note(line) {
            values.push(line.to_string());
            continue;
        }
        let field = line
            .trim_start()
            .strip_prefix("- ")
            .unwrap_or_else(|| line.trim_start());
        let Some((k, _)) = key(field) else {
            plain = false;
            break;
        };
        if !matches!(k, "path" | "label" | "slug") {
            plain = false;
            break;
        }
        seen.insert(k);
        if old[k] == new[k] {
            values.push(line.to_string());
            continue;
        }
        if new.get(k).is_none() {
            if sequence(line) {
                plain = false;
                break;
            }
            if let Some(offset) = comment(line) {
                values.push(format!("{}{}", " ".repeat(indent(line)), &line[offset..]));
            }
            continue;
        }
        let start = line.find(':').ok_or_else(unsupported)? + 1;
        let end = comment(line)
            .map(|i| line[..i].trim_end().len())
            .unwrap_or(line.len());
        let body = serde_json::to_string(&new[k]).map_err(|_| unsupported())?;
        values.push(format!("{} {body}{}", &line[..start], &line[end..]));
    }
    if !plain {
        let mut out: Vec<String> = lines
            .iter()
            .take_while(|s| note(s))
            .map(|s| s.to_string())
            .collect();
        out.extend(block_row(new, spaces)?);
        return Ok(out);
    }
    for k in ["slug", "label"] {
        if let Some(v) = new.get(k).filter(|_| !seen.contains(k)) {
            values.push(format!("{}  {k}: {v}", " ".repeat(spaces)));
        }
    }
    Ok(values)
}

fn expected(original: &Value, items: &[Entry]) -> Result<Value> {
    let rows = original
        .get("projects")
        .map(|v| v.as_array().ok_or_else(unsupported))
        .transpose()?
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut existing = BTreeMap::new();
    for row in rows {
        let path = row["path"].as_str().ok_or_else(unsupported)?;
        if row
            .as_object()
            .ok_or_else(unsupported)?
            .keys()
            .any(|k| !matches!(k.as_str(), "path" | "label" | "slug"))
            || existing.insert(path, row).is_some()
        {
            return Err(unsupported());
        }
    }
    let mut next = original.clone();
    let map = next.as_object_mut().ok_or_else(unsupported)?;
    let position = items
        .iter()
        .position(|i| i.path.is_empty())
        .ok_or_else(unsupported)?;
    let mut paths = BTreeSet::new();
    let mut projects = vec![];
    for item in items {
        if !paths.insert(&item.path) {
            return Err(unsupported());
        }
        if item.path.is_empty() {
            continue;
        }
        let old = existing.get(item.path.as_str());
        let mut row = json!({"path":item.path});
        if !item.slug.is_empty()
            && (item.slug != name(&item.path) || old.is_some_and(|o| o.get("slug").is_some()))
        {
            row["slug"] = json!(item.slug);
        }
        if let Some(label) = &item.label {
            let prior = old
                .and_then(|o| o["label"].as_str())
                .filter(|s| s.trim() == label);
            row["label"] = json!(prior.unwrap_or(label));
        }
        projects.push(row);
    }
    if projects.is_empty() {
        map.shift_remove("projects");
    } else {
        map.insert("projects".into(), json!(projects));
    }
    if position == 0 {
        map.shift_remove("projectPosition");
    } else {
        map.insert("projectPosition".into(), json!(position));
    }
    Ok(next)
}

fn block(source: &str, original: &Value, next: &Value) -> Result<String> {
    let lines: Vec<_> = source.lines().collect();
    let mut out = vec![];
    let depth = lines
        .iter()
        .find(|s| !note(s) && !matches!(s.trim(), "---" | "..."))
        .map_or(0, |s| indent(s));
    let mut present = BTreeSet::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let field = key(line).map(|(k, _)| k).unwrap_or("");
        if indent(line) != depth || !matches!(field, "projectPosition" | "projects") {
            out.push(line.to_string());
            i += 1;
            continue;
        }
        present.insert(field);
        let start = i;
        i += 1;
        while i < lines.len() && (note(lines[i]) || indent(lines[i]) > depth || sequence(lines[i]))
        {
            i += 1;
        }
        while i > start + 1 && note(lines[i - 1]) {
            i -= 1;
        }
        if lines[start..i].iter().any(|s| symbolic(s)) {
            return Err(unsupported());
        }
        if let Some(v) = next.get(field) {
            let head = &line[..line.find(':').ok_or_else(unsupported)? + 1];
            let suffix = comment(line)
                .map(|n| format!(" {}", &line[n..]))
                .unwrap_or_default();
            if field == "projectPosition" {
                out.push(format!("{head} {v}{suffix}"));
            } else {
                out.push(format!("{head}{suffix}"));
                let raw = &lines[start + 1..i];
                let old = original["projects"].as_array().ok_or_else(unsupported)?;
                let by_path = row_map(raw, old);
                let spaces = raw
                    .iter()
                    .find(|s| sequence(s))
                    .map_or(depth + 2, |s| indent(s));
                for row in v.as_array().ok_or_else(unsupported)? {
                    let path = row["path"].as_str().ok_or_else(unsupported)?;
                    match by_path.get(path) {
                        Some(chunk) => {
                            let prior = old
                                .iter()
                                .find(|o| o["path"] == path)
                                .ok_or_else(unsupported)?;
                            out.extend(update_row(chunk, prior, row, spaces)?);
                        }
                        None => out.extend(block_row(row, spaces)?),
                    }
                }
            }
        }
    }
    let at = out
        .iter()
        .position(|line| line.trim() == "...")
        .unwrap_or(out.len());
    let mut added = vec![];
    for field in ["projects", "projectPosition"] {
        if present.contains(field) {
            continue;
        }
        let Some(v) = next.get(field) else {
            continue;
        };
        let pad = " ".repeat(depth);
        if field == "projects" {
            added.push(format!("{pad}projects:"));
            for row in v.as_array().ok_or_else(unsupported)? {
                added.extend(block_row(row, depth + 2)?);
            }
        } else {
            added.push(format!("{pad}{field}: {v}"));
        }
    }
    out.splice(at..at, added);
    Ok(out.join("\n"))
}

pub(super) fn prepare(raw: &str, items: &[Entry]) -> Result<String> {
    let source = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let original = parse(source)?;
    let next = expected(&original, items)?;
    let inline = source
        .lines()
        .find(|s| !note(s) && s.trim() != "---")
        .is_some_and(|s| s.trim_start().starts_with('{'));
    let mut result = if inline {
        if symbolic(source) {
            return Err(unsupported());
        }
        encode(&next)?.trim_end_matches('\n').to_owned()
    } else {
        block(source, &original, &next)?
    };
    if (source.is_empty() || source.ends_with('\n')) && !result.is_empty() {
        result.push('\n');
    }
    if source.contains("\r\n") {
        result = result.replace('\n', "\r\n");
    }
    if parse(&result)? != next {
        return Err(unsupported());
    }
    if raw.starts_with('\u{feff}') {
        result.insert(0, '\u{feff}');
    }
    Ok(result)
}
