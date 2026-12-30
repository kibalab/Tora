use super::*;
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Default, Debug)]
pub(crate) struct Entry {
    pub path: String,
    pub slug: String,
    pub label: Option<String>,
}

fn menu(c: &Value) -> Result<Vec<Entry>> {
    let mut items = Vec::new();
    for e in c["projects"].as_array().into_iter().flatten() {
        let path = e["path"]
            .as_str()
            .ok_or_else(|| Error::bad("등록된 프로젝트를 선택하세요."))?;
        items.push(Entry {
            path: path.into(),
            slug: e["slug"].as_str().unwrap_or_else(|| name(path)).into(),
            label: e["label"].as_str().map(String::from),
        });
    }
    let position = c["projectPosition"].as_u64().unwrap_or(0) as usize;
    if position > items.len() {
        return Err(Error::bad("프로젝트 순서를 확인하세요."));
    }
    items.insert(position, Entry::default());
    Ok(items)
}

fn available(part: &str) -> bool {
    safe_part(part, false)
        && !device_name(part)
        && !matches!(
            part.to_ascii_lowercase().as_str(),
            "docs"
                | "translations"
                | "editions"
                | "components"
                | "shared"
                | "node_modules"
                | "dist"
        )
}
fn folder_error() -> Error {
    Error::new(404, "등록된 프로젝트를 선택하세요.")
}
pub(super) fn folder(store: &impl Store, input: &Value) -> Result<String> {
    let path = match input.get("project") {
        None => "",
        Some(v) => v.as_str().ok_or_else(folder_error)?,
    };
    if !path.is_empty()
        && (!safe_part(path, true)
            || !menu(&store.config("")?)?
                .iter()
                .any(|entry| entry.path == path)
            || store.kind(path)? != Some(Kind::Directory))
    {
        return Err(folder_error());
    }
    Ok(path.to_owned())
}

fn title(store: &impl Store, path: &str, c: &Value, mdx: bool) -> Result<String> {
    if let Some(t) = c["title"].as_str().filter(|s| !s.trim().is_empty()) {
        return Ok(t.into());
    }
    let docs = join(path, "docs");
    for file in ["index.md", "index.mdx"] {
        if !markdown(file, mdx) {
            continue;
        }
        let source = join(&docs, file);
        if store.kind(&source)? != Some(Kind::File) {
            continue;
        }
        let Ok(raw) = store.snapshot(&source) else {
            continue;
        };
        let body = normalized(&raw.raw);
        let mut after = &body[..];
        if let Some(start) = after.strip_prefix("---\n") {
            if let Some((front, rest)) = start
                .split_once("\n---\n")
                .or_else(|| start.strip_suffix("\n---").map(|head| (head, "")))
            {
                let f = tora_core::yaml(front, &source)?;
                if let Some(t) = f["title"].as_str().filter(|s| !s.trim().is_empty()) {
                    return Ok(t.into());
                }
                after = rest;
            }
        }
        if let Some(heading) = after.lines().find_map(|line| {
            line.strip_prefix('#')
                .filter(|s| s.starts_with(char::is_whitespace) && !s.trim().is_empty())
        }) {
            return Ok(heading.trim().into());
        }
    }
    Ok(store.basename(path).into())
}

fn generated(store: &impl Store, path: &str) -> Result<bool> {
    Ok(store.inside_output(path) || store.kind(&join(path, ".tora-output"))?.is_some())
}

fn candidates(store: &impl Store, registered: &BTreeSet<String>, mdx: bool) -> Vec<Value> {
    let mut out = vec![];
    let mut queue = VecDeque::from([String::new()]);
    let (mut visited, mut queued) = (0, 1);
    'search: while let Some(parent) = queue.pop_front() {
        let Ok(parts) = store.entries(&parent) else {
            continue;
        };
        for part in parts {
            visited += 1;
            if visited > 1600 || out.len() >= 100 {
                break 'search;
            }
            if !available(&part) {
                continue;
            }
            let path = join(&parent, &part);
            if registered.contains(&path.to_lowercase())
                || !matches!(store.kind(&path), Ok(Some(Kind::Directory)))
                || generated(store, &path).unwrap_or(true)
            {
                continue;
            }
            let has_index = ["docs/index.md", "docs/index.mdx"].iter().any(|file| {
                markdown(file, mdx)
                    && matches!(store.kind(&join(&path, file)), Ok(Some(Kind::File)))
            });
            if has_index {
                let Ok(c) = store.config(&path) else {
                    continue;
                };
                if c["projects"].as_array().is_some_and(|a| !a.is_empty()) {
                    continue;
                }
                if let Ok(label) = title(store, &path, &c, mdx) {
                    out.push(json!({"path":path,"label":label}));
                }
            } else if queued < 400 && path.split('/').count() < 4 {
                queue.push_back(path);
                queued += 1;
            }
        }
    }
    out.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    out
}

pub(super) fn list(store: &impl Store, mdx: bool, discover: bool) -> Result<Value> {
    let settings = store.snapshot("tora.yml")?;
    let main = config(&settings.raw)?;
    let mut items = vec![];
    let mut registered = BTreeSet::new();
    for entry in menu(&main)? {
        let path = &entry.path;
        registered.insert(path.to_lowercase());
        let desc = (|| -> Result<(String, bool)> {
            let t = if path.is_empty() {
                title(store, path, &main, mdx)?
            } else {
                if store.kind(path)? != Some(Kind::Directory) {
                    return Err(folder_error());
                }
                title(store, path, &store.config(path)?, mdx)?
            };
            Ok((t, store.kind(&join(path, "docs"))? != Some(Kind::Directory)))
        })();
        let (name, missing) = desc.unwrap_or_else(|_| (store.basename(path).to_owned(), true));
        items.push(json!({
          "path":path,"slug":entry.slug,"title":name,"label":entry.label.as_ref().unwrap_or(&name),
          "customLabel":entry.label.as_deref().unwrap_or(""),"root":path.is_empty(),"missing":missing
        }));
    }
    let discovered = if discover {
        candidates(store, &registered, mdx)
    } else {
        vec![]
    };
    let choices: Vec<_> = templates()
        .as_object()
        .unwrap()
        .iter()
        .map(|(value, row)| json!({"value":value,"label":row[0]}))
        .collect();
    Ok(
        json!({"version":settings.version,"items":items,"templates":choices,"candidates":discovered}),
    )
}

fn destination(store: &impl Store, path: &str, creating: bool) -> Result<()> {
    if path.encode_utf16().count() > 320 || !path.split('/').all(available) {
        return Err(Error::bad("문서·출력 폴더 밖의 상대 경로를 입력하세요. 폴더 이름에는 공백 대신 하이픈을 사용하세요."));
    }
    let mut dir = String::new();
    for part in path.split('/') {
        dir = join(&dir, part);
        if !matches!(store.kind(&dir)?, None | Some(Kind::Directory)) || generated(store, &dir)? {
            return Err(Error::bad("로컬 프로젝트 폴더를 선택하세요."));
        }
    }
    if store.contains_output(path) {
        return Err(Error::bad("출력 경로와 별도의 프로젝트 폴더를 선택하세요."));
    }
    if creating && store.kind(path)?.is_some() {
        return Err(Error::bad(
            "이미 있는 폴더입니다. 기존 프로젝트를 연결하거나 새 경로를 입력하세요.",
        ));
    }
    if !creating {
        if store.kind(&join(path, "docs"))? != Some(Kind::Directory) {
            return Err(Error::bad("문서가 있는 프로젝트 폴더를 선택하세요."));
        }
        store.config(path)?;
    }
    Ok(())
}
fn validation_error(message: String) -> Error {
    if message.starts_with("Project slug conflicts") {
        Error::bad("이 주소에는 이미 문서나 리디렉션이 있습니다. 다른 주소를 입력하세요.")
    } else if message.contains(": duplicate project label ") {
        Error::bad("다른 프로젝트와 표시 이름이 겹칩니다.")
    } else if message.contains(": duplicate project id ") {
        Error::bad("프로젝트 식별자가 겹칩니다. 새 프로젝트는 다른 이름을 사용하고, 기존 프로젝트는 고유한 id를 확인하세요.")
    } else if message.contains(": declare all projects") {
        Error::bad(
            "다른 프로젝트를 포함한 위키입니다. 각 프로젝트를 루트에서 개별적으로 연결하세요.",
        )
    } else {
        message.into()
    }
}

pub(super) fn change<S: Store>(store: &mut S, mdx: bool, input: &Value) -> Result<Value> {
    let settings = store.snapshot("tora.yml")?;
    if input["version"] != settings.version {
        return Err(Error::new(
            409,
            "다른 곳에서 프로젝트가 변경되었습니다. 목록을 다시 불러오세요.",
        ));
    }
    let main = config(&settings.raw)?;
    let mut items = menu(&main)?;
    let op = input["op"].as_str().unwrap_or("");
    let path = input["path"].as_str().ok_or_else(folder_error)?;
    let current = items.iter().position(|e| e.path == path);
    let adding = matches!(op, "create" | "attach");
    if !adding && current.is_none() {
        return Err(Error::bad("등록된 프로젝트를 선택하세요."));
    }
    if path.is_empty() && op != "move" {
        return Err(Error::bad("기본 프로젝트는 순서만 변경할 수 있습니다."));
    }
    let mut label = None;
    match op {
        "move" => {
            let next = input["index"]
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|i| *i < items.len())
                .ok_or_else(|| Error::bad("이동할 순서를 확인하세요."))?;
            if current == Some(next) {
                return list(store, mdx, true);
            }
            let item = items.remove(current.unwrap());
            items.insert(next, item);
        }
        "remove" => {
            items.remove(current.unwrap());
        }
        "create" | "attach" | "update" => {
            if adding {
                destination(store, path, op == "create")?;
                if items
                    .iter()
                    .any(|e| e.path.to_lowercase() == path.to_lowercase())
                {
                    return Err(Error::bad("이미 등록한 프로젝트입니다."));
                }
            }
            if let Some(v) = input.get("label") {
                let text = v
                    .as_str()
                    .filter(|s| s.encode_utf16().count() <= 120 && !s.chars().any(|c| c < ' '))
                    .ok_or_else(|| Error::bad("이름은 120자 이내로 한 줄에 입력하세요."))?;
                if !text.trim().is_empty() {
                    label = Some(text.trim().to_owned());
                }
            }
            let slug = match input.get("slug") {
                None | Some(Value::Null) => current
                    .map(|i| items[i].slug.as_str())
                    .unwrap_or_else(|| name(path)),
                Some(v) => v.as_str().unwrap_or(""),
            };
            if !safe_part(slug, false) || slug.encode_utf16().count() > 100 {
                return Err(Error::bad(
                    "주소는 100자 이내의 문자, 숫자, 점, 하이픈, 밑줄로 입력하세요.",
                ));
            }
            if items
                .iter()
                .enumerate()
                .any(|(i, e)| Some(i) != current && e.slug.to_lowercase() == slug.to_lowercase())
            {
                return Err(Error::bad("이미 사용 중인 프로젝트 주소입니다."));
            }
            let entry = Entry {
                path: path.into(),
                slug: slug.into(),
                label: if op == "create" { None } else { label.clone() },
            };
            if adding {
                items.push(entry)
            } else {
                items[current.unwrap()] = entry;
            }
        }
        _ => return Err(Error::bad("알 수 없는 프로젝트 작업입니다.")),
    }
    let proposed = settings::prepare(&settings.raw, &items)?;
    if proposed.len() > MAX {
        return Err(Error::new(413, "저장할 tora.yml이 1 MiB를 넘습니다."));
    }
    config(&proposed)?;
    let commit = |s: &mut S| {
        // Allow repairing missing children one by one.
        if adding || op == "update" {
            s.validate(&proposed).map_err(validation_error)?;
        }
        s.save("tora.yml", &settings, proposed.as_bytes())
    };
    if op == "create" {
        let label = label.ok_or_else(|| Error::bad("프로젝트 이름을 입력하세요."))?;
        let locale = main["locale"]
            .as_str()
            .filter(|l| *l != "und")
            .unwrap_or("ko");
        let template = input
            .get("template")
            .map_or("blank", |t| t.as_str().unwrap_or(""));
        let files = starter(template, &label, locale)?;
        store.publish(path, &files, commit)?;
    } else {
        commit(store)?;
    }
    list(store, mdx, true)
}
