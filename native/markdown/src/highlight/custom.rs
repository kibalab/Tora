//! Small, data-only grammars. No project regexes, dynamic code or raw HTML.
use super::{esc, HashMap, Write};
use serde_json::Value;

fn class(out: &mut String, token: &str, kind: &str) {
    write!(out, r#"<span class="hljs-{kind}">{}</span>"#, esc(token)).unwrap()
}
pub(super) fn diff(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.split_inclusive('\n') {
        let token = line.strip_suffix('\n').unwrap_or(line);
        let kind = match token.as_bytes().first() {
            Some(b'+') => "addition",
            Some(b'-') => "deletion",
            Some(b'@') => "meta",
            _ => "",
        };
        if kind.is_empty() {
            out.push_str(&esc(token))
        } else {
            class(&mut out, token, kind)
        }
        if token.len() != line.len() {
            out.push('\n');
        }
    }
    out
}

const KEYWORDS:&str="void struct typedef inline uniform static const in out inout return if else for while switch break continue discard case default do sampler sampler2D samplerCUBE Texture2D Texture3D TextureCube RWTexture2D SamplerState StructuredBuffer RWStructuredBuffer cbuffer register groupshared matrix vector Shader SubShader Pass Properties Tags Cull Blend ColorMask ZTest ZWrite HLSLPROGRAM ENDHLSL HLSLINCLUDE CGPROGRAM ENDCG CGINCLUDE FallBack CustomEditor";
const BUILTINS:&str="abs clamp lerp log exp pow sin cos sqrt min max mul dot cross length saturate step smoothstep normalize tex2D texCUBE UNITY_MATRIX_MVP UnityObjectToClipPos numthreads SV_Target SV_Position SV_DispatchThreadID POSITION COLOR NORMAL TEXCOORD0";
fn shader_type(word: &str) -> bool {
    ["float", "half", "fixed", "bool", "uint", "int", "double"]
        .iter()
        .any(|kind| {
            let Some(suffix) = word.strip_prefix(kind) else {
                return false;
            };
            matches!(
                suffix.as_bytes(),
                [] | [b'1'..=b'4'] | [b'1'..=b'4', b'x', b'1'..=b'4']
            )
        })
}
fn quoted(s: &str) -> usize {
    let delim = s.as_bytes()[0];
    let mut escaped = false;
    for (i, c) in s.bytes().enumerate().skip(1) {
        if c == b'\n' {
            return i;
        }
        if !escaped && c == delim {
            return i + 1;
        }
        escaped = !escaped && c == b'\\';
    }
    s.len()
}
fn number(s: &str) -> usize {
    let mut prev = 0;
    for (i, c) in s.bytes().enumerate() {
        if !(c.is_ascii_alphanumeric()
            || matches!(c, b'.' | b'_')
            || matches!(c, b'+' | b'-') && matches!(prev, b'e' | b'E'))
        {
            return i;
        }
        prev = c;
    }
    s.len()
}

pub(super) fn render(raw: &str, settings: &Value, shader: bool) -> String {
    let mut words = HashMap::new();
    for (field, kind) in [
        ("keywords", "keyword"),
        ("builtins", "built_in"),
        ("literals", "literal"),
    ] {
        if let Some(entries) = settings[field].as_array() {
            for entry in entries.iter().filter_map(Value::as_str) {
                words.insert(entry, kind);
            }
        }
    }
    if shader {
        for keyword in KEYWORDS.split_whitespace() {
            words.insert(keyword, "keyword");
        }
        for name in BUILTINS.split_whitespace() {
            words.insert(name, "built_in");
        }
        words.insert("true", "literal");
        words.insert("false", "literal");
    }
    let comment = settings["lineComment"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("//");
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    let mut plain = 0;
    while let Some(first) = rest.chars().next() {
        let (n, kind) = if rest.starts_with(comment) {
            (rest.find('\n').unwrap_or(rest.len()), "comment")
        } else if let Some(body) = rest.strip_prefix("/*") {
            (body.find("*/").map_or(rest.len(), |i| i + 4), "comment")
        } else if matches!(first, '"' | '\'') {
            (quoted(rest), "string")
        } else if first == '#' && shader {
            (rest.find('\n').unwrap_or(rest.len()), "meta")
        } else if first.is_ascii_digit() {
            (number(rest), "number")
        } else if first.is_alphabetic() || first == '_' {
            let n = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let word = &rest[..n];
            let kind = if let Some(kind) = words.get(word) {
                *kind
            } else if shader && shader_type(word) {
                "keyword"
            } else if rest[n..].trim_start().starts_with('(') {
                "title"
            } else {
                ""
            };
            (n, kind)
        } else {
            (first.len_utf8(), "")
        };
        if !kind.is_empty() {
            let here = raw.len() - rest.len();
            out.push_str(&esc(&raw[plain..here]));
            class(&mut out, &rest[..n], kind);
            plain = here + n;
        }
        rest = &rest[n..];
    }
    out.push_str(&esc(&raw[plain..]));
    out
}
