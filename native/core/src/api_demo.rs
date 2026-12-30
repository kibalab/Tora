//! An interactive example is rendered fully offline, with escaped local data.
//! No network clients or credentials participate in the rendering process.
use crate::extensions::{bounded, display, local, quote, Spec};
use crate::{esc, json, keys, s, safe_part, tr, yaml, Result, Source, V};
use regex::Regex;
use std::{collections::HashSet, fmt::Write, sync::LazyLock};

struct Field<'a> {
    name: &'a str,
    at: &'a str,
    kind: &'a str,
    required: bool,
    value: String,
    options: Vec<String>,
    description: &'a str,
}

fn primitive(value: &V) -> bool {
    matches!(value, V::String(_) | V::Number(_) | V::Bool(_))
}

fn fields<'a>(spec: &Spec<'a>, item: &'a V, op: &'a V, route: &str) -> Result<Vec<Field<'a>>> {
    let mut fields = Vec::new();
    for raw in spec.parameters(item, op)? {
        let name = s(&raw["name"]);
        let at = s(&raw["in"]);
        if at == "path" && !route.contains(&format!("{{{name}}}")) {
            return Err(format!("unknown path parameter {name}"));
        }
        let schema = spec.resolve(&raw["schema"])?;
        let kind = schema["type"].as_str().unwrap_or("string");
        if !matches!(kind, "string" | "number" | "integer" | "boolean") {
            return Err(format!("unsupported parameter type {kind}"));
        }
        let required = at == "path" || raw["required"] == true;
        let options = if !schema["enum"].is_null() {
            let list = schema["enum"].as_array().ok_or("invalid parameter enum")?;
            if !list.iter().all(primitive) {
                return Err(format!("expected primitive values for {name}"));
            }
            list.iter().map(display).collect::<Vec<_>>()
        } else if kind == "boolean" {
            vec!["true".into(), "false".into()]
        } else {
            vec![]
        };
        let value = match spec
            .example(raw)?
            .filter(|v| !v.is_null())
            .or_else(|| schema.get("default").filter(|v| !v.is_null()))
        {
            Some(v) if !primitive(v) => {
                return Err(format!("expected primitive values for {name}"))
            }
            Some(v) => display(v),
            None if required => options.first().cloned().unwrap_or_else(|| {
                if kind == "string" {
                    name.into()
                } else {
                    "1".into()
                }
            }),
            None => String::new(),
        };
        if !options.is_empty() && !value.is_empty() && !options.contains(&value) {
            return Err(format!("invalid example {name}"));
        }
        fields.push(Field {
            name,
            at,
            kind,
            required,
            value,
            options,
            description: s(&raw["description"]),
        });
    }
    static PARAM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{([^{}]+)\}").unwrap());
    for capture in PARAM.captures_iter(route) {
        if !fields
            .iter()
            .any(|p| p.at == "path" && p.name == &capture[1])
        {
            return Err(format!("missing parameter {}", &capture[1]));
        }
    }
    Ok(fields)
}

impl Field<'_> {
    fn control(&self, locale: &str) -> String {
        let name = esc(self.name);
        let value = esc(&self.value);
        let at = self.at;
        let kind = self.kind;
        let required = if self.required { " required" } else { "" };
        let attributes = format!(
            r#"disabled data-api-param="{name}" data-api-in="{at}" data-api-type="{kind}" data-api-default="{value}"{required}"#
        );
        let control = if self.options.is_empty() {
            format!(
                r#"<input {attributes} type="text" autocomplete="off" spellcheck="false" value="{value}">"#
            )
        } else {
            let mut out = format!("<select {attributes}>");
            for key in (!self.required)
                .then_some("")
                .into_iter()
                .chain(self.options.iter().map(String::as_str))
            {
                let selected = if key == self.value { " selected" } else { "" };
                let label = if key.is_empty() {
                    "—".into()
                } else {
                    esc(key)
                };
                write!(
                    out,
                    r#"<option value="{}"{selected}>{label}</option>"#,
                    esc(key)
                )
                .unwrap();
            }
            out += "</select>";
            out
        };
        let state = if self.required {
            tr(locale, " · 필수", " · required", " · 必須")
        } else {
            ""
        };
        let msg = if self.description.is_empty() {
            String::new()
        } else {
            format!("<small>{}</small>", esc(self.description))
        };
        format!("<label><span><b>{name}</b><small>{at} · {kind}{state}</small></span>{control}{msg}</label>")
    }
}

fn examples(method: &str, route: &str, params: &[Field], payload: Option<&V>) -> [String; 3] {
    use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
    let mut path = route.to_string();
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    for p in params {
        if p.at == "path" {
            const COMPONENT: &percent_encoding::AsciiSet = &NON_ALPHANUMERIC
                .remove(b'-')
                .remove(b'_')
                .remove(b'.')
                .remove(b'~');
            let encoded = utf8_percent_encode(&p.value, COMPONENT).to_string();
            path = path.replace(&format!("{{{}}}", p.name), &encoded)
        } else if !p.value.is_empty() {
            query.append_pair(p.name, &p.value);
        }
    }
    let target = format!("https://example.invalid{path}");
    let query = query.finish();
    let target = if query.is_empty() {
        target
    } else {
        format!("{target}?{query}")
    };
    let flag = if method == "HEAD" {
        "--head".into()
    } else {
        format!("-X {method}")
    };
    let mut curl = format!("curl --globoff {flag} {}", quote(&target));
    let mut python=format!("from urllib.request import Request, urlopen\nfrom urllib.error import HTTPError\n\nrequest = Request(\n    {},\n    method={},\n",json!(target),json!(method));
    let mut init = json!({"method":method});
    if let Some(body) = payload {
        let text = body.to_string();
        let headers = json!({"Content-Type":"application/json"});
        curl += " \\\n  -H 'Content-Type: application/json' \\\n  --data-raw ";
        curl += &quote(&text);
        writeln!(
            python,
            "    headers={headers},\n    data={}.encode(\"utf-8\"),",
            json!(text)
        )
        .unwrap();
        init["headers"] = headers;
        init["body"] = V::String(text);
    }
    python+=")\ntry:\n    result = urlopen(request)\nexcept HTTPError as error:\n    result = error\nwith result:\n    print(result.status, result.read().decode(\"utf-8\"))";
    let js=format!("const url = {}\nconst response = await fetch(url, {init:#})\nconsole.log(response.status, await response.text())",json!(target));
    [curl, js, python]
}

fn operation<'a>(
    spec: &Spec<'a>,
    route: &str,
    method: &str,
    item: &'a V,
    op: &'a V,
    locale: &str,
    ordinal: usize,
) -> Result<(String, V)> {
    let t = |ko, en, ja| tr(locale, ko, en, ja);
    let heading = format!("{method} {route}");
    let id = s(&op["operationId"]);
    let section = if safe_part(id, false) {
        format!("kd-api-{id}")
    } else {
        format!("kd-api-{ordinal}")
    };
    if op
        .get("summary")
        .is_some_and(|x| !x.is_null() && !x.is_string())
    {
        return Err(format!("{heading} expected a text summary"));
    }
    let label = [s(&op["summary"]), id, &heading]
        .into_iter()
        .find(|x| !x.is_empty())
        .unwrap();
    let params = fields(spec, item, op, route).map_err(|e| format!("{heading} {e}"))?;
    let mut controls = params.iter().map(|p| p.control(locale)).collect::<String>();
    let body = spec.resolve(&op["requestBody"])?;
    let fallback = json!({});
    let mut payload = None;
    if !body.is_null() {
        let media = &body["content"]["application/json"];
        if media.is_null() || matches!(method, "GET" | "HEAD") {
            return Err(format!(
                "{heading} expected a JSON body on a supported method"
            ));
        }
        let data = spec.example(media)?.unwrap_or(&fallback);
        payload = Some(data);
        let text = esc(&format!("{data:#}"));
        let rows = text.lines().count().clamp(3, 12);
        let required = if body["required"] == true {
            " required"
        } else {
            ""
        };
        write!(controls,r#"<label class="ka-payload"><b>{} · JSON</b><textarea disabled data-api-default="{text}"{required} rows="{rows}" autocomplete="off" spellcheck="false">{text}</textarea></label>"#,t("요청 본문","Request body","リクエスト本文")).unwrap();
    }
    let mut tabs = String::new();
    let mut snippets = String::new();
    let languages = [
        ("curl", "cURL"),
        ("javascript", "JavaScript"),
        ("python", "Python"),
    ];
    for ((key, title), text) in languages
        .into_iter()
        .zip(examples(method, route, &params, payload))
    {
        write!(
            tabs,
            r#"<button type="button" data-api-lang="{key}">{title}</button>"#
        )
        .unwrap();
        write!(snippets,r#"<div data-api-sample="{key}"><strong>{title}</strong><pre tabindex="0">{}</pre></div>"#,esc(&text)).unwrap();
    }
    let responses = spec.responses(op, &heading)?;
    let mut statuses = String::new();
    let mut options = String::new();
    for (code, response) in &responses {
        write!(options, "<option>{code}</option>").unwrap();
        write!(
            statuses,
            r#"<div data-api-response="{code}"><p><b>{code}</b> {}</p>"#,
            esc(s(&response["description"]))
        )
        .unwrap();
        if let Some(data) = spec.example(&response["content"]["application/json"])? {
            write!(
                statuses,
                r#"<pre tabindex="0">{}</pre>"#,
                esc(&format!("{data:#}"))
            )
            .unwrap();
        }
        statuses += "</div>";
    }
    let selector = if responses.len() < 2 {
        String::new()
    } else {
        format!(
            r#"<select data-api-tools hidden data-api-status aria-label="{}">{options}</select>"#,
            t("응답 상태", "Response status", "レスポンスのステータス")
        )
    };
    let description = s(&op["description"]);
    let mut words = vec![heading.as_str(), id, description];
    words.extend(params.iter().map(|p| p.name));
    let search_text = words
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let symbols = [heading.as_str(), id]
        .into_iter()
        .filter(|v| !v.is_empty())
        .map(|name| json!({"kind":"api","name":name}))
        .collect::<Vec<_>>();
    let entry = json!({"section":section,"label":label,"body":search_text,"symbols":symbols});
    let reset = if controls.is_empty() {
        String::new()
    } else {
        format!(
            r#"<button type="button" data-api-reset>{}</button>"#,
            t("초기화", "Reset", "リセット")
        )
    };
    let fields = if controls.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="ka-fields">{controls}</div>"#)
    };
    let subtitle = if !id.is_empty() && id != label {
        format!("<small>{}</small>", esc(id))
    } else {
        String::new()
    };
    let summary = if description.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", esc(description))
    };
    let route = esc(route);
    let label = esc(label);
    let html = format!(
        r#"<section class="ka-demo" data-api-demo data-api-method="{method}" data-api-path="{route}">
      <h3 id="{section}">{label}</h3>
      <div class="ka-line"><b>{method}</b> <code>{route}</code>{subtitle}</div>
      {summary}
      {fields}
      <div class="ka-actions" data-api-tools hidden>
        <span role="group" aria-label="{}">{tabs}</span>
        <span>{reset}
          <button type="button" aria-live="polite" data-api-copy>{}</button>
        </span>
      </div>
      <div role="alert"></div>{snippets}
      <div class="ka-line"><strong>{}</strong>{selector}</div>
      <div aria-live="polite">{statuses}</div>
      <small>{}</small>
    </section>"#,
        t("예제 언어", "Sample language", "サンプルの言語"),
        t("코드 복사", "Copy code", "コードをコピー"),
        t("모의 응답", "Mock response", "模擬レスポンス"),
        t(
            "입력값은 이 화면에서만 사용합니다. 요청은 전송되지 않습니다.",
            "Values stay on this page. No request is sent.",
            "入力値はこのページ内でのみ使用します。リクエストは送信されません。"
        )
    );
    Ok((html, entry))
}

fn render_spec(data: &V, locale: &str) -> Result<(String, Vec<V>)> {
    let spec = Spec::new(data, true)?;
    let mut ids = HashSet::new();
    let mut html = vec![];
    let mut entries = vec![];
    for route in keys(&data["paths"]) {
        if route.starts_with("x-") {
            continue;
        }
        if !route.starts_with('/')
            || route.starts_with("//")
            || route.contains(['?', '#', '\\'])
            || route.contains(char::is_whitespace)
        {
            return Err(format!("invalid path {route}"));
        }
        let item = spec.resolve(&data["paths"][route])?;
        for method in ["get", "post", "put", "patch", "delete", "options", "head"] {
            if let Some(op) = item.get(method) {
                if let Some(id) = op.get("operationId") {
                    if s(id).trim().is_empty() || !ids.insert(s(id)) {
                        return Err("missing or duplicate operationId".into());
                    }
                }
                let (text, entry) = operation(
                    &spec,
                    route,
                    &method.to_ascii_uppercase(),
                    item,
                    op,
                    locale,
                    html.len() + 1,
                )?;
                html.push(text);
                entries.push(entry);
            }
        }
    }
    if html.is_empty() {
        return Err("no supported operations".into());
    }
    Ok((html.join("\n"), entries))
}

pub(crate) fn render(
    source: &dyn Source,
    folder: &str,
    file: &str,
    config: &V,
    locale: &str,
) -> Result<(String, Vec<V>)> {
    if config.is_null() {
        return Ok((String::new(), vec![]));
    }
    let run = || -> Result<(String, Vec<V>)> {
        let name = local(folder, file, s(config)).map_err(|_| "expected a relative file")?;
        if !matches!(name.rsplit('.').next(), Some("json" | "yml" | "yaml")) {
            return Err("expected local YAML or JSON".into());
        }
        let data = yaml(&bounded(source, &name)?, &name)?;
        render_spec(&data, locale)
    };
    run().map_err(|e| format!("{file} apiDemo — {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Files;
    #[test]
    fn local_parameters_and_response_examples_are_escaped() {
        let data = json!({"openapi":"3.0.0","servers":[{"url":"https://unused.invalid"}],"paths":{"/plain":{"get":{
            "summary":"<b>label</b>","parameters":[{"in":"header","name":"unused-header","example":"omit-me"},{"in":"cookie","name":"unused-cookie"}],
            "responses":{"200":{"$ref":"#/components/responses/OK"}}}}},"components":{"responses":{"OK":{
            "description":"Complete","content":{"application/json":{"examples":{"first":{"value":{"message":"<sample>"}}}}}}}}});
        let (html, entries) = render_spec(&data, "en").unwrap();
        assert_eq!(entries[0]["symbols"][0]["name"], "GET /plain");
        for ok in [
            "&lt;b&gt;label&lt;/b&gt;",
            "&lt;sample&gt;",
            "Mock response",
        ] {
            assert!(html.contains(ok))
        }
        for bad in ["unused", "omit-me", "data-api-status", "data-api-reset"] {
            assert!(!html.contains(bad))
        }
    }
    #[test]
    fn public_inputs_keep_the_same_three_offline_examples() {
        let data = json!({"openapi":"3.1.0","paths":{"/projects/{id}":{"post":{
            "operationId":"saveProject","parameters":[{"in":"path","name":"id","example":"summer trip/a"},
            {"in":"query","name":"tag","example":"a+b & c"},{"in":"query","name":"skip","example":""}],
            "requestBody":{"content":{"application/json":{"example":{"title":"It's fine","count":2}}}},
            "responses":{"201":{"description":"Saved"},"400":{"description":"Check"}}}}}});
        let (html, entries) = render_spec(&data, "en").unwrap();
        assert_eq!(
            html.matches("https://example.invalid/projects/summer%20trip%2Fa?tag=a%2Bb+%26+c")
                .count(),
            3
        );
        assert!(html.contains("data-api-response=\"400\"") && html.contains("data-api-status"));
        assert!(!html.contains("skip="));
        assert!(html.contains("It&#39;\\&#39;&#39;s fine"));
        assert_eq!(entries[0]["section"], "kd-api-saveProject");
        assert_eq!(entries[0]["symbols"][1]["name"], "saveProject");
    }
    #[test]
    fn broken_refs_and_path_parameters_are_rejected() {
        for bad in [
            "../other.yml",
            "https://example.invalid/spec.yml",
            "/tmp/spec.yml",
        ] {
            assert!(
                render(&Files::new(), "docs", "docs/api.md", &json!(bad), "en")
                    .unwrap_err()
                    .contains("relative file")
            )
        }
        for (route, op, expected) in [
            (
                "/x",
                json!({"responses":{"200":{"$ref":"https://example.invalid/a"}}}),
                "local $ref",
            ),
            (
                "/x",
                json!({"responses":{"200":{"$ref":"#/missing"}}}),
                "missing $ref",
            ),
            ("/x", json!({}), "missing responses"),
            ("/x/{key}", json!({}), "missing parameter"),
        ] {
            let spec = json!({"openapi":"3.0.0","paths":{route:{"get":op}}});
            assert!(render_spec(&spec, "en").unwrap_err().contains(expected))
        }
    }
}
