//! All editor surfaces and the CLI use the same translation/edition model.
//! Paths are derived from the configured document trees and matching page IDs.
//! Requests never get to name an arbitrary sidecar or a destination directory.
use super::*;
use std::collections::BTreeSet;
mod locale;
mod paragraphs;
mod signature;

struct Page {
    path: String,
    relative: String,
    title: String,
    signature: Value,
    version: String,
    source: String,
}
struct Column {
    id: String,
    label: String,
    tree: String,
    pages: BTreeMap<String, Page>,
}

fn column(root: &str, c: &Value, edition: &str, lang: &str, by_edition: bool) -> Column {
    let dir = if lang == c["locale"] {
        "docs".into()
    } else {
        format!("translations/{lang}")
    };
    let tree = if edition == c["edition"] {
        dir
    } else {
        format!("editions/{edition}/{dir}")
    };
    let (id, entry) = if by_edition {
        (edition, &c["editions"][edition])
    } else {
        (lang, &c["locales"][lang])
    };
    Column {
        id: id.to_owned(),
        label: entry["label"].as_str().unwrap_or(id).to_owned(),
        tree: join(root, &tree),
        pages: BTreeMap::new(),
    }
}
fn choose<'a>(
    settings: &Value,
    key: &str,
    desired: &'a Value,
    default: &'a str,
) -> Result<&'a str> {
    let id = desired.as_str().unwrap_or(default);
    if settings[key].get(id).is_none() {
        return Err(Error::bad(format!(
            "tora.yml의 {key} 항목을 확인하세요. {id}"
        )));
    }
    Ok(id)
}
fn ids(c: &Value, list: &str, primary: &str) -> Vec<String> {
    let mut ids: Vec<_> = c[list].as_object().unwrap().keys().cloned().collect();
    ids.sort_by_key(|key| key != primary);
    ids
}

fn read_pages(
    store: &impl Store,
    folder: &str,
    mdx: bool,
    c: &Value,
    columns: &mut [Column],
    selected: Option<&str>,
) -> Result<BTreeSet<String>> {
    let mut ids = BTreeSet::new();
    for col in columns {
        let dir = col
            .tree
            .strip_prefix(&format!("{folder}/"))
            .unwrap_or(&col.tree);
        let prefix = format!("{dir}/");
        let nav = signature::navigation(store, &join(&col.tree, "nav.yml"))?;
        for file in files_in(store, folder, mdx, vec![dir.to_owned()])? {
            let Some(relative) = file.strip_prefix(&prefix) else {
                continue;
            };
            let path = join(folder, &file);
            let snap = store.snapshot(&path)?;
            let source = normalized(&snap.raw);
            let inputs = signature::Inputs {
                store,
                root: folder,
                tree: &col.tree,
                path: &path,
                config: c,
            };
            let Some((id, title, signature)) =
                signature::analyze(&inputs, relative, &source, &nav, selected)?
            else {
                continue;
            };
            ids.insert(id.clone());
            let page = Page {
                path: file.clone(),
                relative: relative.to_owned(),
                title,
                signature,
                source,
                version: snap.version,
            };
            if col.pages.insert(id.clone(), page).is_some() {
                return Err(Error::new(
                    422,
                    format!("{file} · 중복된 문서 ID입니다. {id}"),
                ));
            }
        }
    }
    Ok(ids)
}

const MARKER: &str = "Tora translation review v1 ";
fn history(raw: Option<&str>) -> Result<Option<(&str, &str)>> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    raw.strip_prefix(MARKER)
        .and_then(|s| s.split_once('\n'))
        .filter(|(hash, _)| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(Some)
        .ok_or_else(|| {
            Error::new(
                409,
                "기존 .tora-source 파일이 올바른 검토 기록이 아닙니다. 원본 파일을 확인하세요.",
            )
        })
}
fn hash(v: &Value) -> String {
    digest(v.to_string().as_bytes())
}
fn token(
    c: &Snapshot,
    source: &Page,
    target: Option<&Page>,
    sidecar: &Snapshot,
    language: &str,
) -> String {
    hash(&json!([
        c.version,
        source.path,
        source.version,
        source.signature,
        language,
        target.map(|page| (&page.path, &page.version, &page.signature)),
        sidecar.version
    ]))
}
fn current(store: &impl Store, root: &str, page: &Page) -> Result<()> {
    if store.snapshot(&join(root, &page.path))?.version != page.version {
        return Err(Error::stale(&page.path));
    }
    Ok(())
}
struct Review<'a> {
    folder: &'a str,
    config: &'a Snapshot,
    id: &'a str,
    lang: &'a Column,
    source: &'a Page,
}
impl Review<'_> {
    fn cell(&self, store: &mut impl Store, input: &Value, detail: bool) -> Result<Value> {
        let Self {
            folder,
            config,
            id,
            lang,
            source,
        } = *self;
        let target = lang.pages.get(id);
        let sidecar_path = target.map(|p| join(folder, &format!("{}.tora-source", p.path)));
        let sidecar = match &sidecar_path {
            Some(path) => store.snapshot(path)?,
            None => Snapshot::new(None)?,
        };
        // A checkout may convert .tora-source to CRLF independently of the
        // Markdown files. Keep the unmodified snapshot for exclusive writes.
        let record = (sidecar.version != "absent").then(|| normalized(&sidecar.raw));
        let history = history(record.as_deref())?;
        let signature = target
            .map(|page| hash(&json!([source.signature, page.signature])))
            .unwrap_or_default();
        let issues = target
            .map(|page| signature::mismatches(&source.signature, &page.signature))
            .unwrap_or_default();
        let status = match (target, history) {
            (None, _) => "missing",
            (_, Some((s, raw))) if s == signature && raw == source.source => "current",
            (_, Some(_)) => "stale",
            (_, None) if !issues.is_empty() => "stale",
            _ => "unreviewed",
        };
        let version = token(config, source, target, &sidecar, &lang.id);
        if detail && matches!(input["action"].as_str(), Some("review" | "translate")) {
            if input["token"] != version
                || store.snapshot(&join(folder, "tora.yml"))?.version != config.version
            {
                return Err(Error::new(
                    409,
                    "검토 중 파일이 바뀌었습니다. 새로 고침 후 다시 확인하세요.",
                ));
            }
            current(store, folder, source)?;
            if input["action"] == "translate" {
                if target.is_some() {
                    return Err(Error::new(409, "이미 번역 문서가 있습니다."));
                }
                let dest = join(&lang.tree, &source.relative);
                if !dest.split('/').all(valid_part)
                    || store.kind(&dest)?.is_some()
                    || store.inside_output(&dest)
                {
                    return Err(Error::new(
                        409,
                        "번역 경로에 다른 문서가 있거나 사용할 수 없는 경로입니다.",
                    ));
                }
                store.add_page(&dest, source.source.as_bytes())?;
                return Ok(
                    json!({"file":dest.strip_prefix(&format!("{folder}/")).unwrap_or(&dest)}),
                );
            }
            let page = target.ok_or_else(|| Error::bad("번역 문서를 먼저 만드세요."))?;
            current(store, folder, page)?;
            let record = format!("{MARKER}{signature}\n{}", source.source);
            if record.len() > MAX {
                return Err(Error::new(413, "검토 기록이 1 MiB를 넘습니다."));
            }
            store.save(&sidecar_path.unwrap(), &sidecar, record.as_bytes())?;
            return Ok(json!({"status":"current"}));
        }
        let mut cell = json!({"label":lang.label,"lang":lang.id,"status":status,"file":target.map(|p|&p.path),"issues":issues,"token":version});
        if detail {
            cell["source"] = json!(source.path);
            cell["original"] = json!(source.source);
            cell["translation"] = json!(target.map(|p| &p.source));
            cell["changes"] = history
                .map(|(_, reviewed)| json!(paragraphs::diff(reviewed, &source.source)))
                .unwrap_or(Value::Null);
        }
        Ok(cell)
    }
}

pub(super) fn handle(
    store: &mut impl Store,
    folder: &str,
    mdx: bool,
    input: &Value,
) -> Result<Value> {
    let settings = store.snapshot(&join(folder, "tora.yml"))?;
    if input["action"] == "locale-add" {
        return locale::add(store, folder, input, &settings);
    }
    let c = config(&settings.raw)?;
    let source = c["locale"].as_str().unwrap();
    let default = c["edition"].as_str().unwrap();
    let locale = choose(&c, "locales", &input["locale"], source)?;
    let edition = choose(&c, "editions", &input["edition"], default)?;
    let locales = ids(&c, "locales", source);
    let editions = ids(&c, "editions", default);
    let from = input["from"].as_str();
    let detail = input["action"] != "translations";
    if !input["from"].is_null() && from.is_none() {
        return Err(Error::bad("비교할 문서판을 선택하세요."));
    }
    let mut columns: Vec<_> = if let Some(old) = from {
        if old == edition
            || c["editions"].get(old).is_none()
            || (detail && input["action"] != "compare")
        {
            return Err(Error::bad("서로 다른 두 문서판을 선택하세요."));
        }
        [old, edition]
            .iter()
            .map(|ed| column(folder, &c, ed, locale, true))
            .collect()
    } else {
        locales
            .iter()
            .filter(|lang| !detail || lang.as_str() == source || input["lang"] == lang.as_str())
            .map(|lang| column(folder, &c, edition, lang, false))
            .collect()
    };
    let selected = detail.then(|| input["id"].as_str().unwrap_or_default());
    let ids = read_pages(store, folder, mdx, &c, &mut columns, selected)?;
    let mut rows = vec![];
    let mut pending = 0;
    for id in ids {
        let original = columns[0].pages.get(&id);
        let title = columns
            .iter()
            .find_map(|col| col.pages.get(&id))
            .unwrap()
            .title
            .as_str();
        if from.is_some() {
            let now = columns[1].pages.get(&id);
            let state = match (original, now) {
                (None, _) => "added",
                (_, None) => "removed",
                (Some(old), Some(new))
                    if old.source == new.source
                        && old.signature == new.signature
                        && old.relative == new.relative =>
                {
                    "same"
                }
                _ => "changed",
            };
            let issues = match (original, now) {
                (Some(a), Some(b)) => signature::mismatches(&a.signature, &b.signature),
                _ => vec![],
            };
            let mut row = json!({"id":id,"title":now.map_or(title,|p|p.title.as_str()),"status":state,
                "issues":issues,"source":original.map(|p|&p.path),"file":now.map(|p|&p.path),
                "cells":[{"label":columns[0].label,"file":original.map(|p|&p.path),"status":if original.is_some(){"source"}else{"missing"}},
                        {"label":columns[1].label,"file":now.map(|p|&p.path),"status":state}]});
            if detail || input["changes"] == true {
                let before = original.map_or("", |p| &p.source);
                let after = now.map_or("", |p| &p.source);
                row["changes"] = json!(paragraphs::diff(before, after));
            }
            if detail {
                return Ok(row);
            }
            rows.push(row);
            continue;
        }
        let mut cells = vec![];
        for (index, col) in columns.iter().enumerate() {
            if detail && input["lang"] != col.id {
                continue;
            }
            let item = col.pages.get(&id);
            let cell = if let Some(page) = original.filter(|_| index > 0) {
                Review {
                    folder,
                    config: &settings,
                    id: &id,
                    lang: col,
                    source: page,
                }
                .cell(store, input, detail)?
            } else {
                if detail && input["action"] != "compare" {
                    return Err(Error::bad("원문과 번역 언어를 확인하세요."));
                }
                let state = match (original, item) {
                    (Some(_), _) => "source",
                    (None, Some(_)) => "orphan",
                    _ => "absent",
                };
                json!({"lang":col.id,"label":col.label,"status":state,"file":item.map(|p|&p.path),"issues":[]})
            };
            if detail {
                return Ok(cell);
            }
            if !matches!(
                cell["status"].as_str(),
                Some("source" | "current" | "absent")
            ) {
                pending += 1
            }
            cells.push(cell);
        }
        rows.push(json!({"id":id,"title":title,"cells":cells}));
    }
    if detail {
        return Err(Error::new(
            409,
            "대상 문서가 바뀌었습니다. 새로 고침 후 다시 시도하세요.",
        ));
    }
    Ok(json!({
        "edition":edition,"from":from,"locale":locale,"pending":pending,"version":settings.version,
        "columns":columns.iter().map(|col|json!({"id":col.id,"label":col.label})).collect::<Vec<_>>(),
        "locales":locales.iter().map(|id|json!({"id":id,"label":c["locales"][id]["label"]})).collect::<Vec<_>>(),
        "editions":editions.iter().map(|id|json!({"id":id,"label":c["editions"][id]["label"]})).collect::<Vec<_>>(),
        "rows":rows
    }))
}
