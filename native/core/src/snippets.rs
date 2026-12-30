//! Source excerpts are data. Resolve them through the same bounded Source as
//! the rest of the project so an offline Editor preview needs no shell or server.
mod select;
use crate::{
    array,
    extensions::{bounded, local},
    join, keys, s, safe_part, Result, Source, V,
};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

fn built_in(ext: &str) -> Option<&str> {
    Some(match ext {
        "js" | "mjs" => "js",
        "py" => "python",
        "rs" => "rust",
        "cs" => "csharp",
        "kt" => "kotlin",
        "ps1" => "powershell",
        "yml" | "yaml" => "yaml",
        "txt" => "text",
        "cginc" | "compute" | "hlsl" | "hlsli" => "hlsl",
        "shader" | "shaderlab" => "shaderlab",
        "hpp" | "cc" | "cxx" => "cpp",
        "h" => "c",
        "ts" | "go" | "java" | "cpp" | "c" | "swift" | "sh" | "json" | "toml" | "lua" => ext,
        _ => return None,
    })
}

/// Return the language of a file for both compilation and editor suggestions.
pub fn snippet_language(name: &str, languages: &V) -> Option<String> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    if let Some(language) = built_in(&ext) {
        return Some(language.to_string());
    }
    keys(languages)
        .find(|k| {
            array(&languages[*k]["extensions"])
                .iter()
                .any(|v| v == &ext)
        })
        .map(str::to_owned)
}

pub(super) fn validate(config: &V) -> Result<()> {
    if let Some(roots) = config.get("snippetRoots") {
        let roots = roots.as_object().ok_or("snippetRoots expected a map")?;
        for (alias, path) in roots {
            let dir = s(path);
            if !safe_part(alias, false)
                || alias == "shared"
                || !safe_part(dir, true)
                || dir
                    .split('/')
                    .any(|f| matches!(f, "dist" | "node_modules" | "target"))
            {
                return Err(format!(
                    "snippetRoots.{alias} expected a project subfolder and a unique alias"
                ));
            }
        }
    }
    let Some(langs) = config.get("languages") else {
        return Ok(());
    };
    let mut assigned = HashSet::new();
    let safe_id = |id: &str| {
        id.len() <= 40
            && id.starts_with(|c: char| c.is_ascii_lowercase())
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
    };
    for (name, item) in langs.as_object().ok_or("languages expected a map")? {
        if !safe_id(name)
            || built_in(name).is_some()
            || matches!(name.as_str(), "mermaid" | "diff" | "text" | "markdown")
        {
            return Err(format!(
                "languages.{name} expected a unique lowercase language name"
            ));
        }
        let mut words = HashSet::new();
        let fields = item
            .as_object()
            .ok_or_else(|| format!("languages.{name} expected a map"))?;
        for (key, value) in fields {
            let invalid = || format!("languages.{name}.{key} invalid or duplicate value");
            if key == "lineComment" {
                if s(value).is_empty()
                    || s(value).len() > 12
                    || !s(value).chars().all(|c| c.is_ascii_punctuation())
                {
                    return Err(invalid());
                }
                continue;
            }
            let values = value.as_array().ok_or_else(invalid)?;
            if !matches!(
                key.as_str(),
                "keywords" | "builtins" | "literals" | "extensions"
            ) || values.is_empty()
                || values.len() > 512
            {
                return Err(invalid());
            }
            for value in values {
                let token = s(value);
                let valid = if key == "extensions" {
                    safe_id(token) && built_in(token).is_none() && assigned.insert(token)
                } else {
                    token.len() <= 80
                        && token.starts_with(|c: char| c.is_alphabetic() || c == '_')
                        && token.chars().all(|c| c.is_alphanumeric() || c == '_')
                        && words.insert(token)
                };
                if !valid {
                    return Err(invalid());
                }
            }
        }
    }
    Ok(())
}

struct Request<'a> {
    path: &'a str,
    args: HashMap<&'a str, &'a str>,
}
impl<'a> Request<'a> {
    fn parse(raw: &'a str) -> Result<Self> {
        let raw = raw.trim();
        let (path, mut rest) = raw.split_once(char::is_whitespace).unwrap_or((raw, ""));
        let mut args = HashMap::new();
        while !rest.trim_start().is_empty() {
            let (key, value) = rest
                .trim_start()
                .split_once('=')
                .ok_or("expected snippet key=value")?;
            if !matches!(
                key,
                "lines" | "region" | "class" | "method" | "compare" | "sha256"
            ) {
                return Err(format!("unknown snippet option {key}"));
            }
            let (value, tail) =
                if let Some(quote) = value.chars().next().filter(|c| matches!(c, '\'' | '"')) {
                    let (v, tail) = value[1..]
                        .split_once(quote)
                        .ok_or("unclosed snippet quote")?;
                    if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
                        return Err("expected space after quoted option".into());
                    }
                    (v, tail)
                } else {
                    value.split_once(char::is_whitespace).unwrap_or((value, ""))
                };
            if value.trim().is_empty() || args.insert(key, value).is_some() {
                return Err(format!("empty or duplicate snippet option {key}"));
            }
            rest = tail;
        }
        let groups = [
            args.contains_key("lines"),
            args.contains_key("region"),
            args.contains_key("class") || args.contains_key("method"),
        ];
        if groups.iter().filter(|b| **b).count() > 1 {
            return Err("choose lines, region, or a class/method selector".into());
        }
        Ok(Self { path, args })
    }
    fn get(&self, k: &str) -> Option<&'a str> {
        self.args.get(k).copied()
    }
}

/// The project importer must copy both inputs of a comparison. It must never
/// interpret a snippet's options as part of a filename.
pub fn snippet_paths(raw: &str) -> Result<Vec<&str>> {
    let request = Request::parse(raw)?;
    let mut paths = vec![request.path];
    paths.extend(request.get("compare"));
    Ok(paths)
}

/// Resolve an input returned by `snippet_paths` using the compiler's actual
/// document tree and project root. No filesystem access is performed here.
pub fn snippet_path(raw: &str, folder: &str, file: &str, root: &str, config: &V) -> Result<String> {
    if let Some(ref_path) = raw.strip_prefix('@') {
        let (alias, child) = ref_path
            .split_once('/')
            .ok_or("expected @alias/source.ext")?;
        if !safe_part(child, true) {
            return Err("invalid snippet source path".into());
        }
        let dir = if alias == "shared" {
            if !child.starts_with("snippets/") {
                return Err("expected @shared/snippets/".into());
            }
            "shared"
        } else {
            config["snippetRoots"][alias]
                .as_str()
                .ok_or_else(|| format!("unknown snippet root @{alias}"))?
        };
        return Ok(join(&join(root, dir), child));
    }
    let name = local(folder, file, raw)?;
    if !name
        .strip_prefix(folder)
        .unwrap_or(&name)
        .split('/')
        .any(|part| part == "snippets")
    {
        return Err("expected a supported code file in snippets/".into());
    }
    Ok(name)
}

pub(super) fn expand(
    source: &dyn Source,
    folder: &str,
    file: &str,
    raw: &str,
    (root, config): (&str, &V),
) -> Result<(String, String)> {
    let request = Request::parse(raw)?;
    let read = |p: &str| -> Result<(String, String)> {
        let file = snippet_path(p, folder, file, root, config)?;
        let lang = snippet_language(&file, &config["languages"])
            .ok_or("expected a supported code file in snippets/")?;
        let raw = bounded(source, &file)?;
        if raw.contains('\0') {
            return Err(format!("{file} expected text, found a NUL byte"));
        }
        let text = raw
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let selected =
            select::excerpt(&text, &lang, &request).map_err(|e| format!("{file}: {e}"))?;
        Ok((lang, selected))
    };
    let (lang, shown) = read(request.path)?;
    if let Some(expected) = request.get("sha256") {
        let actual = format!("{:x}", Sha256::digest(shown.as_bytes()));
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!(
                "source excerpt changed or unreviewed. Review it before setting sha256={actual}"
            ));
        }
    }
    if let Some(before) = request.get("compare") {
        let (_, old) = read(before)?;
        let filename = |p: &str| p.rsplit('/').next().unwrap_or_default().to_owned();
        Ok((
            format!(
                "diff title=\"{} → {}\"",
                filename(before),
                filename(request.path)
            ),
            diff(&old, &shown),
        ))
    } else {
        Ok((lang, shown))
    }
}

/// Keep context and copyable line prefixes identical in the Reader and web.
/// Bound the LCS matrix, replacing a very large changed middle in one hunk.
fn diff(before: &str, after: &str) -> String {
    let a: Vec<_> = before.lines().collect();
    let b: Vec<_> = after.lines().collect();
    let mut output = String::new();
    let mut emit = |prefix: char, line: &str| {
        output.push(prefix);
        output.push_str(line);
        output.push('\n');
    };
    let left = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let right = a[left..]
        .iter()
        .rev()
        .zip(b[left..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    for line in &a[..left] {
        emit(' ', line)
    }
    let tail = &a[a.len() - right..];
    let (a, b) = (&a[left..a.len() - right], &b[left..b.len() - right]);
    let stride = b.len() + 1;
    if let Some(size) = (a.len() + 1)
        .checked_mul(stride)
        .filter(|n| *n <= 1_000_000)
    {
        let mut dp = vec![0u16; size];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                let k = i * stride + j;
                dp[k] = if a[i] == b[j] {
                    1 + dp[k + stride + 1]
                } else {
                    dp[k + 1].max(dp[k + stride])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            let k = i * stride + j;
            if i < a.len() && j < b.len() && a[i] == b[j] {
                emit(' ', a[i]);
                i += 1;
                j += 1;
            } else if j == b.len() || i < a.len() && dp[k + stride] >= dp[k + 1] {
                emit('-', a[i]);
                i += 1;
            } else {
                emit('+', b[j]);
                j += 1;
            }
        }
    } else {
        for line in a {
            emit('-', line)
        }
        for line in b {
            emit('+', line)
        }
    }
    for line in tail {
        emit(' ', line)
    }
    output
}
