use super::*;
use regex::Regex;
use std::{
    io::{Cursor, Write},
    sync::LazyLock,
};
use tora_core::{compile, config, reader_assets, Options, Source};
use tora_editor_core::{preview_memory, request_memory, starter, templates};

fn start(request: &Value) -> Result<Reply> {
    let title = request["title"]
        .as_str()
        .filter(|s| {
            !s.trim().is_empty() && s.encode_utf16().count() <= 120 && !s.chars().any(|c| c < ' ')
        })
        .ok_or_else(|| bad("이름은 120자 이내로 한 줄에 입력하세요."))?
        .trim();
    let template = request
        .get("template")
        .map_or(Some("blank"), Value::as_str)
        .ok_or_else(|| bad("템플릿을 선택하세요."))?;
    let locale = request
        .get("locale")
        .map_or(Some("ko"), Value::as_str)
        .filter(|l| matches!(*l, "ko" | "en" | "ja"))
        .ok_or_else(|| bad("문서 언어를 선택하세요."))?;
    let files = starter(template, title, locale)?;
    let info = json!({"title":title,"template":template,"locale":locale});
    Ok(Reply {
        result: json!({"info":info,"templates":templates()}),
        files: Some(files),
        archive: None,
    })
}

fn filename(title: &str) -> String {
    static INVALID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}_. -]+").unwrap());
    static RESERVED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(con|prn|aux|nul|com\d|lpt\d)(?:\.|$)").unwrap());
    let safe = INVALID.replace_all(title, "-");
    let safe = safe.trim_matches(['.', ' ']);
    let name = if safe.is_empty() { "Tora" } else { safe };
    format!(
        "{}{name}.zip",
        if RESERVED.is_match(name) { "Tora-" } else { "" }
    )
}

fn archive(name: &str, files: &Files) -> Result<Reply> {
    let c = config(
        std::str::from_utf8(files.get("tora.yml").map_or(&[], Vec::as_slice))
            .map_err(|_| invalid())?,
    )?;
    let mut registered = vec![String::new()];
    for p in c["projects"].as_array().into_iter().flatten() {
        registered.push(format!("{}/", p["path"].as_str().ok_or_else(invalid)?));
    }
    let mut dependencies = std::collections::BTreeSet::new();
    for prefix in &registered {
        let folder = prefix.trim_end_matches('/');
        for path in tora_editor_core::archive_dependencies(files, folder, &files.settings(folder)?)?
        {
            dependencies.insert(format!("{prefix}{path}"));
        }
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // Detached projects remain in local browser storage and are deliberately
    // excluded from the downloadable sources.
    for (key, bytes) in files {
        if !dependencies.contains(key)
            && !registered
                .iter()
                .filter_map(|prefix| key.strip_prefix(prefix))
                .any(|s| {
                    s == "tora.yml"
                        || [
                            "docs/",
                            "translations/",
                            "editions/",
                            "shared/",
                            "components/",
                        ]
                        .iter()
                        .any(|root| s.starts_with(root))
                })
        {
            continue;
        }
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(6));
        zip.start_file(key, options).map_err(|e| e.to_string())?;
        zip.write_all(bytes)?;
    }
    zip.start_file(".gitignore", zip::write::SimpleFileOptions::default())
        .map_err(|e| e.to_string())?;
    zip.write_all(tora_editor_core::PROJECT_IGNORE)?;
    let data = zip.finish().map_err(|e| e.to_string())?.into_inner();
    Ok(Reply {
        result: json!({"name":filename(name)}),
        archive: Some(data),
        files: None,
    })
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn preview(base: &str, request: &Value, files: Files) -> Result<Reply> {
    static SEARCH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"<script defer src="(?:\.{1,2}/)*assets/search-[a-f0-9]+\.js"></script>"#)
            .unwrap()
    });
    static ICON: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<link rel="icon" href="[^"]*">"#).unwrap());
    static ASSET: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(src|href)="(?:\.{1,2}/)*(assets/[^"]+)""#).unwrap());
    if !base.starts_with('/')
        || base.starts_with("//")
        || !base.ends_with('/')
        || base.contains(['\\', '?', '#'])
    {
        return Err(invalid());
    }
    let (project, file) = preview_memory(&files, false, request)?;
    let source = if project.is_empty() {
        files
    } else {
        let cut = project + "/";
        files
            .into_iter()
            .filter_map(|(key, bytes)| Some((key.strip_prefix(&cut)?.to_owned(), bytes)))
            .collect()
    };
    let opts = Options {
        draft: Some((
            file,
            request["text"].as_str().ok_or_else(invalid)?.to_owned(),
        )),
        ..Default::default()
    };
    let draft = compile(&source, &opts)?;
    let url = draft.draft["url"].as_str().ok_or_else(invalid)?;
    let html =
        std::str::from_utf8(draft.files.get(url).ok_or_else(invalid)?).map_err(|_| invalid())?;
    let (head, tail) = html.split_once("</head>").ok_or_else(invalid)?;
    let prefix = format!("{base}__preview__/");
    let head = head.replacen(
        "<head>",
        &format!(r#"<head><base href="{}{}">"#, escape(&prefix), escape(url)),
        1,
    );
    let head = SEARCH.replace_all(&head, "");
    let head = ICON.replace_all(&head, "");
    let mut page = String::new();
    let mut last = 0;
    for cap in ASSET.captures_iter(&head) {
        let span = cap.get(0).unwrap().range();
        page.push_str(&head[last..span.start]);
        // A preview can only load an exact built-in reader asset. Never
        // splice source text into a script, link, filename or data URL.
        let data = draft.files.get(&cap[2]).ok_or_else(invalid)?;
        let name = reader_assets()
            .iter()
            .find(|(_, bytes)| *bytes == data)
            .map(|(name, _)| name)
            .ok_or_else(|| bad("미리보기 파일을 읽을 수 없습니다."))?;
        page.push_str(&format!(r#"{}="{}assets/{name}""#, &cap[1], escape(base)));
        last = span.end;
    }
    page.push_str(&head[last..]);
    page.push_str(&format!(
        r#"<link rel="stylesheet" href="{}editor-frame.css"></head>"#,
        escape(base)
    ));
    page.push_str(tail);
    Ok(Reply::plain(
        json!({"prefix":prefix,"path":url,"html":page,"pages":draft.draft["pages"],"live":draft.draft["live"]}),
    ))
}
pub(super) fn execute(header: &Value, mut files: Files) -> Result<Reply> {
    let request = &header["command"];
    let action = request["action"].as_str().ok_or_else(invalid)?;
    let name = header["name"].as_str().unwrap_or("Tora");
    match action {
        "workspaces" | "open" | "remove" => Ok(Reply::plain(json!({"templates":templates()}))),
        "start" => start(request),
        "preview" => preview(header["base"].as_str().ok_or_else(invalid)?, request, files),
        "export" => archive(name, &files),
        _ => {
            let result = request_memory(&mut files, name, false, request, &|text, source| {
                compile(
                    source,
                    &Options {
                        settings: Some(text.to_owned()),
                        ..Default::default()
                    },
                )
                .map(|_| ())
            })?;
            Ok(Reply {
                result,
                files: matches!(
                    action,
                    "save" | "create" | "project" | "review" | "translate" | "locale-add"
                )
                .then_some(files),
                archive: None,
            })
        }
    }
}
