//! Navigation metadata is resolved from the original source folder before
//! redirects and output URLs are applied. Translations and editions are isolated.
use crate::{array, join, json, s, yaml, Result, Source, V};
use std::collections::{HashMap, HashSet};

const MAX_LEVELS: usize = 32;

fn label(value: &V, file: &str) -> Result<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty() && !text.contains(char::is_control))
        .map(String::from)
        .ok_or_else(|| format!("{file}: expected a nonempty category title"))
}

fn register(page: &mut V, path: &[String]) -> Result<()> {
    if path.len() > MAX_LEVELS {
        return Err(format!(
            "{}: at most {MAX_LEVELS} navigation levels",
            s(&page["file"])
        ));
    }
    page["group"] = json!(path.join(" / "));
    page["navPath"] = json!(path);
    Ok(())
}

pub(crate) fn assign(src: &dyn Source, folder: &str, pages: &mut [V], mdx: bool) -> Result<()> {
    let mut index = HashMap::new();
    for (pos, page) in pages.iter_mut().enumerate() {
        let file = s(&page["file"]);
        let path = match page["f"].get("group") {
            Some(V::Array(names)) => names
                .iter()
                .map(|v| label(v, file))
                .collect::<Result<_>>()?,
            Some(v) if v.is_null() || v == "" => vec![],
            Some(v) => vec![label(v, file)?],
            None => file[folder.len() + 1..]
                .rsplit_once('/')
                .map_or("", |(dir, _)| dir)
                .split('/')
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect(),
        };
        register(page, &path)?;
        index.insert(s(&page["id"]).to_owned(), pos);
    }
    let file = join(folder, "nav.yml");
    if !src.exists(&file) {
        return Ok(());
    }
    let rows = yaml(&src.text(&file)?, &file)?;
    let mut seen = HashSet::new();
    let mut pending: Vec<_> = rows
        .as_array()
        .ok_or_else(|| format!("{file}: expected navigation list"))?
        .iter()
        .rev()
        .map(|item| (item, Vec::<String>::new()))
        .collect();
    while let Some((item, mut parents)) = pending.pop() {
        if let Some(id) = item.as_str() {
            let pos = *index
                .get(id)
                .ok_or_else(|| {
                    let source = join(folder, &format!("{id}.mdx"));
                    if !mdx && crate::safe_part(id, true) && src.exists(&source) {
                        format!("{file}: unknown page {id}. Enable static MDX with --mdx to include {source}")
                    } else {
                        format!("{file}: unknown page {id}")
                    }
                })?;
            if !seen.insert(id) {
                return Err(format!("{file}: duplicate page {id}"));
            }
            register(&mut pages[pos], &parents)?;
            pages[pos]["order"] = json!(seen.len() - 1);
            continue;
        }
        // Older flat lists may use an untitled row for top-level pages.
        if parents.is_empty() && item.get("title").is_none() {
            if let Some(ids) = item["pages"]
                .as_array()
                .filter(|ids| ids.iter().all(V::is_string))
            {
                pending.extend(ids.iter().rev().map(|id| (id, Vec::new())));
                continue;
            }
        }
        let name = label(&item["title"], &file)?;
        let children = item["pages"]
            .as_array()
            .ok_or_else(|| format!("{file}: expected pages for {name}"))?;
        if parents.len() >= MAX_LEVELS {
            return Err(format!("{file}: at most {MAX_LEVELS} navigation levels"));
        }
        parents.push(name);
        pending.extend(children.iter().rev().map(|child| (child, parents.clone())));
    }
    Ok(())
}

/// Resolve untranslated pages once per edition and locale. The resulting order
/// is shared by the sidebar, page links and search-engine breadcrumbs.
pub(crate) fn catalog<'a>(
    list: &[&'a V],
    pages: &'a [V],
    edition: &str,
    locale: &str,
    default: &str,
) -> Vec<&'a V> {
    let mut nav = list.to_vec();
    if locale != default {
        let ids: HashSet<_> = list.iter().map(|q| s(&q["id"])).collect();
        nav.extend(pages.iter().filter(|q| {
            q["edition"] == edition && q["locale"] == default && !ids.contains(s(&q["id"]))
        }));
    }
    ordered(nav.into_iter())
}

/// Preserve the first appearance of a category within its parent. Gather all
/// its pages together, even when source order interleaves groups or locales.
fn ordered<'a>(pages: impl Iterator<Item = &'a V>) -> Vec<&'a V> {
    let mut groups = HashMap::new();
    let mut rows = vec![];
    for (index, page) in pages.enumerate() {
        let mut key = vec![];
        let mut parent = 0;
        for level in array(&page["navPath"]) {
            let new_id = groups.len() + 1;
            let (id, first) = *groups
                .entry((s(&page["area"]), parent, s(level)))
                .or_insert((new_id, index));
            key.push(first);
            parent = id;
        }
        key.push(index);
        rows.push((key, page));
    }
    rows.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter().map(|(_, page)| page).collect()
}
