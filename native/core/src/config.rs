use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::LazyLock;

fn reserved(s: &str) -> bool {
    matches!(
        s,
        "__proto__"
            | "constructor"
            | "toString"
            | "toLocaleString"
            | "valueOf"
            | "hasOwnProperty"
            | "propertyIsEnumerable"
            | "isPrototypeOf"
            | "__defineGetter__"
            | "__defineSetter__"
            | "__lookupGetter__"
            | "__lookupSetter__"
    )
}
pub fn safe_part(s: &str, slash: bool) -> bool {
    static PART: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}_-][\p{L}\p{N}._-]*$").unwrap());
    (!s.contains('/') || slash)
        && s.split('/')
            .all(|p| !reserved(p) && !p.ends_with('.') && PART.is_match(p))
}

pub fn yaml(source: &str, file: &str) -> Result<Value, String> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    // Decode into a YAML value first: duplicate map keys must be rejected before conversion to JSON.
    let tree: serde_yaml_ng::Value = serde_yaml_ng::from_str(source)
        .map_err(|e| format!("{file}:{} {e}", e.location().map(|p| p.line()).unwrap_or(1)))?;
    fn check(value: &serde_yaml_ng::Value) -> Result<(), String> {
        use serde_yaml_ng::Value::*;
        match value {
            Mapping(map) => {
                for (key, val) in map {
                    if let Some(name) = key.as_str() {
                        if reserved(name) || name == "prototype" {
                            return Err(format!("{name} reserved name"));
                        }
                    }
                    check(val)?;
                }
            }
            Sequence(rows) => {
                for val in rows {
                    check(val)?
                }
            }
            Tagged(_) => return Err("unknown YAML tag".into()),
            _ => {}
        }
        Ok(())
    }
    check(&tree).map_err(|e| format!("{file}:1 {e}"))?;
    if tree.is_null() {
        return Ok(json!({}));
    }
    serde_json::to_value(tree).map_err(|e| format!("{file}:1 {e}"))
}

pub fn valid_public_url(s: &str) -> bool {
    (s.starts_with("https://") || s.starts_with("http://"))
        && s.ends_with('/')
        && !s.contains(['?', '#', '\\'])
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
        && !s.split_once("://").unwrap().1.starts_with('/')
        && url::Url::parse(s)
            .is_ok_and(|u| u.host().is_some() && u.username().is_empty() && u.password().is_none())
}
fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}
fn part(v: &Value, slash: bool) -> bool {
    v.as_str().is_some_and(|s| safe_part(s, slash))
}

fn axis(
    id: &str,
    axes: &Value,
    sorted: &mut Value,
    stack: &mut HashSet<String>,
) -> Result<(), String> {
    if sorted.get(id).is_some() {
        return Ok(());
    }
    if !stack.insert(id.into()) {
        return Err(format!("axes.{id} dependency cycle"));
    }
    let mut a = axes[id].clone();
    if !safe_part(id, false) || !nonempty(&a["label"]) {
        return Err(format!("axes.{id} invalid axis"));
    }
    if a["scope"].is_null() {
        a["scope"] = json!("page")
    }
    if !matches!(a["scope"].as_str(), Some("site" | "page" | "block")) {
        return Err(format!("axes.{id} invalid axis"));
    }
    if a["dependsOn"].is_null() {
        a["dependsOn"] = json!([])
    }
    let deps = a["dependsOn"]
        .as_array()
        .ok_or_else(|| format!("axes.{id}.dependsOn expected a list"))?;
    for parent in deps {
        let p = parent.as_str().unwrap_or("");
        if axes.get(p).is_none() {
            return Err(format!("axes.{id}.dependsOn unknown dependency {p}"));
        }
        axis(p, axes, sorted, stack)?;
    }
    let options = a["options"]
        .as_object()
        .filter(|m| !m.is_empty())
        .ok_or_else(|| format!("axes.{id} missing options"))?;
    if !a["default"].is_null()
        && !a["default"]
            .as_str()
            .is_some_and(|s| options.contains_key(s))
    {
        return Err(format!("axes.{id}.default invalid default"));
    }
    for (name, opt) in options {
        if !safe_part(name, false) || !nonempty(&opt["label"]) {
            return Err(format!("axes.{id}.options.{name} invalid option"));
        }
        if let Some(when) = opt.get("when") {
            for (key, val) in when.as_object().ok_or("invalid condition")? {
                let vals = val
                    .as_array()
                    .map_or_else(|| std::slice::from_ref(val), Vec::as_slice);
                if !deps.iter().any(|v| v == key)
                    || vals.is_empty()
                    || !vals.iter().all(|v| {
                        v.as_str()
                            .is_some_and(|x| axes[key]["options"].get(x).is_some())
                    })
                {
                    return Err(format!(
                        "axes.{id}.options.{name}.when.{key} invalid condition"
                    ));
                }
            }
        }
    }
    stack.remove(id);
    sorted[id] = a;
    Ok(())
}

pub fn config(source: &str) -> Result<Value, String> {
    let mut c = yaml(source, "tora.yml")?;
    normalize(&mut c).map_err(|msg| {
        let key = msg
            .split_whitespace()
            .next()
            .unwrap_or("")
            .split('.')
            .next()
            .unwrap_or("");
        let line = source
            .lines()
            .position(|l| l.split_once(':').is_some_and(|(k, _)| k.trim() == key))
            .unwrap_or(0)
            + 1;
        format!("tora.yml:{line} {msg}")
    })?;
    Ok(c)
}
fn normalize(c: &mut Value) -> Result<(), String> {
    const KEYS:&str="schema id title docsLabel description accent logo areas projects projectPosition locale locales edition editions axes aliases url git redirects components languages snippetRoots";
    for key in c.as_object().ok_or("expected settings map")?.keys() {
        if !KEYS.split_whitespace().any(|name| key == name) {
            return Err(format!("{key} unknown field"));
        }
    }
    crate::components::validate(c)?;
    crate::snippets::validate(c)?;
    if c.get("schema").is_some() && c["schema"] != 1 {
        return Err("schema expected schema 1".into());
    }
    if let Some(v) = c.get("accent") {
        if !v.as_str().is_some_and(|s| {
            s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
        }) {
            return Err("accent expected #RRGGBB".into());
        }
    }
    if let Some(v) = c.get_mut("projects") {
        let mut sources = HashSet::new();
        let mut slugs: HashSet<String> = [
            "assets",
            "health",
            "index.html",
            "pages.json",
            "help-map.json",
            "sitemap.xml",
            "robots.txt",
            "llms.txt",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        for (i, entry) in v
            .as_array_mut()
            .ok_or("projects expected a list of projects")?
            .iter_mut()
            .enumerate()
        {
            if !entry.as_object().is_some_and(|m| {
                m.keys()
                    .all(|s| matches!(s.as_str(), "path" | "slug" | "label"))
            }) {
                return Err(format!("projects.{i} unknown field"));
            }
            let path = entry["path"].as_str().unwrap_or("");
            if !safe_part(path, true)
                || matches!(
                    path.split('/').next().unwrap_or("").to_lowercase().as_str(),
                    "docs" | "translations" | "editions" | "components" | "shared" | "node_modules"
                )
            {
                return Err(format!(
                    "projects.{i}.path expected a project folder outside the document trees"
                ));
            }
            if !sources.insert(path.to_lowercase()) {
                return Err(format!("projects.{i}.path duplicate project path"));
            }
            let slug = match entry.get("slug") {
                Some(s) => s.as_str().unwrap_or(""),
                None => path.rsplit('/').next().unwrap(),
            }
            .to_owned();
            if !safe_part(&slug, false) || !slugs.insert(slug.to_lowercase()) {
                return Err(format!(
                    "projects.{i}.slug invalid, duplicate or reserved project slug"
                ));
            }
            entry["slug"] = json!(slug);
            if let Some(label) = entry.get_mut("label") {
                if !nonempty(label) {
                    return Err(format!("projects.{i}.label expected a project name"));
                }
                *label = json!(label.as_str().unwrap().trim());
            }
        }
    }
    if let Some(v) = c.get("projectPosition") {
        if !v
            .as_u64()
            .is_some_and(|n| n <= c["projects"].as_array().map_or(0, Vec::len) as u64)
        {
            return Err(
                "projectPosition expected the root menu index between 0 and the number of projects"
                    .into(),
            );
        }
    }
    if let Some(v) = c.get("logo") {
        if v != "tora"
            && (!part(v, true)
                || !v
                    .as_str()
                    .unwrap_or("")
                    .rsplit_once('.')
                    .is_some_and(|(_, ext)| {
                        matches!(ext.to_lowercase().as_str(), "svg" | "png" | "webp" | "jpg")
                    }))
        {
            return Err("logo expected a project-relative logo file".into());
        }
    }
    if let Some(v) = c.get("areas") {
        let mut seen = HashSet::new();
        for (i, area) in v
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or("areas expected navigation areas")?
            .iter()
            .enumerate()
        {
            if !part(&area["home"], true) || !nonempty(&area["label"]) {
                return Err(format!("areas.{i} expected a home ID and label"));
            }
            if if i == 0 {
                area.get("folders").is_some()
            } else {
                area["folders"].as_array().is_none_or(Vec::is_empty)
            } {
                return Err(format!(
                    "areas.{i} only the first area is the default, all others need folders"
                ));
            }
            for dir in area["folders"].as_array().into_iter().flatten() {
                if !part(dir, false) || !seen.insert(dir.as_str().unwrap()) {
                    return Err(format!("areas.{i}.folders invalid or duplicate folder"));
                }
            }
            if let Some(labels) = area.get("labels") {
                if !labels.as_object().is_some_and(|m| m.values().all(nonempty)) {
                    return Err(format!("areas.{i} expected translated labels"));
                }
            }
        }
    }
    if let Some(v) = c.get("url") {
        if !v.as_str().is_some_and(valid_public_url) {
            return Err("url expected absolute URL ending in / without credentials".into());
        }
    }
    if let Some(v) = c.get("git") {
        if !Regex::new(r"(?i)^https://[a-z0-9.-]+/[a-z0-9_.-]+/[a-z0-9_.-]+$")
            .unwrap()
            .is_match(v["repo"].as_str().unwrap_or(""))
        {
            return Err("git expected https://host/owner/repository".into());
        }
    }
    if let Some(v) = c.get("aliases") {
        if !v.as_array().is_some_and(|a| {
            a.iter()
                .all(|v| v.as_array().is_some_and(|a| a.iter().all(Value::is_string)))
        }) {
            return Err("aliases expected groups of aliases".into());
        }
    }
    for (name, key, default) in [
        ("locale", "locales", "und"),
        ("edition", "editions", "current"),
    ] {
        if c[name].is_null() {
            c[name] = json!(default)
        }
        let active = c[name]
            .as_str()
            .ok_or_else(|| format!("{name} missing default"))?
            .to_string();
        if c[key].is_null() {
            c[key] = json!({(active.clone()):{"label":active,"prefix":""}})
        }
        if c[key].get(&active).is_none() {
            return Err(format!("{name} missing default"));
        }
        let mut storage = HashSet::new();
        for (id, item) in c[key].as_object_mut().ok_or("invalid map")? {
            if !safe_part(id, false) || !nonempty(&item["label"]) {
                return Err(format!("{key}.{id} invalid id or label"));
            }
            if item["prefix"].is_null() {
                item["prefix"] = if *id == active { json!("") } else { json!(id) }
            }
            if item["prefix"] != "" && !part(&item["prefix"], true) {
                return Err(format!("{key}.{id}.prefix invalid prefix"));
            }
            if name == "edition" {
                let storage_id = item
                    .get("storageId")
                    .map_or(id.as_str(), |v| v.as_str().unwrap_or(""));
                if !safe_part(storage_id, false) || !storage.insert(storage_id.to_string()) {
                    return Err(format!(
                        "{key}.{id}.storageId invalid or duplicate edition storage ID"
                    ));
                }
            }
        }
    }
    if let Some(v) = c.get("docsLabel") {
        if !nonempty(v)
            && !v.as_object().is_some_and(|m| {
                !m.is_empty()
                    && m.iter()
                        .all(|(lang, label)| c["locales"].get(lang).is_some() && nonempty(label))
            })
        {
            return Err("docsLabel expected text or a map of locale IDs to text".into());
        }
    }
    let mut sorted = json!({});
    if let Some(axes) = c.get("axes") {
        for key in axes.as_object().ok_or("axes expected map")?.keys() {
            axis(key, axes, &mut sorted, &mut HashSet::new())?;
        }
    }
    c["axes"] = sorted;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guide() {
        let cfg = config(include_str!("../../../tora.yml")).unwrap();
        assert_eq!(cfg["axes"]["cpu"]["dependsOn"][0], "os");
        assert_eq!(cfg["locales"].as_object().unwrap().len(), 3);
        assert_eq!(config("").unwrap()["edition"], "current");
    }
    #[test]
    fn invalid_configs() {
        for s in [
            "title: a\ntitle: b",
            "projects: [{path: ../outside}]",
            "projects: [{path: Shared/fork}]",
            "projects: [{path: components/fork}]",
            "url: https://user@example.org/",
            "axes: {a: {label: x, dependsOn: [a]}}",
            "axes: {constructor: {}}",
            "editions: {current: {label: a}, old: {label: b, storageId: current}}",
        ] {
            assert!(config(s).is_err(), "{s}")
        }
    }
}
