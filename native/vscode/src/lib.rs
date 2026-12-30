//! The VS Code host only supplies snapshots and invokes the trusted local
//! executable. All language decisions happen in this filesystem-free library.
use regex::Regex;
use serde_json::{json, Value as V};
use std::{cell::RefCell, sync::LazyLock};
use tora_core::safe_part;
mod complete;
mod parse;
#[cfg(test)]
mod tests;

const FIELDS: [(&str, &str); 13] = [
    ("title", "문서 제목"),
    ("description", "첫 문단에 표시할 요약"),
    ("id", "페이지 식별자"),
    ("slug", "출력 경로"),
    ("group", "탐색 메뉴의 그룹"),
    ("order", "그룹 안의 순서"),
    ("aliases", "검색 별칭"),
    ("symbols", "검색할 기호 목록"),
    ("help", "도움말 키와 섹션"),
    ("tutorial", "단계별 안내"),
    ("apiDemo", "API 요청 예제"),
    ("sidebar", "페이지 탐색 메뉴 표시"),
    ("toc", "페이지 섹션 목차 표시"),
];
const DIRECTIVES: [(&str, &str); 9] = [
    ("choice", "선택한 값에 따라 내용을 바꿉니다"),
    ("directory", "문서 링크와 설명을 목록으로 표시합니다"),
    ("commands", "명령어 표"),
    ("settings", "설정 표"),
    ("snippet", "파일의 코드를 표시합니다"),
    ("diagram", "공유 다이어그램을 표시합니다"),
    ("install", "설치 명령"),
    ("artifacts", "다운로드 목록"),
    ("openapi", "OpenAPI 참조"),
];
static ASSET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.(png|jpg|jpeg|gif|webp|svg|avif|ico|pdf|mp4|webm|txt|zip)$").unwrap()
});
fn snippet_source(path: &str, req: &V) -> bool {
    path.split('/').any(|p| p == "snippets")
        && tora_core::snippet_language(path, &req["languages"]).is_some()
}
static SOURCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(yml|yaml|json)$").unwrap());
fn s(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn array(v: &V) -> &[V] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn map(v: &V) -> impl Iterator<Item = (&str, &V)> {
    v.as_object()
        .into_iter()
        .flat_map(|m| m.iter().map(|(k, v)| (k.as_str(), v)))
}

fn decode(raw: &str) -> Option<String> {
    for (at, _) in raw.match_indices('%') {
        if !raw
            .as_bytes()
            .get(at + 1..at + 3)?
            .iter()
            .all(u8::is_ascii_hexdigit)
        {
            return None;
        }
    }
    Some(
        percent_encoding::percent_decode_str(raw)
            .decode_utf8()
            .ok()?
            .into_owned(),
    )
}

fn destination(source: &str, raw: &str) -> Option<(String, String)> {
    let (target, anchor) = raw.split_once('#').unwrap_or((raw, ""));
    let path = decode(target.split('?').next()?)?;
    let anchor = decode(anchor)?;
    if path.is_empty() {
        return Some((source.into(), anchor));
    }
    if path.contains(['\\', ':', '\0']) || path.starts_with('/') {
        return None;
    }
    let mut parts: Vec<_> = source.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some((parts.join("/"), anchor))
}

fn issue(page: &V, link: &V, index: &V) -> Option<String> {
    let href = s(&link["href"]);
    let directive = s(&link["directive"]);
    if href.is_empty() {
        return Some("파일 경로나 주소가 필요합니다.".into());
    }
    if ["http:", "https:", "mailto:", "tel:", "//"]
        .iter()
        .any(|prefix| href.to_ascii_lowercase().starts_with(prefix))
    {
        return (link["image"] == true || !directive.is_empty())
            .then(|| "문서 폴더 안의 파일을 사용하세요.".into());
    }
    if directive == "snippet" && href.starts_with('@') {
        // Named source folders are outside the per-language editor index.
        // The compiler verifies existence and line/region bounds.
        let valid = href[1..].split_once('/').is_some_and(|(alias, path)| {
            safe_part(path, true)
                && tora_core::snippet_language(path, &index["languages"]).is_some()
                && if alias == "shared" {
                    path.starts_with("snippets/")
                } else {
                    index["snippetRoots"].get(alias).is_some()
                }
        });
        return (!valid)
            .then(|| format!("스니펫 경로와 확장자, 소스 폴더 이름을 확인하세요. {href}"));
    }
    if let Some(shared) = href.strip_prefix("@shared/") {
        // The project-wide folder is not part of the per-language snapshot.
        let valid = decode(shared.split(['?', '#']).next()?).is_some_and(|path| {
            safe_part(&path, true)
                && match directive {
                    "diagram" => path.ends_with(".mmd"),
                    "" => ASSET.is_match(&path),
                    _ => SOURCE.is_match(&path),
                }
        });
        return (!valid).then(|| format!("공유 파일의 경로와 확장자를 확인하세요. {href}"));
    }
    let Some((file, anchor)) = destination(s(&page["file"]), href) else {
        return Some(format!(
            "문서 폴더 밖의 경로이거나 잘못된 주소입니다. {href}"
        ));
    };
    let partial = index["partial"] == true;
    if !directive.is_empty() {
        if !safe_part(href.strip_prefix("./").unwrap_or(href), true) {
            return Some("하위 폴더의 파일 경로를 입력하세요.".into());
        }
        if directive == "snippet" {
            if !snippet_source(&file, index) {
                return Some("snippets 폴더의 지원되는 코드 파일을 지정하세요.".into());
            }
        } else if directive == "diagram" {
            if !file.ends_with(".mmd") {
                return Some("다이어그램에 .mmd 파일이 필요합니다.".into());
            }
        } else if !SOURCE.is_match(&file) {
            return Some("YAML 또는 JSON 파일을 지정하세요.".into());
        }
    } else if link["image"] != true && index["pages"].get(&file).is_some() {
        let dest = &index["pages"][&file];
        return (!anchor.is_empty() && !dest.is_null() && dest["anchors"].get(&anchor).is_none())
            .then(|| format!("문서에 없는 섹션입니다. #{anchor}"));
    } else if !(ASSET.is_match(&file)
        || partial && (file.ends_with(".md") || file.ends_with(".mdx")))
    {
        return Some(format!("연결할 수 없는 페이지 또는 파일입니다. {href}"));
    }
    (!partial && index["files"].get(&file).is_none())
        .then(|| format!("파일을 찾을 수 없습니다. {file}"))
}

// Each language and edition gets its own link namespace, but shares
// configuration and an executable with the containing Tora project.
fn locate(path: &str) -> V {
    if path.contains('\\')
        || path
            .split('/')
            .any(|p| p.is_empty() || p.starts_with('.') || p == "node_modules")
    {
        return V::Null;
    }
    if path.rsplit('/').next() == Some("tora.yml") {
        let root = path[..path.len() - 8].trim_end_matches('/');
        return json!({"root":root,"folder":if root.is_empty(){"docs".into()}else{format!("{root}/docs")}});
    }
    static ARTICLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^((?:[^/]+/)*?)(?:editions/[^/]+/)?(?:docs|translations/[^/]+)/(.+\.mdx?)$")
            .unwrap()
    });
    let Some(m) = ARTICLE.captures(path) else {
        return V::Null;
    };
    let file = &m[2];
    json!({"root":m[1].trim_end_matches('/'),"folder":path[..path.len()-file.len()-1],"file":file})
}

// Validate the CLI's one-shot readiness message before opening a browser.
// The query is discarded, and the host reattaches only the active filename.
fn address(message: &str) -> V {
    static READY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^http://127\.0\.0\.1:(\d{1,5})/\.tora/edit(?:\?file=[a-zA-Z0-9_.%~/-]+)?$")
            .unwrap()
    });
    let Some(m) = READY.captures(message.trim()) else {
        return V::Null;
    };
    match m[1].parse::<u16>() {
        Ok(port) if port > 0 => json!(format!("http://127.0.0.1:{port}/.tora/edit")),
        _ => V::Null,
    }
}
fn dispatch(req: &V) -> V {
    match s(&req["action"]) {
        "locate" => locate(s(&req["path"])),
        "address" => address(s(&req["message"])),
        "config" => parse::axes(s(&req["text"])),
        "parse" => parse::page(
            s(&req["file"]),
            s(&req["text"]),
            &req["axes"],
            &req["components"],
        ),
        "complete" => complete::suggest(req),
        "diagnose" => {
            let page = &req["page"];
            let mut issues = array(&page["issues"]).to_vec();
            for link in array(&page["links"]) {
                if let Some(message) = issue(page, link, req) {
                    issues.push(json!({"message":message,"line":link["line"],"href":link["href"]}));
                }
                if issues.len() >= 100 {
                    break;
                }
            }
            V::Array(issues)
        }
        _ => json!({"error":"Unknown language operation"}),
    }
}

thread_local! {static BUFFER:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}
#[no_mangle]
pub extern "C" fn tora_input(length: usize) -> *mut u8 {
    if !(2..=32 * 1024 * 1024).contains(&length) {
        return std::ptr::null_mut();
    }
    BUFFER.with_borrow_mut(|bytes| {
        bytes.resize(length, 0);
        bytes.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn tora_run() -> *const u8 {
    BUFFER.with_borrow_mut(|bytes| {
        let output = serde_json::from_slice::<V>(bytes).map_or_else(
            |_| json!({"error":"Invalid language request"}),
            |data| dispatch(&data),
        );
        *bytes = serde_json::to_vec(&output).unwrap();
        bytes.as_ptr()
    })
}
#[no_mangle]
pub extern "C" fn tora_length() -> usize {
    BUFFER.with_borrow(Vec::len)
}
