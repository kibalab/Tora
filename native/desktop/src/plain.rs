//! Adapt loose Markdown notes in the Reader's disposable scratch project.
//! Only the scratch tree is rewritten. The actual manual stays read-only.
use crate::*;
use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
use regex::{Captures, Regex};
use std::collections::HashMap;
use tora_core::{Disk, Source};

const ESCAPE: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'#')
    .add(b'?')
    .add(b'(')
    .add(b')')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'"')
    .add(b'[')
    .add(b']');
fn relative(dir: &str, file: &str) -> String {
    let mut from: Vec<_> = dir.split('/').filter(|x| !x.is_empty()).collect();
    let mut to: Vec<_> = file.split('/').collect();
    let shared = from.iter().zip(&to).take_while(|(x, y)| x == y).count();
    from.drain(..shared);
    to.drain(..shared);
    let path = "../".repeat(from.len()) + &to.join("/");
    utf8_percent_encode(&path, ESCAPE).to_string()
}

pub fn normalize(root: &Path) -> Result<()> {
    let disk = Disk::new(root)?;
    let files = disk.documents("docs")?;
    let mut by_name = HashMap::new();
    for file in &files {
        let key = file.rsplit('/').next().unwrap().trim_end_matches(".md");
        by_name
            .entry(key)
            .and_modify(|prev| *prev = "")
            .or_insert(file.as_str());
    }
    let mut index = String::new();
    let mut manual = "사용 설명서".to_string();
    let header = Regex::new(r"(?s)\A---\n.*?\n---(?:\n|\z)")?;
    let heading = Regex::new(r"(?m)^# +(.+)$")?;
    let note = Regex::new(r"\[\[([^\]|\n]+)(?:\|([^\]\n]+))?\]\]")?;
    for file in &files {
        let raw = disk.text(file)?;
        let (info, text) = raw.split_once('\n').ok_or("잘못된 문서 정보입니다.")?;
        let info: Value = serde_json::from_str(info)?;
        let ordinal = info["ordinal"].as_u64().ok_or("잘못된 문서 순서입니다.")?;
        let name = &file["docs/".len()..];
        let dir = file.rsplit_once('/').unwrap().0;
        let group = dir.strip_prefix("docs/").unwrap_or("");
        let text = text
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let text = header.replace(&text, "");
        let first = heading.captures(&text);
        let title = first.as_ref().map_or_else(
            || name.rsplit('/').next().unwrap().trim_end_matches(".md"),
            |cap| cap.get(1).unwrap().as_str().trim(),
        );
        let id = if name == "index.md" {
            if first.is_some() {
                manual = title.to_owned()
            }
            "index".into()
        } else {
            format!("note-{ordinal}")
        };
        let mut seen = false;
        let content = heading.replace_all(&text, |cap: &Captures<'_>| {
            if std::mem::replace(&mut seen, true) {
                format!("## {}", &cap[1])
            } else {
                String::new()
            }
        });
        let content = note.replace_all(&content, |cap: &Captures<'_>| {
            let key = cap.get(1).unwrap().as_str();
            let label = cap.get(2).map_or(key, |v| v.as_str());
            if let Some(target) = by_name
                .get(key.trim_end_matches(".md"))
                .filter(|v| !v.is_empty())
            {
                format!("[{label}]({})", relative(dir, target))
            } else {
                label.to_owned()
            }
        });
        // JSON string literals are also quoted YAML scalars.
        let data = format!(
            "---\nid: {id}\nslug: {id}\ntitle: {}\ngroup: {}\n---\n\n{content}",
            Value::from(title),
            Value::from(group)
        );
        fs::write(root.join(file), data)?;
        index += &format!(
            "- [{}]({})\n",
            title.replace(['[', ']', '\\'], ""),
            relative("docs", file)
        );
    }
    if !disk.exists("docs/index.md") {
        fs::write(
            root.join("docs/index.md"),
            format!("# 문서 목록\n\n{index}"),
        )?;
    }
    fs::write(
        root.join("tora.yml"),
        format!("title: {}\nlocale: ko\n", Value::from(manual)),
    )?;
    Ok(())
}
