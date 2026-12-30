//! Authoring-only loopback listener. No editor endpoint is linked into tora-server.
use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{
        sse::{Event, KeepAlive},
        IntoResponse, Response, Sse,
    },
    Router,
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    convert::Infallible,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;
use tora_core::{compile, Disk, Options, Output, Source};
use tora_server::{site::content_type, Result};

const READER:&str="default-src 'none'; img-src 'self' data:; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; font-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";
const EDITOR:&str="default-src 'none'; style-src 'self'; img-src 'self' data:; script-src 'self'; frame-src 'self'; connect-src 'self'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'; form-action 'none'";
const FRAME:&str="default-src 'none'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; script-src 'self'; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'self'";
const MEDIA: &str = "default-src 'none'; sandbox; frame-ancestors 'none'";
const HTML: &str = "text/html; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const JSON: &str = "application/json; charset=utf-8";
macro_rules! web {
    ($name:literal) => {
        include_str!(concat!("../../../web/", $name))
    };
}
fn key() -> String {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("OS randomness");
    format!("{:032x}", u128::from_be_bytes(bytes))
}
struct Draft {
    id: String,
    project: Option<String>,
    folder: Disk,
    result: Output,
}
struct Host {
    root: PathBuf,
    out: PathBuf,
    opts: Options,
    host: String,
    edit: bool,
    key: String,
    changes: watch::Sender<Value>,
    drafts: Mutex<VecDeque<Draft>>,
}
impl Host {
    fn rebuild(&self) {
        let next = match tora_core::build(&self.root, &self.out, &self.opts) {
            Ok(result) => {
                println!(
                    "Tora · {} pages → {}",
                    result.pages.len(),
                    self.out.display()
                );
                json!({"current":key(),"error":""})
            }
            Err(msg) => {
                let msg = msg.replace(&self.root.to_string_lossy().to_string(), "");
                eprintln!("Tora · {msg}");
                json!({"current":self.changes.borrow()["current"],"error":msg})
            }
        };
        self.changes.send_replace(next);
    }
    fn editor(&self, input: Value) -> std::result::Result<Value, tora_editor_core::Error> {
        let mut drafts = self.drafts.lock().unwrap_or_else(|lock| lock.into_inner());
        let mdx = self.opts.mdx;
        if input["action"] != "preview" {
            let validate = |text: &str| {
                compile(
                    &Disk::new(&self.root)?,
                    &Options {
                        settings: Some(text.into()),
                        ..self.opts.clone()
                    },
                )
                .map(|_| ())
            };
            let result = tora_editor_core::request(&self.root, &self.out, mdx, &input, &validate)?;
            if input["action"] == "project" && input["op"] == "remove" {
                drafts.retain(|d| d.project.as_deref() != input["path"].as_str())
            }
            return Ok(result);
        }
        let (root, file) = tora_editor_core::preview_source(&self.root, mdx, &input)?;
        let folder = Disk::new(&root)?;
        let name = file
            .strip_prefix(root)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let draft = Some((name, input["text"].as_str().unwrap_or_default().to_owned()));
        let result = compile(
            &folder,
            &Options {
                draft,
                ..self.opts.clone()
            },
        )?;
        let id = key();
        let reply = json!({"path":result.draft["url"],"pages":result.draft["pages"],"prefix":format!("/.tora/draft/{id}/"),"live":result.draft["live"]});
        while drafts.len() >= 8 {
            drafts.pop_front();
        }
        drafts.push_back(Draft {
            id,
            project: input["project"].as_str().map(str::to_owned),
            folder,
            result,
        });
        Ok(reply)
    }
    fn draft(&self, tail: &str) -> Option<Response> {
        let (id, file) = tail.split_once('/')?;
        let file = percent_encoding::percent_decode_str(file)
            .decode_utf8()
            .ok()?;
        let kind = content_type(file.rsplit_once('.')?.1)?;
        let all = self.drafts.lock().ok()?;
        let row = all.iter().find(|d| d.id == id)?;
        if let Some(bytes) = row.result.files.get(file.as_ref()) {
            if row.result.draft["url"] == file.as_ref() {
                let html = std::str::from_utf8(bytes).ok()?.replace(
                    "</head>",
                    r#"<link rel="stylesheet" href="/.tora/editor-frame.css"></head>"#,
                );
                return Some(reply(200, html, kind, FRAME));
            }
            return Some(reply(200, bytes.to_owned(), kind, READER));
        }
        let path = row.result.media.get(file.as_ref())?;
        Some(reply(200, row.folder.read(path).ok()?, kind, MEDIA))
    }
    fn get(&self, path: &str, query: Option<&str>) -> Option<Response> {
        if let Some(route) = path.strip_prefix("/.tora/") {
            if route == "live.js" {
                return Some(reply(200, web!("live.js"), JS, READER));
            }
            if !self.edit {
                return None;
            }
            if route == "tora.svg" {
                return Some(reply(
                    200,
                    tora_core::favicon(),
                    content_type("svg")?,
                    READER,
                ));
            }
            if route == "edit" {
                return Some(reply(
                    200,
                    web!("editor.html")
                        .replace("__EDITOR_KEY__", &self.key)
                        .replace("<!-- TORA_WORDMARK -->", &tora_core::wordmark()),
                    HTML,
                    EDITOR,
                ));
            }
            if let Some(tail) = route.strip_prefix("draft/") {
                return self.draft(tail);
            }
            let text = match route {
                "editor.css" => web!("editor.css"),
                "editor.js" => web!("editor.js"),
                "editor-live.js" => web!("editor-live.js"),
                "editor-projects.css" => web!("editor-projects.css"),
                "editor-projects.js" => web!("editor-projects.js"),
                "editor-compare.js" => web!("editor-compare.js"),
                "editor-compare.css" => web!("editor-compare.css"),
                "editor-frame.css" => web!("editor-frame.css"),
                _ => return None,
            };
            return Some(reply(
                200,
                text,
                content_type(route.rsplit_once('.')?.1)?,
                READER,
            ));
        }
        let revision = self.changes.borrow().clone();
        let rev = revision["current"].as_str().unwrap_or("");
        let inject = |html: &str| {
            html.replace(
                "</head>",
                &format!(
                    r#"<script defer data-revision="{rev}" src="/.tora/live.js"></script></head>"#
                ),
            )
        };
        if rev.is_empty() {
            let error = revision["error"]
                .as_str()
                .unwrap_or("")
                .replace('&', "&amp;")
                .replace('<', "&lt;");
            let html = format!(
                r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>문서 확인 · Tora</title>
       <style>:root{{color-scheme:light dark;font:16px/1.6 system-ui,sans-serif;color:light-dark(#111317,#f6f7f8)}}body{{max-width:42rem;margin:12vh auto;padding:0 24px}}.tora-wordmark{{display:block;height:28px;width:auto}}h1{{margin:2rem 0 .5rem;font-size:1.4rem}}p{{margin:0;color:light-dark(#606776,#a6afc1)}}pre{{white-space:pre-wrap;overflow-wrap:anywhere}}</style></head>
       <body><main>{}<h1>미리보기를 만들 수 없습니다</h1><p>오류를 수정하고 저장하면 미리보기가 다시 열립니다.</p><noscript><pre>{error}</pre></noscript></main></body></html>"#,
                tora_core::wordmark()
            );
            return Some(reply(503, inject(&html), HTML, READER));
        }
        if path == "/health" {
            return Some(reply(
                200,
                r#"{"service":"tora","revision":"dev"}"#,
                JSON,
                READER,
            ));
        }
        let mut name = percent_encoding::percent_decode_str(path.strip_prefix('/')?)
            .decode_utf8()
            .ok()?
            .to_string();
        if name.is_empty() || name.ends_with('/') {
            name.push_str("index.html")
        }
        if name
            .split('/')
            .any(|s| s.is_empty() || s.starts_with('.') || s.contains(['\\', ':']))
        {
            return None;
        }
        let disk = Disk::new(&self.out).ok()?;
        if disk.exists(&format!("{name}/index.html")) {
            let loc = format!(
                "{path}/{}",
                query.map(|q| format!("?{q}")).unwrap_or_default()
            );
            return Some(
                (StatusCode::PERMANENT_REDIRECT, [(header::LOCATION, loc)]).into_response(),
            );
        }
        let kind = content_type(name.rsplit_once('.')?.1)?;
        let bytes = disk.read(&name).ok()?;
        Some(if kind == HTML {
            reply(200, inject(std::str::from_utf8(&bytes).ok()?), kind, READER)
        } else {
            reply(200, bytes, kind, READER)
        })
    }
}
fn reply(status: u16, data: impl Into<Body>, kind: &'static str, csp: &'static str) -> Response {
    (
        StatusCode::from_u16(status).unwrap(),
        [
            (header::CONTENT_TYPE, kind),
            (header::CONTENT_SECURITY_POLICY, csp),
        ],
        data.into(),
    )
        .into_response()
}
fn allowed(headers: &HeaderMap, host: &str) -> bool {
    headers.get(header::HOST).is_some_and(|h| h == host)
        && headers
            .get(header::ORIGIN)
            .is_none_or(|v| v == &format!("http://{host}"))
}
async fn handle(host: Arc<Host>, request: Request) -> Response {
    let path = request.uri().path().to_owned();
    if !allowed(request.headers(), &host.host) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if host.edit && path == "/.tora/api" {
        if request.method() != Method::POST {
            return StatusCode::METHOD_NOT_ALLOWED.into_response();
        }
        let h = request.headers();
        if h.get(header::ORIGIN).is_none()
            || h.get("x-tora-editor")
                .is_none_or(|v| v != host.key.as_str())
            || h.get(header::CONTENT_TYPE)
                .is_none_or(|v| v != "application/json")
        {
            return StatusCode::FORBIDDEN.into_response();
        }
        let Ok(bytes) = to_bytes(request.into_body(), 2 * 1024 * 1024 + 8192).await else {
            return reply(413, r#"{"error":"문서가 너무 큽니다."}"#, JSON, READER);
        };
        let Ok(input) = serde_json::from_slice(&bytes) else {
            return reply(400, r#"{"error":"잘못된 요청입니다."}"#, JSON, READER);
        };
        return match tokio::task::spawn_blocking(move || host.editor(input)).await {
            Ok(Ok(v)) => reply(200, v.to_string(), JSON, READER),
            Ok(Err(e)) => reply(
                e.status,
                json!({"error":e.message.chars().take(1800).collect::<String>()}).to_string(),
                JSON,
                READER,
            ),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    if path == "/.tora/events" {
        let events = futures_util::stream::unfold(
            (host.changes.subscribe(), true),
            |(mut rx, first)| async move {
                if !first {
                    rx.changed().await.ok()?;
                }
                let data = rx.borrow_and_update().to_string();
                Some((
                    Ok::<_, Infallible>(Event::default().data(data)),
                    (rx, false),
                ))
            },
        );
        return Sse::new(events)
            .keep_alive(KeepAlive::default())
            .into_response();
    }
    let query = request.uri().query().map(str::to_owned);
    tokio::task::spawn_blocking(move || host.get(&path, query.as_deref()))
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}
async fn serve(State(host): State<Arc<Host>>, request: Request) -> Response {
    let mut result = handle(host, request).await;
    let h = result.headers_mut();
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
        ("x-robots-tag", "noindex"),
        ("cross-origin-resource-policy", "same-origin"),
        ("content-security-policy", READER),
    ] {
        h.entry(name).or_insert(value.parse().unwrap());
    }
    result
}

fn stamp(root: &Path) -> u64 {
    Disk::new(root)
        .map(|disk| disk.change_stamp(true))
        .unwrap_or_default()
}
pub async fn run(
    listener: tokio::net::TcpListener,
    root: PathBuf,
    out: PathBuf,
    opts: Options,
    edit: bool,
    file: Option<&str>,
) -> Result<()> {
    let address = listener.local_addr()?.to_string();
    let (changes, _) = watch::channel(json!({"current":"","error":""}));
    let host = Arc::new(Host {
        root,
        out,
        edit,
        changes,
        opts,
        key: key(),
        host: address.clone(),
        drafts: Mutex::default(),
    });
    let mut last = stamp(&host.root);
    host.rebuild();
    let worker = host.clone();
    let loop_task = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(240)).await;
            let watcher = worker.clone();
            if let Ok(value) = tokio::task::spawn_blocking(move || {
                let now = stamp(&watcher.root);
                if last != now {
                    watcher.rebuild()
                }
                now
            })
            .await
            {
                last = value
            }
        }
    });
    let mut url = format!("http://{address}/");
    if edit {
        url += ".tora/edit";
        if let Some(file) = file {
            url += "?file=";
            url += &percent_encoding::utf8_percent_encode(
                &file.replace('\\', "/"),
                percent_encoding::NON_ALPHANUMERIC,
            )
            .to_string()
        }
    }
    if edit {
        if let Some(path) = std::env::var_os("TORA_EDITOR_READY_FILE") {
            use std::io::Write;
            let file = PathBuf::from(path);
            if !file.is_absolute() {
                return Err("Expected absolute editor readiness path".into());
            }
            fs::File::create_new(file)?.write_all(url.as_bytes())?;
        }
    }
    println!("{url}");
    let result = axum::serve(listener, Router::new().fallback(serve).with_state(host)).await;
    loop_task.abort();
    result?;
    Ok(())
}
