//! Project extensions run as bounded data programs. The public interface between
//! hosts is a versioned panel model. There are no file or network opcodes.
use super::*;
use std::collections::HashSet;
mod binding;
mod inspector;
mod runtime;
pub(crate) use binding::prepare_tutorial;
pub use runtime::{evaluate, normalize, passed, recompute};
const CAPS: &[&str] = &["source", "compute", "draw", "tutorial"];

fn only(v: &V, names: &str) -> Result<()> {
    for k in v.as_object().ok_or("expected an object")?.keys() {
        if !names.split_whitespace().any(|n| n == k) {
            return Err(format!("unknown property {k}"));
        }
    }
    Ok(())
}
fn list<'a>(v: &'a V, key: &str, max: usize) -> Result<&'a [V]> {
    match v.get(key) {
        None => Ok(&[]),
        Some(x) => x
            .as_array()
            .map(Vec::as_slice)
            .filter(|a| a.len() <= max)
            .ok_or_else(|| format!("{key}: expected up to {max} items")),
    }
}
fn permissions(v: &V, key: &str) -> Result<()> {
    let mut seen = HashSet::new();
    for permission in list(v, key, CAPS.len())? {
        if !CAPS.contains(&s(permission)) || !seen.insert(s(permission)) {
            return Err(format!("unsupported or duplicate permission {permission}"));
        }
    }
    Ok(())
}
fn local_name(path: &str) -> bool {
    source::valid(path)
        && !path
            .split('/')
            .any(|p| p.starts_with('.') || p == "node_modules")
}
pub(crate) fn validate(c: &V) -> Result<()> {
    let Some(map) = c.get("components") else {
        return Ok(());
    };
    let registry = map
        .as_object()
        .filter(|r| r.len() <= 128)
        .ok_or("components: expected up to 128 named plugins")?;
    for (name, reg) in registry {
        if !safe_part(name, false)
            || matches!(
                name.as_str(),
                "choice"
                    | "directory"
                    | "commands"
                    | "settings"
                    | "install"
                    | "openapi"
                    | "artifacts"
                    | "snippet"
                    | "diagram"
            )
        {
            return Err(format!("components.{name} invalid or reserved name"));
        }
        only(reg, "manifest permissions")
            .and_then(|_| permissions(reg, "permissions"))
            .map_err(|e| format!("components.{name} {e}"))?;
        let path = s(&reg["manifest"]);
        if !local_name(path)
            || !path.starts_with("components/")
            || !matches!(path.rsplit('.').next(), Some("yml" | "yaml" | "json"))
        {
            return Err(format!(
                "components.{name} expected a manifest in components/"
            ));
        }
    }
    Ok(())
}
fn grant(reg: &V, manifest: &V, cap: &str) -> Result<()> {
    if !array(&reg["permissions"]).iter().any(|x| x == cap)
        || !array(&manifest["needs"]).iter().any(|x| x == cap)
    {
        return Err(format!(
            "permission '{cap}' must be requested in needs and granted in tora.yml"
        ));
    }
    Ok(())
}
fn load(src: &dyn Source, path: &str) -> Result<V> {
    let bytes = src.read_limit(path, 256 * 1024)?;
    let raw = std::str::from_utf8(&bytes).map_err(|_| format!("{path}: expected UTF-8"))?;
    yaml(raw, path)
}
pub(crate) fn registry(src: &dyn Source, root: &str, c: &V) -> Result<V> {
    let mut out = json!({});
    for name in keys(&c["components"]) {
        let reg = &c["components"][name];
        let path = join(root, s(&reg["manifest"]));
        let manifest = load(src, &path).map_err(|e| format!("components.{name}: {path}: {e}"))?;
        only(
            &manifest,
            "version needs title description target fields outputs actions scene sourceFormat",
        )
        .and_then(|_| permissions(&manifest, "needs"))
        .map_err(|e| format!("{path}: {e}"))?;
        if manifest["version"] != 1 {
            return Err(format!("{path}: expected component version 1"));
        }
        if let Some(format) = manifest.get("sourceFormat") {
            if format != "inspector-v1" {
                return Err(format!("{path}: unsupported sourceFormat"));
            }
            grant(reg, &manifest, "source").map_err(|e| format!("{path}: {e}"))?;
        }
        for cap in array(&manifest["needs"]) {
            grant(reg, &manifest, s(cap)).map_err(|e| format!("{path}: {e}"))?
        }
        out[name] = manifest;
    }
    Ok(out)
}

fn translated(v: &V, lang: &str, default: &str) -> String {
    v.as_str()
        .or_else(|| v[lang].as_str())
        .or_else(|| v["en"].as_str())
        .or_else(|| v.as_object()?.values().find_map(V::as_str))
        .unwrap_or(default)
        .into()
}
fn check_fields(fields: &mut V, lang: &str, inputs: &V, compute: bool) -> Result<V> {
    let map = fields
        .as_object_mut()
        .filter(|m| m.len() <= 96)
        .ok_or("expected fields mapping (up to 96)")?;
    let mut state = json!({});
    for (key, f) in map.iter_mut() {
        if !safe_part(key, false) {
            return Err(format!("invalid field {key}"));
        }
        only(f, "type label help value min max step options tab unit")
            .map_err(|e| format!("fields.{key}: {e}"))?;
        for key in ["tab", "unit"] {
            if f.get(key).is_some_and(|v| !v.is_string()) {
                return Err(format!("{key}: expected text"));
            }
        }
        let label = translated(&f["label"], lang, key);
        let help = translated(&f["help"], lang, "");
        f["label"] = json!(label);
        f["help"] = json!(help);
        let value = inputs.get(key).unwrap_or(&f["value"]).clone();
        match s(&f["type"]) {
            "number" | "range" | "integer" => {
                for (prop, fallback) in [("min", -1e9), ("max", 1e9), ("step", 1.)] {
                    if f.get(prop).is_none() {
                        f[prop] = json!(fallback)
                    }
                    if !f[prop]
                        .as_f64()
                        .is_some_and(|x| x.is_finite() && x.abs() <= 1e12)
                    {
                        return Err(format!("{key}.{prop}: expected finite number"));
                    }
                }
                if f["min"].as_f64() > f["max"].as_f64() || f["step"].as_f64() <= Some(0.) {
                    return Err(format!("{key}: invalid range"));
                }
                if f["type"] == "integer"
                    && ["min", "max", "step"]
                        .iter()
                        .any(|k| f[*k].as_f64().unwrap().fract() != 0.)
                {
                    return Err(format!("{key}: expected integer range"));
                }
            }
            "select"
                if !list(f, "options", 64)?.is_empty()
                    && array(&f["options"]).iter().all(V::is_string) => {}
            "text" | "toggle" => (),
            "program" if compute => (),
            kind => {
                return Err(format!(
                    "{key}: invalid type/options or missing permission for '{kind}'"
                ))
            }
        }
        let initial = normalize(f, &value).map_err(|e| format!("fields.{key}: {e}"))?;
        f["value"] = initial.clone();
        state[key] = initial;
    }
    for k in keys(inputs) {
        if !map.contains_key(k) {
            return Err(format!("unknown initial field {k}"));
        }
    }
    Ok(state)
}
pub(crate) struct Context<'a> {
    pub src: &'a dyn Source,
    pub root: &'a str,
    pub folder: &'a str,
    pub file: &'a str,
    pub locale: &'a str,
}
impl Context<'_> {
    pub fn data_path(&self, path: &str) -> Result<String> {
        if let Some(rest) = path.strip_prefix("@shared/") {
            if !local_name(rest) {
                return Err("invalid shared resource".into());
            }
            Ok(join(self.root, &format!("shared/{rest}")))
        } else {
            let path = source::resolve(parent(self.file), path)?;
            if !path.starts_with(&format!("{}/", self.folder)) || !local_name(&path) {
                return Err("source outside the document folder".into());
            }
            Ok(path)
        }
    }
    pub fn panel(&self, name: &str, props: &V, def: &V, steps: &[V]) -> Result<V> {
        only(
            props,
            "source component target title tab unity height values description",
        )?;
        let cap = |key: &str| array(&def["needs"]).iter().any(|x| x == key);
        let require = |key: &str| {
            if cap(key) {
                Ok(())
            } else {
                Err(format!("'{key}' permission required"))
            }
        };
        for key in ["component", "unity", "tab", "source"] {
            if props
                .get(key)
                .is_some_and(|v| !v.is_string() || s(v).trim().is_empty())
            {
                return Err(format!("{key}: expected text"));
            }
        }
        let component = s(&props["component"]);
        let target = props
            .get("target")
            .or_else(|| def.get("target"))
            .map_or(name, s);
        if !safe_part(target, false) {
            return Err("invalid target".into());
        }
        if let Some(h) = props.get("height") {
            if h != "auto" && !h.as_u64().is_some_and(|v| (120..=1200).contains(&v)) {
                return Err("height expected auto or 120..1200".into());
            }
        }
        let mut data = json!({});
        if let Some(raw) = props.get("source") {
            require("source")?;
            let path = self.data_path(s(raw))?;
            if !matches!(path.rsplit('.').next(), Some("json" | "yml" | "yaml")) {
                return Err("source expected .json, .yml or .yaml".into());
            }
            data = if def["sourceFormat"] == "inspector-v1" {
                inspector::read(self.src, &path, def, props).map_err(|e| format!("{path}: {e}"))?
            } else {
                load(self.src, &path)?
            };
            if let Some(group) = data.get("components") {
                data = group
                    .get(component)
                    .ok_or_else(|| format!("{path}: missing component {component}"))?
                    .clone();
            }
            only(
                &data,
                "title description fields outputs actions scene values",
            )
            .map_err(|msg| format!("{path}: {msg}"))?;
        }
        if def["sourceFormat"] == "inspector-v1" && props.get("source").is_none() {
            return Err("expected inspector source".into());
        }
        let pick = |key: &str| data.get(key).unwrap_or(&def[key]).clone();
        let mut fields = pick("fields");
        if fields.is_null() {
            fields = json!({})
        }
        let mut overrides = data.get("values").cloned().unwrap_or(json!({}));
        if let Some(v) = props.get("values") {
            overrides
                .as_object_mut()
                .ok_or("expected values map")?
                .extend(v.as_object().ok_or("expected values map")?.clone())
        }
        if !overrides.is_object() {
            return Err("expected values map".into());
        }
        let mut state = check_fields(&mut fields, self.locale, &overrides, cap("compute"))?;
        let lang = self.locale;
        let mut outputs = pick("outputs");
        if !outputs.is_null() {
            require("compute")?;
            let items = outputs
                .as_object_mut()
                .filter(|m| m.len() <= 48)
                .ok_or("outputs expected up to 48 formulas")?;
            for (key, item) in items {
                if !safe_part(key, false) || state.get(key).is_some() {
                    return Err(format!("invalid output id {key}"));
                }
                only(item, "label expr unit")?;
                item["label"] = json!(translated(&item["label"], lang, key));
                state[key] = json!(evaluate(s(&item["expr"]), &state)
                    .map_err(|e| format!("outputs.{key}: {e}"))?);
            }
        }
        let mut actions = pick("actions");
        if !actions.is_null() {
            require("compute")?;
            for a in actions
                .as_array_mut()
                .filter(|a| a.len() <= 32)
                .ok_or("expected up to 32 actions")?
            {
                only(a, "label set")?;
                a["label"] = json!(translated(&a["label"], lang, ""));
                if s(&a["label"]).is_empty() || !a["set"].is_object() {
                    return Err("action needs label and set".into());
                }
                for k in keys(&a["set"]) {
                    let v = &a["set"][k];
                    let x = if v.is_object() {
                        only(v, "expr")?;
                        json!(evaluate(s(&v["expr"]), &state)?)
                    } else {
                        v.clone()
                    };
                    normalize(&fields[k], &x).map_err(|e| format!("action.{k}: {e}"))?;
                }
            }
        }
        let scene = pick("scene");
        if !scene.is_null() {
            require("draw")?;
            runtime::validate_scene(&scene, &state)?;
        }
        if fields.as_object().unwrap().is_empty() && scene.is_null() && outputs.is_null() {
            return Err("component has no fields, outputs or scene".into());
        }
        let mut tabs = vec![];
        for k in keys(&fields) {
            let tab = s(&fields[k]["tab"]);
            if !tab.is_empty() && !tabs.contains(&tab) {
                tabs.push(tab)
            }
        }
        let tab = props["tab"]
            .as_str()
            .or_else(|| tabs.first().copied())
            .unwrap_or("");
        if !tab.is_empty() && !tabs.contains(&tab) {
            return Err(format!("unknown tab {tab}"));
        }
        let title = translated(
            &props["title"],
            lang,
            &translated(
                &pick("title"),
                lang,
                if component.is_empty() {
                    name
                } else {
                    component
                },
            ),
        );
        let description = translated(
            &props["description"],
            lang,
            &translated(&pick("description"), lang, ""),
        );
        let mut tasks = vec![];
        for step in steps.iter().filter(|step| step["target"] == target) {
            require("tutorial")?;
            binding::validate(step, &fields, &state)
                .map_err(|e| format!("step {}: {e}", step["id"]))?;
            tasks.push(step);
        }
        let model = json!({"version":1,"plugin":name,"target":target,"title":title,"description":description,"locale":lang,"component":component,"unity":s(&props["unity"]),"height":props["height"],"tabs":tabs,"tab":tab,"fields":fields,"outputs":outputs,"actions":actions,"scene":scene,"steps":tasks});
        if model.to_string().len() > 512 * 1024 {
            return Err("component exceeds 512 KiB".into());
        }
        Ok(model)
    }
}
