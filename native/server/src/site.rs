use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderValue, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use cap_std::{ambient_authority, fs::Dir};
use percent_encoding::percent_decode_str;
use serde_json::json;
use tokio_util::io::ReaderStream;

use crate::{cli::Options, Result};

const READER_POLICY: &str = "default-src 'none'; img-src 'self' data:; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; font-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";
const STUDIO_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; worker-src 'self'; connect-src 'self'; frame-src 'self' blob:; base-uri 'self'; object-src 'none'; frame-ancestors 'none'; form-action 'none'";

// Only the editor worker instantiates the Rust compiler. The document and
// embedded previews retain their original script execution restrictions.
const WORKER_POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";

pub struct Site {
    docs: Dir,
    legacy_pages: HashSet<String>,
    studio: Option<Dir>,
    downloads: Option<Dir>,
    revision: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Area {
    Docs,
    Studio,
    Downloads,
}

fn mount(folder: &Path) -> Result<Dir> {
    let dir = Dir::open_ambient_dir(folder, ambient_authority())
        .map_err(|e| format!("Cannot open {} ({e})", folder.display()))?;
    if ["tora.yml", "docs/index.md", "docs/index.mdx"]
        .iter()
        .any(|name| dir.symlink_metadata(name).is_ok())
    {
        return Err(format!(
            "{} contains Tora source. Build it first and serve its output directory.",
            folder.display()
        )
        .into());
    }
    if !fs::symlink_metadata(folder)?.is_dir() || !has_index(&dir) {
        return Err(format!(
            "Expected a directory with index.html at {}",
            folder.display()
        )
        .into());
    }
    Ok(dir)
}

fn has_index(dir: &Dir) -> bool {
    dir.symlink_metadata("index.html")
        .is_ok_and(|m| m.is_file())
}

impl Site {
    pub fn open(options: &Options) -> Result<Self> {
        let docs = mount(&options.root)?;
        // Only the official website contains this private, generated list.
        // Normal wikis, even ones with a /docs/ folder, keep their own routing.
        let legacy_pages = if docs
            .symlink_metadata(".tora-site")
            .is_ok_and(|m| m.is_file())
        {
            docs.read_to_string(".tora-site")?
                .lines()
                .map(String::from)
                .collect()
        } else {
            HashSet::new()
        };
        Ok(Self {
            docs,
            legacy_pages,
            studio: options.studio.as_deref().map(mount).transpose()?,
            downloads: options.downloads.as_deref().map(mount).transpose()?,
            revision: options.revision.clone(),
        })
    }

    fn health(&self, head: bool) -> Response {
        let ready = has_index(&self.docs)
            && (self.legacy_pages.is_empty()
                || self
                    .docs
                    .symlink_metadata("docs/index.html")
                    .is_ok_and(|m| m.is_file()))
            && self.studio.as_ref().is_none_or(has_index)
            && self.downloads.as_ref().is_none_or(has_index);
        let bytes = json!({"service":"tora","revision":self.revision}).to_string();
        let status = if ready {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        };
        let size = bytes.len();
        let mut response = (
            status,
            if head {
                Body::empty()
            } else {
                Body::from(bytes)
            },
        )
            .into_response();
        let h = response.headers_mut();
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        h.insert(header::CONTENT_LENGTH, size.into());
        h.insert("x-robots-tag", HeaderValue::from_static("noindex"));
        response
    }

    fn handle(&self, uri: &Uri, head: bool) -> Option<Response> {
        let raw = uri.path();
        if raw == "/health" {
            return Some(self.health(head));
        }
        let path = decode_path(raw)?;
        let first = path.split('/').next()?;
        let (dir, area, relative) = match (first, &self.studio, &self.downloads) {
            ("studio", Some(dir), _) => (
                dir,
                Area::Studio,
                path.strip_prefix(first)?.trim_start_matches('/'),
            ),
            ("downloads", _, Some(dir)) => (
                dir,
                Area::Downloads,
                path.strip_prefix(first)?.trim_start_matches('/'),
            ),
            _ => (&self.docs, Area::Docs, path.as_str()),
        };
        if area == Area::Downloads && !allowed_download(relative) {
            return None;
        }
        if area == Area::Docs && !self.legacy_pages.is_empty() {
            let slug = relative.strip_suffix("/index.html").unwrap_or(relative);
            if self.legacy_pages.contains(slug) {
                // These slugs are generated from the official guide. Match
                // decoded requests but never echo an encoded path as a host.
                return redirect(format!("/docs/{slug}/"), uri);
            }
        }

        let mut file = PathBuf::from(relative);
        let directory = file.as_os_str().is_empty() || is_directory(dir, &file)?;
        if directory {
            file.push("index.html");
            if !dir.symlink_metadata(&file).ok()?.is_file() {
                return None;
            }
            if !raw.ends_with('/') {
                return redirect(format!("{raw}/"), uri);
            }
        } else if raw.ends_with('/') {
            return None;
        }
        let kind = if area == Area::Studio && relative == "studio.wasm" {
            "application/wasm"
        } else {
            content_type(file.extension()?.to_str()?)?
        };
        let source = dir.open(&file).ok()?;
        let meta = source.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        let body = if head {
            Body::empty()
        } else {
            let file = tokio::fs::File::from_std(source.into_std());
            Body::from_stream(ReaderStream::with_capacity(file, 32 * 1024))
        };
        let mut result = Response::new(body);
        let h = result.headers_mut();
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
        h.insert(header::CONTENT_LENGTH, meta.len().into());
        if area == Area::Studio {
            h.insert(
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static(if relative == "studio-worker.js" {
                    WORKER_POLICY
                } else {
                    STUDIO_POLICY
                }),
            );
        }
        if area == Area::Downloads && kind == "application/zip" {
            h.insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment"),
            );
        }
        if matches!(
            file.file_name()?.to_str()?.to_ascii_lowercase().as_str(),
            "pages.json" | "help-map.json"
        ) {
            h.insert("x-robots-tag", HeaderValue::from_static("noindex"));
        }
        if immutable_asset(&file) {
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
        }
        Some(result)
    }
}

fn redirect(mut target: String, uri: &Uri) -> Option<Response> {
    if let Some(query) = uri.query() {
        target.push('?');
        target.push_str(query);
    }
    let mut result = StatusCode::PERMANENT_REDIRECT.into_response();
    result
        .headers_mut()
        .insert(header::LOCATION, HeaderValue::from_str(&target).ok()?);
    Some(result)
}

// Validate each component before interpreting it as a platform file path.
// The directory capability also confines opens if a path changes during lookup.
fn decode_path(raw: &str) -> Option<String> {
    let raw = raw.strip_prefix('/')?;
    if raw.is_empty() {
        return Some(String::new());
    }
    let raw = raw.strip_suffix('/').unwrap_or(raw);
    if raw.len() > 8192 {
        return None;
    }
    let mut names = Vec::new();
    for component in raw.split('/') {
        for (index, byte) in component.bytes().enumerate() {
            if byte == b'%'
                && !component
                    .as_bytes()
                    .get(index + 1..index + 3)
                    .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
            {
                return None;
            }
        }
        let part = percent_decode_str(component).decode_utf8().ok()?;
        if part.is_empty()
            || part.starts_with('.')
            || part.ends_with(['.', ' '])
            || part.contains(['\\', '/', ':'])
            || part.chars().any(char::is_control)
            || names.len() == 128
        {
            return None;
        }
        names.push(part);
    }
    Some(names.join("/"))
}

fn is_directory(dir: &Dir, relative: &Path) -> Option<bool> {
    let mut path = PathBuf::new();
    for segment in relative {
        path.push(segment);
        let entry = dir.symlink_metadata(&path).ok()?;
        if !entry.is_dir() {
            return (entry.is_file() && path == relative).then_some(false);
        }
    }
    Some(true)
}

fn allowed_download(path: &str) -> bool {
    matches!(path, "" | "index.html" | "downloads.js" | "SHA256SUMS.txt")
        || (!path.contains('/') && path.ends_with(".zip"))
}

pub fn content_type(extension: &str) -> Option<&'static str> {
    Some(match extension.to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "avif" => "image/avif",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "xml" => "application/xml; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => return None,
    })
}

fn immutable_asset(path: &Path) -> bool {
    if !path.parent().is_some_and(|dir| dir.ends_with("assets"))
        || !matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("css" | "js")
        )
    {
        return false;
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.rsplit_once('-'))
        .is_some_and(|(name, hash)| {
            !name.is_empty()
                && hash.len() == 12
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
}

pub async fn serve(State(site): State<Arc<Site>>, method: Method, uri: Uri) -> Response {
    let mut response = if method != Method::GET && method != Method::HEAD {
        (
            StatusCode::METHOD_NOT_ALLOWED,
            [(header::ALLOW, "GET, HEAD")],
        )
            .into_response()
    } else {
        // Resolve files off the async core. Large archives stream with backpressure.
        match tokio::task::spawn_blocking(move || site.handle(&uri, method == Method::HEAD)).await {
            Ok(Some(response)) => response,
            Ok(None) => (StatusCode::NOT_FOUND, "Page not found").into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    };
    let h = response.headers_mut();
    h.entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static(READER_POLICY));
    h.entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-cache"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}
