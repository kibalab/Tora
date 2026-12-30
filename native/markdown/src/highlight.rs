//! Syntax definitions are embedded at compile time. Token classes remain
//! compatible with the stylesheet and native code reader, including dark mode.
use super::esc;
use std::{collections::HashMap, fmt::Write, sync::LazyLock};
use two_face::re_exports::syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxSet};

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

fn tone(scope: &str, language: &str) -> Option<&'static str> {
    Some(if scope.starts_with("comment") {
        "comment"
    } else if scope.starts_with("markup.quote") {
        "quote"
    } else if scope.starts_with("markup.heading") {
        "section"
    } else if scope.starts_with("markup.inserted") {
        "addition"
    } else if scope.starts_with("markup.deleted") {
        "deletion"
    } else if scope.starts_with("entity.name.tag") && matches!(language, "yaml" | "yml") {
        "attr"
    } else if scope.starts_with("entity.name.tag") {
        "name"
    } else if scope.starts_with("entity.other.attribute-name")
        || scope.starts_with("meta.mapping.key")
        || scope.starts_with("support.type.property-name")
        || scope.starts_with("meta.structure.dictionary.key")
    {
        "attr"
    } else if scope.starts_with("entity.name") {
        "title"
    } else if scope.starts_with("keyword.operator") {
        return None;
    } else if scope.starts_with("keyword") || scope.starts_with("storage") {
        "keyword"
    } else if scope.starts_with("constant.numeric") {
        "number"
    } else if scope.starts_with("constant.language") {
        "literal"
    } else if scope.starts_with("constant") {
        "symbol"
    } else if scope.starts_with("string.regexp") {
        "regexp"
    } else if scope.starts_with("string") || scope.starts_with("markup.raw") {
        "string"
    } else if scope.starts_with("variable.language") || scope.starts_with("support") {
        "built_in"
    } else if scope.starts_with("meta.preprocessor") {
        "meta"
    } else {
        return None;
    })
}

mod custom;

pub(super) fn render(raw: &str, lang: &str, languages: &serde_json::Value) -> String {
    let lower = lang.to_ascii_lowercase();
    let definition = &languages[&lower];
    match lower.as_str() {
        "shaderlab" | "shader" | "hlsl" | "hlsli" | "cginc" | "compute" => {
            custom::render(raw, definition, true)
        }
        "diff" => custom::diff(raw),
        _ if definition.is_object() => custom::render(raw, definition, false),
        _ => code(raw, lang),
    }
}

pub(super) fn code(raw: &str, lang: &str) -> String {
    let lower = lang.to_ascii_lowercase();
    let key = match lower.as_str() {
        "" | "text" | "txt" | "plaintext" | "plain" => return esc(raw),
        "shell" | "shellscript" | "bash" | "zsh" => "sh",
        "powershell" => "ps1",
        "c++" => "cpp",
        "c#" | "csharp" => "cs",
        "typescript" => "ts",
        "javascript" => "js",
        "markdown" => "md",
        other => other,
    };
    if key == "md" {
        return markdown_example(raw);
    }
    if key == "json" || (key == "sh" && !raw.contains(['`', '$', '(', '{'])) {
        return flat_code(raw, key);
    }
    let Some(syntax) = SYNTAXES.find_syntax_by_token(key) else {
        return esc(raw);
    };
    let mut parser = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut colors: HashMap<Scope, Option<&'static str>> = HashMap::new();
    let mut out = String::with_capacity(raw.len());
    let mut active = None;
    for line in raw.split_inclusive('\n') {
        // Generated/minified bundles should never stall the editor's preview.
        if line.len() > 16 * 1024 {
            return esc(raw);
        }
        let Ok(ops) = parser.parse_line(line, &SYNTAXES) else {
            return esc(raw);
        };
        let mut start = 0;
        for (end, op) in ops
            .iter()
            .map(|(end, op)| (*end, Some(op)))
            .chain(std::iter::once((line.len(), None)))
        {
            if end > start {
                let mut class = stack.as_slice().iter().rev().find_map(|s| {
                    *colors
                        .entry(*s)
                        .or_insert_with(|| tone(&s.build_string(), key))
                });
                if stack
                    .as_slice()
                    .iter()
                    .any(|s| colors.get(s) == Some(&Some("comment")))
                {
                    class = Some("comment")
                }
                let token = &line[start..end];
                // The colon shares a key's colour. Limit this to an adjacent
                // mapping separator, so colons inside scalars stay unchanged.
                if matches!(key, "yaml" | "yml") && active == Some("attr") && token == ":" {
                    class = active;
                }
                if matches!(key, "js" | "ts" | "tsx" | "jsx")
                    && matches!(class, None | Some("built_in"))
                {
                    if matches!(
                        token,
                        "console" | "document" | "window" | "globalThis" | "this" | "super"
                    ) {
                        class = Some("variable");
                    } else if token.starts_with(|c: char| c == '_' || c.is_alphabetic())
                        && token.chars().all(|c| c == '_' || c.is_alphanumeric())
                        && line[end..].trim_start().starts_with('(')
                    {
                        class = Some("title");
                    }
                }
                if class != active {
                    if active.is_some() {
                        out.push_str("</span>");
                    }
                    if let Some(class) = class {
                        write!(out, "<span class=\"hljs-{class}\">").unwrap()
                    }
                    active = class;
                }
                out.push_str(&esc(&line[start..end]));
            }
            if let Some(op) = op {
                if stack.apply(op).is_err() {
                    return esc(raw);
                }
            }
            start = end;
        }
    }
    if active.is_some() {
        out.push_str("</span>")
    }
    out
}

/// Keep fenced examples, headings, and literal Markdown links recognisable
/// without highlighting a nested snippet as if it were executable code.
fn markdown_example(raw: &str) -> String {
    use pulldown_cmark::{Event, Parser, Tag};
    let mut rendered = String::with_capacity(raw.len());
    let mut cursor = 0;
    for (event, range) in Parser::new(raw).into_offset_iter() {
        if range.start < cursor {
            continue;
        }
        let class = match event {
            Event::Start(Tag::Heading { .. }) => "section",
            Event::Code(_) | Event::Start(Tag::CodeBlock(_)) => "code",
            Event::Start(Tag::Strong) => "strong",
            Event::Start(Tag::Emphasis) => "emphasis",
            Event::Start(Tag::Link { .. }) | Event::Start(Tag::Image { .. }) => "link",
            _ => continue,
        };
        rendered.push_str(&esc(&raw[cursor..range.start]));
        let source = &raw[range.clone()];
        let value = source.trim_end_matches(['\r', '\n']);
        if class == "link" {
            if let Some((label, url)) = value
                .strip_prefix('!')
                .unwrap_or(value)
                .strip_prefix('[')
                .and_then(|link| link.strip_suffix(')'))
                .and_then(|link| link.split_once("]("))
            {
                if value.starts_with('!') {
                    rendered.push('!')
                }
                write!(
                    rendered,
                    r#"[<span class="hljs-string">{}</span>](<span class="hljs-link">{}</span>)"#,
                    esc(label),
                    esc(url)
                )
                .unwrap();
            } else {
                rendered.push_str(&esc(value));
            }
        } else {
            write!(
                rendered,
                r#"<span class="hljs-{class}">{}</span>"#,
                esc(value)
            )
            .unwrap();
        }
        cursor = range.start + value.len();
    }
    rendered.push_str(&esc(&raw[cursor..]));
    rendered
}

/// Match frequently copied command lines and JSON keys without loading the
/// full grammar set. Shell programs using nested expressions use Syntect.
fn flat_code(raw: &str, lang: &str) -> String {
    use regex::Regex;
    static JSON: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#""(?:[^"\\]|\\.)*"|\b(?:true|false|null)\b|-?[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?"#).unwrap()
    });
    static SHELL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)"(?:[^"\\]|\\.)*"|'[^']*'|#[^\n]*|--?[a-zA-Z][a-zA-Z0-9_-]*|\b(?:break|case|do|done|elif|else|esac|fi|for|function|if|in|return|then|until|while|alias|cd|chmod|help|echo|eval|exec|exit|export|local|printf|pwd|read|set|source|test|trap|unset|true|false)\b"#).unwrap()
    });
    let tokens = if lang == "sh" { &*SHELL } else { &*JSON };
    let mut cursor = 0;
    let mut out = String::with_capacity(raw.len());
    for token in tokens.find_iter(raw) {
        let text = token.as_str();
        let class = if lang == "json" {
            if text.starts_with('"') {
                if raw[token.end()..].trim_start().starts_with(':') {
                    "attr"
                } else {
                    "string"
                }
            } else if text.starts_with(['t', 'f', 'n']) {
                "literal"
            } else {
                "number"
            }
        } else if text.starts_with(['"', '\'']) {
            "string"
        } else if raw[..token.start()].ends_with(|c: char| !c.is_whitespace() && !"|;&".contains(c))
        {
            continue;
        } else if text.starts_with('#') {
            "comment"
        } else if text.starts_with('-') {
            "attr"
        } else if matches!(
            text,
            "break"
                | "case"
                | "do"
                | "done"
                | "elif"
                | "else"
                | "esac"
                | "fi"
                | "for"
                | "function"
                | "if"
                | "in"
                | "return"
                | "then"
                | "until"
                | "while"
        ) {
            "keyword"
        } else {
            "built_in"
        };
        out.push_str(&esc(&raw[cursor..token.start()]));
        write!(out, r#"<span class="hljs-{class}">{}</span>"#, esc(text)).unwrap();
        cursor = token.end();
    }
    out.push_str(&esc(&raw[cursor..]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markdown_samples_keep_original_text_and_colours() {
        let raw =
            "# Heading\n\n[Docs](<file>)\n\n`<script>` and **strong**\n\n```sh\n# literal\n```\n";
        let html = code(raw, "markdown");
        assert!(html.contains(r#"<span class="hljs-section"># Heading</span>"#));
        assert!(html.contains(r#"[<span class="hljs-string">Docs</span>]"#));
        assert!(html.contains(r#"<span class="hljs-code">`&lt;script&gt;`</span>"#));
        let tags = regex::Regex::new(r#"</?span[^>]*>"#).unwrap();
        assert_eq!(tags.replace_all(&html, ""), esc(raw))
    }
    #[test]
    fn language_scopes_keep_reader_colors() {
        assert!(code("tora edit --port 0", "sh")
            .contains(r#"tora edit <span class="hljs-attr">--port</span> 0"#));
        assert!(code(r#"{"key":"<script>"}"#,"json").contains(r#"<span class="hljs-attr">&quot;key&quot;</span>:<span class="hljs-string">&quot;&lt;script&gt;&quot;</span>"#));
        assert!(code("title: Tora", "yaml").contains(r#"class="hljs-attr">title"#));
    }
}
