//! Language-independent page contracts. Keep translated titles and prose out
//! of the signature. The actual source paragraphs are stored separately.
use super::*;
use std::collections::BTreeSet;

pub(super) type Nav = BTreeMap<String, Vec<usize>>;

pub(super) fn navigation(store: &impl Store, path: &str) -> Result<Nav> {
    fn visit(value: &Value, path: &mut Vec<usize>, nav: &mut Nav) -> Result<()> {
        if path.len() > 64 {
            return Err(Error::bad("nav.yml의 문서 분류가 너무 깊습니다."));
        }
        for (index, item) in value
            .as_array()
            .ok_or_else(|| Error::bad("nav.yml의 pages에 문서 목록을 입력하세요."))?
            .iter()
            .enumerate()
        {
            path.push(index);
            if let Some(id) = item.as_str() {
                if nav.insert(id.to_owned(), path.clone()).is_some() {
                    return Err(Error::bad(format!(
                        "nav.yml에 같은 문서가 두 번 있습니다. {id}"
                    )));
                }
            } else {
                visit(&item["pages"], path, nav)?;
            }
            path.pop();
        }
        Ok(())
    }
    let nav = store.snapshot(path)?;
    let mut result = BTreeMap::new();
    if nav.version != "absent" {
        visit(&tora_core::yaml(&nav.raw, path)?, &mut vec![], &mut result)?;
    }
    Ok(result)
}

pub(super) struct Inputs<'a, S> {
    pub store: &'a S,
    pub root: &'a str,
    pub tree: &'a str,
    pub path: &'a str,
    pub config: &'a Value,
}

impl<S: Store> Inputs<'_, S> {
    // Changes to linked examples should invalidate a review even if the
    // Markdown directive itself is unchanged. Use the compiler's path rules.
    fn snippet(&self, raw: &str) -> Option<String> {
        let path =
            tora_core::snippet_path(raw, self.tree, self.path, self.root, self.config).ok()?;
        tora_core::snippet_language(&path, &self.config["languages"])?;
        let data = self.store.snapshot(&path).ok()?;
        Some(if data.version == "absent" {
            data.version
        } else {
            digest(normalized(&data.raw).as_bytes())
        })
    }
    fn shared(&self, raw: &str) -> Option<String> {
        let part = raw.strip_prefix("@shared/")?;
        if !safe_part(part, true) || part.split('/').any(|s| s == "node_modules") {
            return None;
        }
        self.store
            .resource_digest(&join(&join(self.root, "shared"), part))
    }
    fn component(&self, name: &str, options: &Value) -> Option<Value> {
        let registration = &self.config["components"][name];
        let manifest = registration.get("manifest")?.as_str()?;
        let raw = self.store.snapshot(&join(self.root, manifest)).ok()?;
        let def = tora_core::yaml(&raw.raw, manifest).ok()?;
        let permission = |allowed: &Value| {
            allowed
                .as_array()
                .is_some_and(|list| list.iter().any(|item| item == "source"))
        };
        let source = options
            .get("source")
            .and_then(Value::as_str)
            .and_then(|raw| {
                if !permission(&registration["permissions"]) || !permission(&def["needs"]) {
                    return None;
                }
                let (dir, child) = if let Some(part) = raw.strip_prefix("@shared/") {
                    (join(self.root, "shared"), part)
                } else {
                    let (parent, _) = self.path.rsplit_once('/')?;
                    (parent.to_owned(), raw.strip_prefix("./").unwrap_or(raw))
                };
                if !safe_part(child, true)
                    || child.split('/').any(|s| s == "node_modules")
                    || !matches!(child.rsplit('.').next(), Some("json" | "yaml" | "yml"))
                {
                    return None;
                }
                self.store.resource_digest(&join(&dir, child))
            });
        Some(json!([hash(&def), registration["permissions"], source]))
    }
}

// Compare parsed block options, never arbitrary Markdown prose or directives
// appearing in a literal code example.
fn controls(
    body: &str,
    code: &BTreeSet<usize>,
    front: &Value,
    inputs: &Inputs<'_, impl Store>,
) -> (Value, Vec<Value>) {
    let mut result = vec![];
    let mut snippets = vec![];
    let mut lines = body.lines().enumerate();
    while let Some((line, text)) = lines.next() {
        if code.contains(&line) {
            continue;
        }
        let Some(raw) = text.trim_start().strip_prefix(":::") else {
            continue;
        };
        let mut split = raw.splitn(2, char::is_whitespace);
        let name = split.next().unwrap_or("");
        let rest = split.next().unwrap_or("").trim();
        if name.is_empty() {
            continue;
        }
        if inputs.config["components"].get(name).is_some() {
            let args = lines
                .by_ref()
                .take_while(|(_, l)| l.trim() != ":::")
                .map(|(_, l)| l)
                .collect::<Vec<_>>()
                .join("\n");
            let mut options = tora_core::yaml(&args, name).unwrap_or(Value::String(args));
            if let Some(props) = options.as_object_mut() {
                props.remove("title");
                props.remove("description");
            }
            options.sort_all_objects();
            result.push(json!([
                name,
                rest,
                options,
                inputs.component(name, &options)
            ]));
        } else if name == "diagram" && rest.ends_with(".mmd") {
            result.push(json!([name, rest, inputs.shared(rest)]));
        } else if name == "snippet" {
            let sources = tora_core::snippet_paths(rest)
                .unwrap_or_default()
                .into_iter()
                .map(|raw| inputs.snippet(raw))
                .collect::<Vec<_>>();
            snippets.push(json!([rest, sources]));
        } else if matches!(
            name,
            "choice" | "when" | "case" | "if" | "variant" | "settings" | "commands" | "artifacts"
        ) {
            result.push(json!([name, rest]));
        }
    }
    for step in front["tutorial"]["steps"].as_array().into_iter().flatten() {
        result.push(json!([
            "step",
            step["id"],
            step["target"],
            step["check"],
            step["requires"],
            step["initial"],
            step["highlight"]
        ]));
    }
    if let Some(api) = front.get("apiDemo") {
        result.push(json!(["apiDemo", api]));
    }
    (Value::Array(result), snippets)
}

pub(super) fn analyze(
    inputs: &Inputs<'_, impl Store>,
    rel: &str,
    raw: &str,
    nav: &Nav,
    selected: Option<&str>,
) -> Result<Option<(String, String, Value)>> {
    let file = inputs.path;
    let (front, _, body) = tora_core::metadata(raw, file)?;
    let key = rel.rsplit_once('.').map_or(rel, |(p, _)| p);
    let id = front["id"].as_str().unwrap_or(key);
    // A detail view only needs the selected page and its counterpart. Scan
    // metadata for IDs, but do not reparse every unrelated Markdown body.
    if selected.is_some_and(|wanted| wanted != id) {
        return Ok(None);
    }
    if !safe_part(id, true) {
        return Err(Error::bad(format!("{file} · 문서 ID를 확인하세요.")));
    }
    let outline = tora_core::inspect_markdown(body, 0)?;
    let title = front["title"]
        .as_str()
        .or_else(|| outline["title"].as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(id);
    let mut anchors = BTreeSet::new();
    let mut toc = Vec::new();
    for (key, info) in outline["anchors"].as_object().into_iter().flatten() {
        anchors.insert(key);
        toc.push(json!([key, info["level"]]));
    }
    let code = outline["code"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .map(|v| v as usize)
        .collect::<BTreeSet<_>>();
    let examples = body
        .lines()
        .enumerate()
        .filter(|(i, _)| code.contains(i))
        .map(|(_, s)| s)
        .collect::<Vec<_>>();
    let group_depth = match &front["group"] {
        Value::Array(parts) => parts.len(),
        Value::String(name) if !name.trim().is_empty() => 1,
        _ => rel.matches('/').count(),
    };
    let menu = if let Some(index) = nav.get(id) {
        json!(["nav", index])
    } else {
        json!(["group", group_depth, front["order"]])
    };
    let issues = &outline["issues"];
    let image_paths = outline["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|link| link["image"] == true)
        .map(|link| {
            let href = &link["href"];
            let resource = href
                .as_str()
                .filter(|p| {
                    matches!(
                        p.rsplit('.').next(),
                        Some("png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "avif")
                    )
                })
                .and_then(|p| inputs.shared(p));
            json!([href, resource])
        })
        .collect::<Vec<_>>();
    let (components, snippets) = controls(body, &code, &front, inputs);
    let signature = json!({
        "anchors":anchors,"outline":toc,"code":hash(&json!([examples,snippets])),
        "components":hash(&components),"help":front["help"],
        "navigation":menu,"images":image_paths,"invalidAnchors":issues
    });
    Ok(Some((id.to_owned(), title.to_owned(), signature)))
}

pub(super) fn mismatches(source: &Value, translation: &Value) -> Vec<&'static str> {
    [
        "anchors",
        "outline",
        "code",
        "components",
        "help",
        "navigation",
        "images",
        "invalidAnchors",
    ]
    .into_iter()
    .filter(|&field| {
        source[field] != translation[field]
            || field == "invalidAnchors" && source[field].as_array().is_some_and(|a| !a.is_empty())
    })
    .collect()
}
