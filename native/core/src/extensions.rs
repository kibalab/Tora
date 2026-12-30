//! Standalone documentation directives. Sources are local to the same
//! edition/language tree, never fetched or evaluated, and only expanded once.
use crate::{array, encode, join, keys, parent, s, safe_part, tr, yaml, Result, Source, V};
use regex::Regex;
use std::{collections::HashSet, sync::LazyLock};

fn ticks(value: &str, min: usize) -> String {
    let run = value
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    "`".repeat(min.max(run + 1))
}

fn fence(language: &str, text: &str) -> String {
    let edge = ticks(text, 3);
    let content = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text);
    format!("{edge}{language}\n{content}\n{edge}")
}

pub(super) fn display(v: &V) -> String {
    match v {
        V::String(t) => t.clone(),
        V::Null => String::new(),
        _ => v.to_string(),
    }
}
fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
    {
        if "\\`|*_~[]<>!&#{}".contains(c) || (out.is_empty() && ":+-".contains(c)) {
            out.push('\\')
        }
        out.push(c);
    }
    out
}
fn literal(text: &str) -> String {
    static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
    let text = SPACE.replace_all(text, " ").replace('|', "\\|");
    if text.is_empty() {
        return "`\"\"`".into();
    }
    if !text.contains('`') {
        return format!("`{text}`");
    }
    let edge = ticks(&text, 1);
    format!("{edge} {text} {edge}")
}
fn table(headers: &[&str], rows: Vec<Vec<String>>) -> String {
    let mut lines = vec![
        format!("| {} |", headers.join(" | ")),
        format!("| {} |", vec!["---"; headers.len()].join(" | ")),
    ];
    lines.extend(
        rows.into_iter()
            .map(|row| format!("| {} |", row.join(" | "))),
    );
    lines.join("\n")
}
fn catalog(data: &V, kind: &str, locale: &str) -> Result<String> {
    let rows = array(&data[kind]);
    if rows.is_empty() {
        return Err(format!("expected non-empty {kind} list"));
    }
    let commands = kind == "commands";
    let permission = commands && rows.iter().any(|r| !s(&r["permission"]).is_empty());
    let actor = commands && rows.iter().any(|r| !s(&r["actor"]).is_empty());
    let mut names = HashSet::new();
    let mut lines = Vec::new();
    let t = |ko, en, ja| tr(locale, ko, en, ja);
    for (i, row) in rows.iter().enumerate() {
        let key = s(&row[if commands { "name" } else { "key" }]);
        if key.trim().is_empty() || !names.insert(key) {
            return Err(format!("{kind}[{i}] missing or duplicate name/key"));
        }
        let desc = plain(s(&row["description"]));
        if desc.is_empty() {
            return Err(format!("{kind}[{i}] missing description"));
        }
        if commands {
            let mut fields = vec![literal(key), desc];
            if permission {
                let perm = s(&row["permission"]);
                fields.push(if perm.is_empty() {
                    "—".into()
                } else {
                    literal(perm)
                });
            }
            if actor {
                let who = plain(s(&row["actor"]));
                fields.push(if who.is_empty() { "—".into() } else { who });
            }
            lines.push(fields);
        } else {
            if !matches!(row["default"], V::String(_) | V::Bool(_) | V::Number(_)) {
                return Err(format!("{kind}[{i}] expected scalar default"));
            }
            let restart = row["restart"]
                .as_bool()
                .ok_or_else(|| format!("{kind}[{i}] expected boolean restart"))?;
            let mut default = literal(&display(&row["default"]));
            let unit = plain(s(&row["unit"]));
            if !unit.is_empty() {
                default.push(' ');
                default += &unit
            }
            lines.push(vec![
                literal(key),
                default,
                desc,
                if restart {
                    t("필요", "Required", "必要")
                } else {
                    t("불필요", "Not required", "不要")
                }
                .into(),
            ]);
        }
    }
    let mut header = if commands {
        vec![
            t("명령어", "Command", "コマンド"),
            t("동작", "Action", "動作"),
        ]
    } else {
        vec![
            t("설정 키", "Setting", "設定キー"),
            t("기본값", "Default", "既定値"),
            t("설명", "Description", "説明"),
            t("재시작", "Restart", "再起動"),
        ]
    };
    if permission {
        header.push(t("권한", "Permission", "権限"))
    }
    if actor {
        header.push(t("실행 주체", "Run by", "実行者"))
    }
    Ok(table(&header, lines))
}

pub(super) fn local(folder: &str, file: &str, raw: &str) -> Result<String> {
    let part = raw.strip_prefix("./").unwrap_or(raw);
    if !safe_part(part, true) {
        return Err("expected a relative source path".into());
    }
    let name = join(parent(file), part);
    if !folder.is_empty() && !name.starts_with(&format!("{folder}/")) {
        return Err("source is outside documentation root".into());
    }
    Ok(name)
}

pub(super) fn bounded(source: &dyn Source, file: &str) -> Result<String> {
    let bytes = source.read_limit(file, 512 * 1024)?;
    String::from_utf8(bytes).map_err(|_| format!("{file} expected UTF-8"))
}
fn choices(data: &V, rows: Vec<(&str, String)>) -> Result<String> {
    if data.get("axis").is_none() && rows.len() == 1 {
        return Ok(rows.into_iter().next().unwrap().1);
    }
    let axis = s(&data["axis"]);
    if !safe_part(axis, false) {
        return Err("expected an axis for multiple options".into());
    }
    let mut lines = vec![format!(":::choice {axis} required")];
    let mut seen = HashSet::new();
    for (key, body) in rows {
        if !safe_part(key, false) || !seen.insert(key) {
            return Err(format!("invalid or duplicate option {key}"));
        }
        lines.push(format!("::case {key}"));
        lines.push(body);
    }
    lines.push(":::".into());
    Ok(lines.join("\n"))
}
static RELEASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)$").unwrap()
});

fn install(data: &V) -> Result<String> {
    static MAJOR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:0|[1-9][0-9]{0,8})$").unwrap());
    static PIP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z0-9]+(?:[-._][A-Za-z0-9]+)*$").unwrap());
    static NPM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:@[a-z0-9][a-z0-9._-]*/)?[a-z0-9][a-z0-9._-]*$").unwrap());
    let tools = array(&data["tools"]);
    if tools.is_empty() {
        return Err("expected a non-empty tools list".into());
    }
    let ver = display(&data["version"]);
    let major = MAJOR.is_match(&ver);
    if !major && !RELEASE.is_match(&ver) {
        return Err("expected version as a major or x.y.z".into());
    }
    let mut rows = vec![];
    for item in tools {
        let tool = s(item);
        // Sample install commands describe third-party projects. They are
        // inert snippets, not invocations of a local package manager.
        let sample = if tool == "pip" {
            let package = s(&data["pip"]);
            if !PIP.is_match(package) {
                return Err("invalid pip package name".into());
            }
            let range = if major {
                format!(">={ver},<{}", ver.parse::<u32>().unwrap() + 1)
            } else {
                format!("=={ver}")
            };
            format!("python -m pip install \"{package}{range}\"")
        } else {
            let cmd = match tool {
                "npm" => "npm install",
                "pnpm" => "pnpm add",
                "yarn" => "yarn add",
                "bun" => "bun add",
                _ => return Err(format!("unknown install tool {tool}")),
            };
            let package = s(&data["npm"]);
            if !NPM.is_match(package) {
                return Err("invalid npm package name".into());
            }
            format!("{cmd} {package}@{ver}")
        };
        rows.push((tool, fence("sh", &sample)));
    }
    choices(data, rows)
}

fn artifacts(
    source: &dyn Source,
    folder: &str,
    file: &str,
    manifest: &str,
    data: &V,
) -> Result<String> {
    static CHECKSUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-fA-F0-9]{64}$").unwrap());
    let version = s(&data["version"]);
    if !RELEASE.is_match(version) {
        return Err("expected release version x.y.z".into());
    }
    let list = array(&data["artifacts"]);
    if list.is_empty() {
        return Err("expected a non-empty artifacts list".into());
    }
    let mut rows = vec![];
    for (i, row) in list.iter().enumerate() {
        let err = |cause: &str| format!("artifacts[{i}] {cause}");
        if row["version"] != version {
            return Err(err(&format!("expected version {version}")));
        }
        let os = s(&row["os"]);
        let cpu = s(&row["cpu"]);
        if !safe_part(os, false) || !safe_part(cpu, false) {
            return Err(err("missing or invalid os/cpu"));
        }
        let size = row["bytes"]
            .as_u64()
            .filter(|n| *n > 0 && *n <= 9_007_199_254_740_991)
            .ok_or_else(|| err("invalid bytes"))?;
        let checksum = s(&row["sha256"]);
        if !CHECKSUM.is_match(checksum) {
            return Err(err("invalid sha256"));
        }
        let input = s(&row["file"]);
        let artifact = local(folder, manifest, input)?;
        if !matches!(
            artifact
                .rsplit('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "txt" | "zip"
        ) {
            return Err(err("expected a .txt or .zip artifact"));
        }
        let (bytes, digest) = source.checksum(&artifact)?;
        if bytes != size {
            return Err(err(&format!("size mismatch: {input}")));
        }
        if !checksum.eq_ignore_ascii_case(&digest) {
            return Err(err(&format!("SHA-256 mismatch: {input}")));
        }
        let link = artifact
            .strip_prefix(parent(file))
            .unwrap_or(&artifact)
            .trim_start_matches('/');
        let label = literal(artifact.rsplit('/').next().unwrap_or(""));
        let mut body=format!("**{} · {}** · {version} · {size} B\n\n[{label}](./{link} \"download\")\n\nSHA-256\n\n{}",plain(os),plain(cpu),fence("text",&digest));
        if let Some(note) = row["notes"].as_str().filter(|v| !v.is_empty()) {
            body += "\n\n";
            body += &plain(note)
        }
        rows.push((row["option"].as_str().unwrap_or(cpu), body));
    }
    choices(data, rows)
}

fn load(
    source: &dyn Source,
    folder: &str,
    file: &str,
    kind: &str,
    raw: &str,
    locale: &str,
) -> Result<String> {
    let name = local(folder, file, raw)?;
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    if !matches!(ext, "yaml" | "yml" | "json") {
        return Err("expected a YAML or JSON source".into());
    }
    let data = yaml(&bounded(source, &name)?, &name)?;
    match kind {
        "artifacts" => artifacts(source, folder, file, &name, &data),
        "install" => install(&data),
        "openapi" => openapi(&data, locale),
        _ => catalog(&data, kind, locale),
    }
}

pub(crate) struct Expanded {
    pub text: String,
    /// Zero-based, absolute half-open line ranges in the expanded document.
    /// Each range replaces exactly one original directive line.
    pub generated: Vec<std::ops::Range<usize>>,
}

pub(crate) fn expand(
    source: &dyn Source,
    folder: &str,
    file: &str,
    body: &str,
    offset: usize,
    locale: &str,
    project: (&str, &V),
) -> Result<Expanded> {
    static DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?m)^:::(openapi|commands|settings|snippet|install|artifacts)(?:[ \t]+(.*))?\r?$",
        )
        .unwrap()
    });
    if !DIRECTIVE.is_match(body) {
        return Ok(Expanded {
            text: body.to_string(),
            generated: vec![],
        });
    }
    let mut skip = HashSet::new();
    use markdown::mdast::Node;
    let tree =
        markdown::to_mdast(body, &markdown::ParseOptions::default()).map_err(|e| e.to_string())?;
    let mut stack = vec![&tree];
    while let Some(block) = stack.pop() {
        if let Node::Code(code) = block {
            if let Some(pos) = &code.position {
                skip.extend(pos.start.line..=pos.end.line)
            }
        } else if let Some(children) = block.children() {
            stack.extend(children)
        }
    }
    let mut lines = vec![];
    let mut generated = Vec::new();
    let mut added = 0;
    for (i, line) in body.split('\n').enumerate() {
        let Some(groups) = DIRECTIVE
            .captures(line)
            .filter(|_| !skip.contains(&(i + 1)))
        else {
            lines.push(line.into());
            continue;
        };
        let kind = &groups[1];
        let raw = groups.get(2).map_or("", |m| m.as_str().trim());
        let content = if kind == "snippet" {
            crate::snippets::expand(source, folder, file, raw, project)
                .map(|(lang, code)| fence(&lang, &code))
        } else {
            load(source, folder, file, kind, raw, locale)
        }
        .map_err(|e| format!("{file}:{} {kind} {raw} — {e}", offset + i + 1))?;
        let start = offset + i + added;
        // The leading and trailing newlines isolate generated paragraphs.
        // Count line breaks before joining so repeated text is unambiguous.
        let extra = content.matches('\n').count() + 2;
        generated.push(start..start + extra + 1);
        added += extra;
        lines.push(format!("\n{content}\n"));
    }
    Ok(Expanded {
        text: lines.join("\n"),
        generated,
    })
}

/// Static examples and the interactive demo only follow same-document
/// references. Validate even the branches not selected for rendering.
pub(super) struct Spec<'a> {
    root: &'a V,
    demo: bool,
}
impl<'a> Spec<'a> {
    pub fn new(data: &'a V, demo: bool) -> Result<Self> {
        static VERSION: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^3\.[0-9]+\.[0-9]+").unwrap());
        if !VERSION.is_match(s(&data["openapi"])) || !data["paths"].is_object() {
            return Err("expected OpenAPI 3.x paths".into());
        }
        let spec = Self { root: data, demo };
        let mut stack = vec![data];
        while let Some(node) = stack.pop() {
            if let Some(obj) = node.as_object() {
                if demo && obj.contains_key("externalValue") {
                    return Err("external examples are not supported".into());
                }
                if obj.contains_key("$ref") {
                    if demo {
                        spec.resolve(node)?;
                    } else {
                        spec.target(&obj["$ref"])?;
                    }
                }
                stack.extend(obj.values());
            } else if let Some(values) = node.as_array() {
                stack.extend(values)
            }
        }
        Ok(spec)
    }

    fn target(&self, value: &V) -> Result<&'a V> {
        let name = if self.demo { "$ref" } else { "OpenAPI $ref" };
        let raw = s(value);
        let path = raw
            .strip_prefix("#/")
            .ok_or_else(|| format!("expected a local {name}"))?;
        let pointer = percent_encoding::percent_decode_str(path)
            .decode_utf8()
            .map_err(|_| format!("invalid {name} {raw}"))?;
        self.root
            .pointer(&format!("/{pointer}"))
            .ok_or_else(|| format!("missing {name} {raw}"))
    }

    pub fn resolve(&self, mut value: &'a V) -> Result<&'a V> {
        let mut seen = HashSet::new();
        while let Some(reference) = value.get("$ref") {
            if !seen.insert(s(reference)) {
                return Err(format!(
                    "cyclic {}$ref {}",
                    if self.demo { "" } else { "OpenAPI " },
                    s(reference)
                ));
            }
            value = self.target(reference)?;
        }
        Ok(value)
    }

    pub fn example(&self, media: &'a V) -> Result<Option<&'a V>> {
        if let Some(v) = media.get("example") {
            return Ok(Some(v));
        }
        if let Some(first) = media["examples"]
            .as_object()
            .and_then(|m| m.values().next())
        {
            if let Some(v) = self.resolve(first)?.get("value") {
                return Ok(Some(v));
            }
        }
        Ok(self.resolve(&media["schema"])?.get("example"))
    }
    fn body(&self, spec: &'a V) -> Result<Option<&'a V>> {
        self.example(&self.resolve(spec)?["content"]["application/json"])
    }

    pub fn parameters(&self, item: &'a V, op: &'a V) -> Result<Vec<&'a V>> {
        let mut result: Vec<&V> = Vec::new();
        for raw in array(&item["parameters"])
            .iter()
            .chain(array(&op["parameters"]))
        {
            let p = self.resolve(raw)?;
            if self.demo && matches!(s(&p["in"]), "cookie" | "header") {
                continue;
            }
            if !matches!(s(&p["in"]), "path" | "query" | "header" | "cookie")
                || p["name"].as_str().is_none_or(str::is_empty)
            {
                return Err("invalid parameter".into());
            }
            if let Some(prior) = result
                .iter_mut()
                .find(|v| v["in"] == p["in"] && v["name"] == p["name"])
            {
                *prior = p
            } else {
                result.push(p)
            }
        }
        Ok(result)
    }

    pub fn responses(&self, op: &'a V, heading: &str) -> Result<Vec<(&'a str, &'a V)>> {
        static STATUS: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^(?:[1-5](?:[0-9]{2}|XX)|default)$").unwrap());
        let mut result = Vec::new();
        for status in keys(&op["responses"]) {
            if self.demo && status.starts_with("x-") {
                continue;
            }
            let resp = self.resolve(&op["responses"][status])?;
            if !STATUS.is_match(status) || !resp["description"].is_string() {
                return Err(format!("{heading} invalid response {status}"));
            }
            result.push((status, resp));
        }
        if result.is_empty() {
            return Err(format!("{heading} missing responses"));
        }
        Ok(result)
    }
}

pub(super) fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn operation<'a>(
    method: &str,
    route: &str,
    item: &'a V,
    op: &'a V,
    spec: &Spec<'a>,
    locale: &str,
) -> Result<String> {
    let heading = format!("{method} {route}");
    let mut out = vec![format!("### {}", literal(&heading))];
    let t = |ko, en, ja| tr(locale, ko, en, ja);
    for key in ["operationId", "summary", "description"] {
        let v = s(&op[key]);
        if !v.is_empty() {
            out.push(if key == "operationId" {
                literal(v)
            } else {
                plain(v)
            })
        }
    }
    let mut target = format!("https://example.invalid{route}");
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    let mut rows = vec![];
    for p in spec.parameters(item, op)? {
        let schema = spec.resolve(&p["schema"])?;
        let name = s(&p["name"]);
        let at = s(&p["in"]);
        if let Some(sample) = [&p["example"], &schema["example"], &schema["default"]]
            .into_iter()
            .find(|v| !v.is_null())
        {
            if at == "path" {
                target = target.replace(&format!("{{{name}}}"), &encode(&display(sample)))
            }
            if at == "query" {
                query.append_pair(name, &display(sample));
            }
        }
        let required = at == "path" || p["required"] == true;
        rows.push(vec![
            literal(name),
            at.into(),
            if required {
                t("필수", "Required", "必須")
            } else {
                t("선택", "Optional", "任意")
            }
            .into(),
            plain(s(&p["description"])),
        ]);
    }
    if !rows.is_empty() {
        out.push(table(
            &[
                t("매개변수", "Parameter", "パラメーター"),
                t("위치", "Location", "場所"),
                t("구분", "Requirement", "必須区分"),
                t("설명", "Description", "説明"),
            ],
            rows,
        ));
    }
    let query = query.finish();
    if !query.is_empty() {
        target.push('?');
        target += &query
    }
    let mut curl = format!("curl -X {method} {}", quote(&target));
    if let Some(value) = spec.body(&op["requestBody"])? {
        curl += " \\\n  -H 'Content-Type: application/json' \\\n  --data-raw ";
        curl += &quote(&value.to_string())
    }
    out.push(format!(
        "**{}**",
        t("요청 예시", "Example request", "リクエスト例")
    ));
    out.push(fence("sh", &curl));
    for (status, resp) in spec.responses(op, &heading)? {
        out.push(format!("**{status}** · {}", plain(s(&resp["description"]))));
        if let Some(body) = spec.body(resp)? {
            out.push(fence("json", &format!("{body:#}")))
        }
    }
    Ok(out.join("\n\n"))
}
fn openapi(data: &V, locale: &str) -> Result<String> {
    let spec = Spec::new(data, false)?;
    let mut lines =
        vec![
            format!("> {}",tr(locale,
    "정적 예시입니다. 실제 요청을 보내지 않으며 예시 주소는 연결되지 않습니다.",
    "This is a static example. It sends no requests. The sample address does not resolve.",
    "これは静的な例です。リクエストは送信されません。例のアドレスには接続できません。")),
        ];
    for route in keys(&data["paths"]) {
        if route.starts_with("x-") {
            continue;
        }
        if !route.starts_with('/')
            || route.contains(['?', '#'])
            || route.contains(char::is_whitespace)
        {
            return Err(format!("invalid OpenAPI path {route}"));
        }
        let item = spec.resolve(&data["paths"][route])?;
        for method in [
            "get", "put", "post", "delete", "options", "head", "patch", "trace",
        ] {
            if let Some(op) = item.get(method) {
                lines.push(operation(
                    &method.to_uppercase(),
                    route,
                    item,
                    op,
                    &spec,
                    locale,
                )?)
            }
        }
    }
    if lines.len() < 2 {
        return Err("no OpenAPI operations found".into());
    }
    Ok(lines.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{json, Files};
    use sha2::{Digest, Sha256};
    fn expand_text(files: &Files, text: &str) -> Result<String> {
        expand(
            files,
            "docs",
            "docs/index.md",
            text,
            4,
            "ko",
            ("", &V::Null),
        )
        .map(|expanded| expanded.text)
    }

    #[test]
    fn nested_fences_and_quotes_are_inert() {
        let contents="## Plain Markdown\r\n\r\n````markdown\r\n```md\r\n:::snippet missing.ts\r\n```\r\n````\r\n~~~\r\n:::settings missing.yaml\r\n~~~\r\n    :::openapi api.yml\r\n> :::commands sample.yml";
        assert_eq!(expand_text(&Files::new(), contents).unwrap(), contents);
        let files = Files::from([(
            "docs/snippets/code.txt".into(),
            b"```\n:::snippet missing.ts\n```".to_vec(),
        )]);
        assert_eq!(
            expand_text(&files, ":::snippet ./snippets/code.txt").unwrap(),
            "\n````text\n```\n:::snippet missing.ts\n```\n````\n"
        );
    }

    #[test]
    fn catalogs_and_bounded_input() {
        let files=Files::from([
            ("docs/catalog.yml".into(),b"commands:\n  - { name: /home, description: 'go | [home](go)' }\nsettings:\n  - { key: wait, default: 0, unit: s, description: delay, restart: true }\n  - { key: notify, default: false, description: notice, restart: false }".to_vec()),
            ("docs/duplicate.yml".into(),b"commands: [{ name: a, description: A },{ name: a, description: B }]".to_vec()),
            ("docs/snippets/big.txt".into(),vec![b'x';512*1024+1]),
            ("docs/private.js".into(),b"secret".to_vec())
        ]);
        let text = expand_text(
            &files,
            ":::commands catalog.yml\n\n:::settings ./catalog.yml",
        )
        .unwrap();
        for sample in [
            "`/home`",
            "go \\| \\[home\\](go)",
            "`0` s",
            "`false`",
            "불필요",
        ] {
            assert!(text.contains(sample), "{text}")
        }
        assert!(!text.contains("권한"));
        let err = expand_text(&files, "# Title\n\n:::commands duplicate.yml").unwrap_err();
        assert!(err.contains("index.md:7 commands duplicate.yml") && err.contains("duplicate"));
        for invalid in [
            ":::snippet ../sample.js",
            ":::snippet private.js",
            ":::snippet snippets/sample.bin",
            ":::snippet snippets/big.txt",
            ":::openapi https://example.org/api.yml",
            ":::commands /catalog.yml",
        ] {
            assert!(expand_text(&files, invalid)
                .unwrap_err()
                .contains("index.md:5"))
        }
    }

    #[test]
    fn installation_examples_use_the_declared_tool_and_major() {
        let result=install(&json!({"tools":["npm","pnpm","yarn","bun","pip"],"npm":"@demo/kit","pip":"demo-kit","version":2,"axis":"tool"})).unwrap();
        for cmd in [
            "npm install @demo/kit@2",
            "pnpm add @demo/kit@2",
            "yarn add @demo/kit@2",
            "bun add @demo/kit@2",
            "python -m pip install \"demo-kit>=2,<3\"",
        ] {
            assert!(result.contains(cmd))
        }
        assert_eq!(
            install(&json!({"tools":["pip"],"pip":"example","version":"1.2.3"})).unwrap(),
            "```sh\npython -m pip install \"example==1.2.3\"\n```"
        );
        assert!(install(&json!({"tools":["npm"],"npm":"a b","version":1})).is_err());
        assert!(
            install(&json!({"tools":["npm","npm"],"npm":"a","version":1,"axis":"tool"})).is_err()
        );
        assert!(install(&json!({"tools":["npm","pnpm"],"npm":"a","version":1})).is_err());
    }

    #[test]
    fn verified_artifacts_match_file_version_size_and_digest() {
        let file = b"Guide\n";
        let digest = format!("{:x}", Sha256::digest(file));
        let mut files = Files::from([("docs/files/card.txt".into(), file.to_vec())]);
        let mut artifact = json!({"version":"1.0.0","os":"Windows","cpu":"x64","bytes":6,"sha256":digest,"file":"card.txt"});
        let mut make = |item: &V| {
            files.insert(
                "docs/files/release.json".into(),
                json!({"version":"1.0.0","artifacts":[item]})
                    .to_string()
                    .into_bytes(),
            );
            expand_text(&files, ":::artifacts ./files/release.json")
        };
        let text = make(&artifact).unwrap();
        assert!(text.contains("(./files/card.txt \"download\")") && text.contains(&digest));
        for field in ["version", "os", "cpu", "file", "bytes", "sha256"] {
            let before = artifact[field].take();
            assert!(make(&artifact).is_err());
            artifact[field] = before
        }
        artifact["bytes"] = json!(1);
        assert!(make(&artifact).unwrap_err().contains("size mismatch"));
        artifact["bytes"] = json!(6);
        artifact["sha256"] = json!("0".repeat(64));
        assert!(make(&artifact).unwrap_err().contains("SHA-256 mismatch"));
    }

    #[test]
    fn openapi_examples_are_local_only_and_resolve_references() {
        let media = json!({"application/json":{"example":{"title":"Reader's copy"}}});
        let mut spec = json!({"openapi":"3.1.0","servers":[{"url":"https://private.invalid/"}],"paths":{
            "/projects/{id}":{"parameters":[{"$ref":"#/components/parameters/id"}],
            "post":{"operationId":"saveProject","parameters":[{"in":"query","name":"review","example":false},
            {"in":"header","name":"Sample","example":"header-value"}],"requestBody":{"content":media},"responses":{
            "201":{"description":"Saved","content":media},"400":{"description":"Check name"}}}}},
            "components":{"parameters":{"id":{"in":"path","name":"id","example":"A/B"}},"schemas":{"Tree":{"items":{"$ref":"#/components/schemas/Tree"}}}}});
        let output = openapi(&spec, "en").unwrap();
        assert!(
            output.contains("curl -X POST 'https://example.invalid/projects/A%2FB?review=false'")
        );
        assert!(output.contains("Reader'\\''s copy"));
        assert!(!output.contains("private.invalid") && !output.contains("header-value"));
        spec["components"]["parameters"]["id"] = json!({"$ref":"#/components/parameters/id"});
        assert!(openapi(&spec, "en").unwrap_err().contains("cyclic"));
        spec["components"]["parameters"]["id"] = json!({"$ref":"https://example.invalid"});
        assert!(openapi(&spec, "en").unwrap_err().contains("local OpenAPI"));
    }
}
