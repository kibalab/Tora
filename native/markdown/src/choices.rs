//! Split choice directives only at the document level, outside fenced examples.
use serde_json::{json, Value};

pub fn requires(axes: &Value, key: &str, value: &Value) -> Result<Value, String> {
    fn add(
        axes: &Value,
        out: &mut Value,
        key: &str,
        val: &Value,
        depth: usize,
    ) -> Result<(), String> {
        if depth > 128 {
            return Err(format!("choice chain too deep {key}"));
        }
        let options = &axes[key]["options"];
        if let Some(values) = val.as_array() {
            if values.is_empty()
                || values
                    .iter()
                    .any(|v| v.as_str().and_then(|v| options.get(v)).is_none())
            {
                return Err(format!("unknown choice {key}"));
            }
            if values.len() == 1 {
                return add(axes, out, key, &values[0], depth);
            }
            if let Some(current) = out.get(key) {
                let subset = current
                    .as_array()
                    .map_or(std::slice::from_ref(current), Vec::as_slice);
                let mut both: Vec<_> = subset
                    .iter()
                    .filter(|v| values.contains(v))
                    .cloned()
                    .collect();
                match both.len() {
                    0 => return Err(format!("incompatible choices {key}")),
                    1 => {
                        out.as_object_mut().unwrap().remove(key);
                        return add(axes, out, key, &both.remove(0), depth);
                    }
                    _ => out[key] = Value::Array(both),
                }
            } else {
                out[key] = val.clone()
            }
            return Ok(());
        }
        let choice = val.as_str().unwrap_or("");
        let Some(option) = options.get(choice) else {
            return Err(format!("incompatible choice {key}={choice}"));
        };
        if let Some(old) = out.get(key) {
            if old == val {
                return Ok(());
            }
            if !old.as_array().is_some_and(|list| list.contains(val)) {
                return Err(format!("incompatible choice {key}={choice}"));
            }
        }
        out[key] = val.clone();
        if let Some(parents) = option["when"].as_object() {
            for (k, v) in parents {
                add(axes, out, k, v, depth + 1)?;
            }
        }
        Ok(())
    }
    let mut out = json!({});
    add(axes, &mut out, key, value, 0)?;
    Ok(out)
}

pub(super) struct Text<'a> {
    pub text: &'a str,
    pub line: usize,
    pub when: Value,
}

pub(super) struct Choice<'a> {
    pub line: usize,
    pub after: usize,
    pub key: &'a str,
    pub required: bool,
    pub variants: Vec<(&'a str, Text<'a>)>,
}

pub(super) enum Part<'a> {
    Shared(Text<'a>),
    Group(Choice<'a>),
}

fn directive<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?;
    if rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some(rest.trim())
}

pub(super) fn parts<'a>(
    source: &'a str,
    file: &str,
    axes: &Value,
    offset: usize,
) -> Result<Vec<Part<'a>>, String> {
    let mut result = Vec::new();
    let mut group: Option<Choice<'a>> = None;
    let mut case = "";
    let mut start = 0;
    let mut pos = 0;
    let mut first_line = offset;
    let mut fence: Option<(char, usize)> = None;
    let lines = source.split('\n').count();
    let fail = |i, reason: &str| format!("{file}:{} {reason}", i + 1);
    for (n, line) in source.split('\n').chain(std::iter::once("")).enumerate() {
        let at = n + offset;
        let next = pos + line.len() + 1;
        let last = n == lines;
        let mut open = None;
        let mut variant = None;
        if !last {
            let body = line.trim_start_matches(' ');
            let indent = line.len() - body.len();
            if let Some((c, count)) = fence {
                if indent <= 3
                    && body.trim_end().len() >= count
                    && body.trim_end().chars().all(|ch| ch == c)
                {
                    fence = None
                }
                pos = next;
                continue;
            }
            if indent <= 3 {
                if let Some(c @ ('`' | '~')) = body.chars().next() {
                    let count = body.len() - body.trim_start_matches(c).len();
                    if count >= 3 {
                        fence = Some((c, count));
                    }
                }
            }
            open = directive(line, ":::choice");
            variant = directive(line, "::case");
            if open.is_none() && variant.is_none() && (line.trim_end() != ":::" || group.is_none())
            {
                pos = next;
                continue;
            }
            if open.is_some() && group.is_some() {
                return Err(fail(at, "nested choice"));
            }
            if variant.is_some() && group.is_none() {
                return Err(fail(at, "case without choice"));
            }
        } else if group.is_some() {
            return Err(fail(at - 1, "unclosed choice"));
        }
        let text = source.get(start..pos.saturating_sub(1)).unwrap_or("");
        if !text.trim().is_empty() {
            let mut segment = Text {
                text,
                line: first_line,
                when: json!({}),
            };
            if let Some(group) = &mut group {
                if case.is_empty() {
                    return Err(fail(first_line, "expected ::case"));
                }
                segment.when = requires(axes, group.key, &json!(case))?;
                group.variants.push((case, segment));
            } else {
                result.push(Part::Shared(segment));
            }
        } else if !case.is_empty() {
            return Err(fail(first_line, &format!("empty case {case}")));
        }
        if last {
            break;
        }
        if let Some(header) = open {
            let mut words = header.split_whitespace();
            let key = words.next().unwrap_or("");
            let required = words.next();
            if axes.get(key).is_none()
                || (required.is_some() && required != Some("required"))
                || words.next().is_some()
            {
                return Err(fail(at, &format!("unknown choice {key}")));
            }
            group = Some(Choice {
                key,
                required: required.is_some(),
                line: at,
                after: 0,
                variants: vec![],
            });
        } else if let Some(value) = variant {
            let g = group.as_ref().unwrap();
            if axes[g.key]["options"].get(value).is_none()
                || g.variants.iter().any(|(k, _)| *k == value)
            {
                return Err(fail(at, &format!("unknown or duplicate case {value}")));
            }
            case = value;
        } else if let Some(mut g) = group.take() {
            if g.variants.is_empty() {
                return Err(fail(at, "missing cases"));
            }
            if g.required {
                for k in axes[g.key]["options"]
                    .as_object()
                    .into_iter()
                    .flat_map(|map| map.keys())
                {
                    if !g.variants.iter().any(|(name, _)| name == k) {
                        return Err(fail(at, &format!("missing required case {k}")));
                    }
                }
            }
            g.after = at + 1;
            result.push(Part::Group(g));
            case = "";
        }
        first_line = at + 1;
        pos = next;
        start = next;
    }
    Ok(result)
}
