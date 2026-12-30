//! Import selected scalar fields from an inspector capture. Unknown fields
//! (including textures, fonts, assemblies and IL) are skipped by serde.
use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Snapshot {
    version: String,
    objects: Vec<Object>,
}
#[derive(Deserialize)]
struct Object {
    #[serde(rename = "type")]
    class: String,
    #[serde(default)]
    fields: Vec<Field>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Field {
    name: String,
    kind: String,
    #[serde(default)]
    label: String,
    value: String,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    read_only: bool,
}

pub(super) fn read(src: &dyn Source, path: &str, def: &V, props: &V) -> Result<V> {
    if !path.ends_with(".json") {
        return Err("expected a JSON inspector capture".into());
    }
    let bytes = src.read_limit(path, 8 * 1024 * 1024)?;
    let capture: Snapshot =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
            .map_err(|e| format!("invalid inspector capture: {e}"))?;
    if props
        .get("unity")
        .is_some_and(|version| version != &capture.version)
    {
        return Err(format!(
            "expected Unity {}, found {}",
            props["unity"], capture.version
        ));
    }
    let name = s(&props["component"]);
    if name.is_empty() {
        return Err("component is required".into());
    }
    let mut matches = capture
        .objects
        .iter()
        .filter(|object| object.class == name || object.class.rsplit('.').next() == Some(name));
    let object = matches
        .next()
        .ok_or_else(|| format!("missing component {name}"))?;
    if matches.next().is_some() {
        return Err(format!("ambiguous component {name}"));
    }
    let mut fields = def["fields"].clone();
    for (key, field) in fields
        .as_object_mut()
        .filter(|m| !m.is_empty() && m.len() <= 96)
        .ok_or("list the inspector fields in the manifest")?
    {
        let mut found = object
            .fields
            .iter()
            .filter(|f| f.name == *key && !f.hidden && !f.read_only);
        let input = found
            .next()
            .ok_or_else(|| format!("missing editable field {name}.{key}"))?;
        if found.next().is_some() {
            return Err(format!("ambiguous field {name}.{key}"));
        }
        if !field.is_object() || field.get("value").is_some() {
            return Err(format!("{key}: expected field settings without value"));
        }
        let raw = &input.value;
        let (kind, value) = match input.kind.as_str() {
            "Integer" => ("integer", raw.parse::<i64>().ok().map(V::from)),
            "Float" => (
                "number",
                raw.parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .map(V::from),
            ),
            "Boolean" => ("toggle", raw.parse::<bool>().ok().map(V::from)),
            "String" => ("text", Some(V::from(raw.as_str()))),
            _ => return Err(format!("{key}: unsupported inspector field {}", input.kind)),
        };
        if field.get("type").is_none() {
            field["type"] = json!(kind)
        }
        if field.get("label").is_none() && !input.label.is_empty() {
            field["label"] = json!(input.label)
        }
        field["value"] = value.ok_or_else(|| format!("{key}: invalid {kind} value"))?;
    }
    Ok(json!({"fields":fields}))
}
