//! OpenAPI 3 reference pages, with bounded same-document JSON pointers.
use super::{
    page::{cell, code, joined, plain, Page, Rows},
    Result,
};
use serde_json::{Map, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

type Obj = Map<String, Value>;
fn object<'a>(value: &'a Value, at: &str) -> Result<&'a Obj> {
    value
        .as_object()
        .ok_or_else(|| format!("Expected object at {at}"))
}
fn optional<'a>(value: Option<&'a Value>, at: &str) -> Result<Option<&'a Obj>> {
    value
        .filter(|v| !v.is_null())
        .map(|v| object(v, at))
        .transpose()
}
fn list<'a>(value: Option<&'a Value>, at: &str) -> Result<&'a [Value]> {
    match value {
        None => Ok(&[]),
        Some(v) => v
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| format!("Expected list at {at}")),
    }
}
fn valid<'a>(s: &'a str, at: &str) -> Result<&'a str> {
    if s.trim().is_empty() || s.encode_utf16().count() > 256 {
        return Err(format!("Invalid {at}"));
    }
    Ok(s)
}
fn name<'a>(v: &'a Value, at: &str) -> Result<&'a str> {
    valid(v.as_str().unwrap_or(""), at)
}
fn description(v: Option<&Value>) -> Result<String> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(String::new());
    };
    let text = v.as_str().ok_or("Expected text in the API description")?;
    if text.encode_utf16().count() > 8192 {
        return Err("OpenAPI description exceeds 8192 characters".into());
    }
    Ok(plain(text))
}
fn flag(obj: &Obj, key: &str) -> bool {
    obj.get(key).and_then(Value::as_bool) == Some(true)
}

struct Api<'a> {
    doc: &'a Value,
    refs: RefCell<HashMap<String, (&'a Value, String)>>,
    schemas: RefCell<Vec<(String, String)>>,
    seen: RefCell<HashSet<String>>,
    visited: Cell<usize>,
    work: Cell<usize>,
    required: &'static str,
    optional: &'static str,
}
impl<'a> Api<'a> {
    fn spend(&self) -> Result<()> {
        self.work.set(self.work.get() + 1);
        if self.work.get() > 12000 {
            return Err("OpenAPI expansion limit exceeded".into());
        }
        Ok(())
    }
    fn required(&self, b: bool) -> String {
        if b { self.required } else { self.optional }.into()
    }
    fn pointer(&self, reference: &str) -> Result<(&'a Value, String)> {
        if !reference.starts_with("#/") || reference.encode_utf16().count() > 1024 {
            return Err("Only same-document $ref pointers are supported".into());
        }
        if let Some(found) = self.refs.borrow().get(reference) {
            return Ok(found.clone());
        }
        let raw = percent_encoding::percent_decode_str(&reference[2..])
            .decode_utf8()
            .map_err(|_| "Invalid $ref pointer")?;
        let mut target = self.doc;
        let mut label = String::new();
        for (i, part) in raw.split('/').enumerate() {
            if i >= 64 {
                return Err("$ref pointer too deep".into());
            }
            if re!(r"~(?:[^01]|$)").is_match(part) {
                return Err("Invalid $ref pointer".into());
            }
            label = part.replace("~1", "/").replace("~0", "~");
            target = match target {
                Value::Array(a) => label.parse::<usize>().ok().and_then(|i| a.get(i)),
                _ => target.get(&label),
            }
            .ok_or_else(|| format!("Unresolved $ref: {reference}"))?;
        }
        object(target, reference)?;
        valid(&label, "$ref label")?;
        self.refs
            .borrow_mut()
            .insert(reference.to_owned(), (target, label.clone()));
        Ok((target, label))
    }
    fn validate(&self, v: &Value, depth: usize) -> Result<()> {
        self.visited.set(self.visited.get() + 1);
        if self.visited.get() > 60000 || depth > 60 {
            return Err("OpenAPI document too large or deeply nested".into());
        }
        match v {
            Value::Object(obj) => {
                if let Some(r) = obj.get("$ref") {
                    self.pointer(r.as_str().unwrap_or(""))?;
                }
                for child in obj.values() {
                    self.validate(child, depth + 1)?;
                }
            }
            Value::Array(a) => {
                for child in a {
                    self.validate(child, depth + 1)?;
                }
            }
            _ => (),
        }
        Ok(())
    }
    fn resolve(&self, value: &'a Value, at: &str) -> Result<&'a Obj> {
        let mut v = object(value, at)?;
        let mut seen = HashSet::new();
        while let Some(r) = v.get("$ref") {
            self.spend()?;
            let key = r.as_str().unwrap_or("");
            if seen.len() >= 32 || !seen.insert(key) {
                return Err(format!("Cyclic or too deep $ref at {at}"));
            }
            v = object(self.pointer(key)?.0, at)?;
        }
        Ok(v)
    }
    fn ty(&self, v: Option<&Value>, depth: usize) -> Result<String> {
        self.spend()?;
        if depth > 12 {
            return Err("Schema type nesting exceeds 12 levels".into());
        }
        let s = match v {
            None | Some(Value::Bool(true)) => return Ok("any".into()),
            Some(Value::Bool(false)) => return Ok("never".into()),
            Some(v) => object(v, "schema")?,
        };
        let mut label = if let Some(r) = s.get("$ref") {
            let key = r.as_str().unwrap_or("");
            let label = self.pointer(key)?.1;
            if self.seen.borrow_mut().insert(key.into()) {
                self.schemas.borrow_mut().push((key.into(), label.clone()));
            }
            label
        } else if let Some(v) = s
            .get("oneOf")
            .or_else(|| s.get("anyOf"))
            .or_else(|| s.get("allOf"))
        {
            let mut result = String::new();
            for option in list(Some(v), "schema alternatives")? {
                if !result.is_empty() {
                    result += if s.contains_key("allOf") {
                        " & "
                    } else {
                        " | "
                    };
                }
                result += &self.ty(Some(option), depth + 1)?;
                if result.len() > 8192 {
                    return Err("Schema type too long".into());
                }
            }
            result
        } else if s.contains_key("items") || s.get("type").and_then(Value::as_str) == Some("array")
        {
            format!("Array<{}>", self.ty(s.get("items"), depth + 1)?)
        } else if s
            .get("additionalProperties")
            .is_some_and(|v| !v.is_null() && *v != false)
            && !s.contains_key("properties")
        {
            format!(
                "Record<string, {}>",
                self.ty(s.get("additionalProperties"), depth + 1)?
            )
        } else if let Some(Value::Array(types)) = s.get("type") {
            types
                .iter()
                .map(|v| name(v, "type"))
                .collect::<Result<Vec<_>>>()?
                .join(" | ")
        } else if let Some(t) = s.get("type").filter(|v| !v.is_null()) {
            name(t, "type")?.into()
        } else if s.contains_key("properties") {
            "object".into()
        } else {
            "any".into()
        };
        if let Some(v) = s.get("format") {
            label += &format!(" ({})", name(v, "format")?);
        }
        if let Some(v) = s.get("enum") {
            let values = list(Some(v), "enum")?;
            if values.len() > 100 || v.to_string().encode_utf16().count() > 1000 {
                return Err("Enum too large".into());
            }
            label += " ∈ ";
            label += &values
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join(", ");
        }
        if label.encode_utf16().count() > 2048 {
            return Err("Schema type too long".into());
        }
        if flag(s, "nullable") {
            label += " | null";
        }
        Ok(label)
    }
    fn fields(&self, v: &Value, prefix: &str, rows: &mut Rows) -> Result<()> {
        if v.is_null() || v.get("$ref").is_some() || v.is_boolean() {
            return Ok(());
        }
        self.spend()?;
        if let Some(items) = v.get("items") {
            self.fields(items, &format!("{prefix}[]"), rows)?;
        }
        for key in ["allOf", "oneOf", "anyOf"] {
            for (i, sub) in list(v.get(key), key)?.iter().enumerate() {
                if key == "allOf" {
                    self.fields(sub, prefix, rows)?;
                } else {
                    self.fields(sub, &format!("{prefix} ({})", i + 1), rows)?;
                }
            }
        }
        let required: HashSet<_> = list(v.get("required"), "schema.required")?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for (key, spec) in optional(v.get("properties"), "properties")?
            .into_iter()
            .flatten()
        {
            valid(key, "property")?;
            let path = if prefix.is_empty() {
                key.to_string()
            } else {
                format!("{prefix}.{key}")
            };
            if rows.len() >= 2048 || path.encode_utf16().count() > 512 {
                return Err("Too many or deeply nested fields".into());
            }
            rows.push(vec![
                cell(&path),
                cell(&self.ty(Some(spec), 0)?),
                self.required(required.contains(key.as_str())),
                description(spec.get("description"))?,
            ]);
            self.fields(spec, &path, rows)?;
        }
        Ok(())
    }
    fn payload(&self, spec: &Obj, prefix: &str, rows: &mut Rows) -> Result<Rows> {
        let Some(content) = optional(spec.get("content"), "content")? else {
            return Ok(vec![]);
        };
        if content.len() > 64 {
            return Err("Too many media types in one payload".into());
        }
        let mut result = Vec::new();
        for (mime, media) in content {
            self.spend()?;
            let schema = object(media, "media type")?.get("schema");
            let label = cell(valid(mime, "media type")?);
            let ty = if let Some(schema) = schema {
                let prefix = if content.len() > 1 {
                    format!("{prefix} {mime}").trim().to_owned()
                } else {
                    prefix.into()
                };
                self.fields(schema, &prefix, rows)?;
                cell(&self.ty(Some(schema), 0)?)
            } else {
                String::new()
            };
            result.push(vec![label, ty]);
        }
        Ok(result)
    }
}
pub fn parse(page: &mut Page, source: &str, ext: &str) -> Result<()> {
    let doc: Value = if ext == "json" {
        serde_json::from_str(source).map_err(|e| e.to_string())?
    } else {
        // Reject aliases before deserialization so expansion cannot occur.
        reject_aliases(source)?;
        serde_yaml_ng::from_str(source).map_err(|e| e.to_string())?
    };
    object(&doc, "document")?;
    if !re!(r"^3\.[0-9]+\.[0-9]+(?:[-+][A-Za-z0-9_.+-]+)?$")
        .is_match(doc["openapi"].as_str().unwrap_or(""))
    {
        return Err("Expected OpenAPI 3.x".into());
    }
    let paths = object(&doc["paths"], "paths")?;
    let api = Api {
        doc: &doc,
        refs: RefCell::default(),
        schemas: RefCell::default(),
        seen: RefCell::default(),
        visited: Cell::new(0),
        work: Cell::new(0),
        required: page.t("필수", "Required"),
        optional: page.t("선택", "Optional"),
    };
    api.validate(&doc, 0)?;
    let mut operations = HashSet::new();
    let ty = page.t("유형", "Type");
    let desc = page.t("설명", "Description");
    let presence = page.t("입력", "Presence");
    let field_headers = [page.t("필드", "Field"), ty, presence, desc];
    let info = optional(doc.get("info"), "info")?;
    let title = description(info.and_then(|v| v.get("title")))?;
    let mut heading = if title.is_empty() {
        "# API".to_owned()
    } else {
        format!("# {title}")
    };
    if let Some(version) = info.and_then(|v| v.get("version")).filter(|v| !v.is_null()) {
        let s = version
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| version.to_string());
        if !s.is_empty() {
            heading += &format!(" · {}", plain(&s));
        }
    }
    page.add(heading)?;
    page.add(description(info.and_then(|v| v.get("description")))?)?;
    let mut routes: Vec<_> = paths.keys().collect();
    routes.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    for route in routes {
        if route.starts_with("x-") {
            continue;
        }
        if !route.starts_with('/') || route.encode_utf16().count() > 480 {
            return Err("Invalid OpenAPI path".into());
        }
        let path = api.resolve(&paths[route], route)?;
        for method in [
            "get", "post", "put", "patch", "delete", "head", "options", "trace",
        ] {
            let Some(raw) = path.get(method) else {
                continue;
            };
            let id = format!("{} {route}", method.to_ascii_uppercase());
            let op = api.resolve(raw, &id)?;
            let operation = op
                .get("operationId")
                .map(|v| name(v, "operationId"))
                .transpose()?
                .unwrap_or("");
            if !operation.is_empty() && !operations.insert(operation) {
                return Err(format!("Duplicate operationId: {operation}"));
            }
            page.section(&id, operation, 2)?;
            page.add(joined([
                if flag(op, "deprecated") {
                    page.t("**지원 중단 예정**", "**Deprecated**").into()
                } else {
                    String::new()
                },
                if operation.is_empty() {
                    String::new()
                } else {
                    code(operation)
                },
                description(op.get("summary"))?,
            ]))?;
            page.add(description(op.get("description"))?)?;
            // Operation-level parameters override by location and name, but
            // keep the position of the original path-level entry.
            let mut order = Vec::new();
            let mut parameters = HashMap::new();
            for raw in list(path.get("parameters"), "parameters")?
                .iter()
                .chain(list(op.get("parameters"), "parameters")?)
            {
                api.spend()?;
                let p = api.resolve(raw, "parameter")?;
                let location = p.get("in").and_then(Value::as_str).unwrap_or("");
                if !matches!(location, "path" | "query" | "header" | "cookie") {
                    return Err("Invalid parameter location".into());
                }
                let key = name(p.get("name").unwrap_or(&Value::Null), "parameter name")?;
                if parameters.insert((location, key), p).is_none() {
                    order.push((location, key));
                }
            }
            let mut rows = Vec::new();
            for (location, key) in order {
                let p = parameters[&(location, key)];
                let desc = p
                    .get("description")
                    .filter(|v| !v.is_null())
                    .or_else(|| p.get("schema")?.get("description"));
                rows.push(vec![
                    cell(key),
                    location.into(),
                    cell(&api.ty(p.get("schema"), 0)?),
                    api.required(location == "path" || flag(p, "required")),
                    description(desc)?,
                ]);
            }
            page.table(
                page.t("매개변수", "Parameters"),
                &[
                    page.t("이름", "Name"),
                    page.t("위치", "In"),
                    ty,
                    presence,
                    desc,
                ],
                rows,
            )?;
            if let Some(v) = op.get("requestBody").filter(|v| !v.is_null()) {
                let request = api.resolve(v, "requestBody")?;
                let mut fields = Vec::new();
                let content = api.payload(request, "", &mut fields)?;
                page.add(format!(
                    "**{}** · {}",
                    page.t("요청 본문", "Request body"),
                    api.required(flag(request, "required"))
                ))?;
                page.add(description(request.get("description"))?)?;
                page.table("", &[page.t("미디어 형식", "Media type"), ty], content)?;
                page.table("", &field_headers, fields)?;
            }
            let mut responses = Vec::new();
            let mut fields = Vec::new();
            for (status, raw) in optional(op.get("responses"), "responses")?
                .into_iter()
                .flatten()
            {
                if status.starts_with("x-") {
                    continue;
                }
                if !re!(r"^(?:default|[1-5](?:[0-9]{2}|XX))$").is_match(status) {
                    return Err("Invalid response status".into());
                }
                let response = api.resolve(raw, &format!("response {status}"))?;
                let content = api.payload(response, status, &mut fields)?;
                responses.push(vec![
                    code(status),
                    content
                        .into_iter()
                        .map(joined)
                        .collect::<Vec<_>>()
                        .join(", "),
                    description(response.get("description"))?,
                ]);
            }
            page.table(
                page.t("응답", "Responses"),
                &[
                    page.t("상태", "Status"),
                    page.t("콘텐츠 및 유형", "Content and type"),
                    desc,
                ],
                responses,
            )?;
            page.table(
                page.t("응답 필드", "Response fields"),
                &field_headers,
                fields,
            )?;
        }
    }
    // Named, possibly recursive schemas are rendered as separate sections.
    // Resolving one schema may add new names to this queue.
    let mut i = 0;
    loop {
        let Some((reference, label)) = api.schemas.borrow().get(i).cloned() else {
            break;
        };
        i += 1;
        let schema = api.resolve(api.pointer(&reference)?.0, &reference)?;
        let mut fields = Vec::new();
        page.section(
            &format!("{}{label}", page.t("스키마 ", "Schema ")),
            &label,
            2,
        )?;
        let v = Value::Object(schema.clone());
        page.add(code(&api.ty(Some(&v), 0)?))?;
        page.add(description(schema.get("description"))?)?;
        api.fields(&v, "", &mut fields)?;
        page.table("", &field_headers, fields)?;
    }
    Ok(())
}

fn reject_aliases(source: &str) -> Result<()> {
    // Match alias tokens at node boundaries, excluding quoted literals and
    // raw scalar blocks such as descriptions containing Markdown emphasis.
    let mut block = None;
    let mut quote = None;
    for row in source.lines() {
        let s = row.trim_start();
        let indent = row.len() - s.len();
        if s.is_empty() || block.is_some_and(|n| indent > n) {
            continue;
        }
        block = None;
        let mut iter = s.char_indices().peekable();
        let mut boundary = true;
        while let Some((i, c)) = iter.next() {
            if let Some(q) = quote {
                if c == '\\' && q == '"' {
                    iter.next();
                } else if c == q {
                    if q == '\'' && iter.peek().is_some_and(|(_, c)| *c == '\'') {
                        iter.next();
                    } else {
                        quote = None;
                    }
                }
                continue;
            }
            if boundary {
                match c {
                    '#' => break,
                    '"' | '\'' => quote = Some(c),
                    '*' => return Err("YAML aliases are not supported in OpenAPI documents".into()),
                    '|' | '>' if re!(r"^[|>][0-9+-]*\s*(?:#.*)?$").is_match(&s[i..]) => {
                        block = Some(indent);
                        break;
                    }
                    _ => (),
                }
            }
            boundary = matches!(c, '[' | '{' | ',' | ':')
                || boundary && c.is_whitespace()
                || c == '-' && i == 0;
        }
    }
    Ok(())
}
