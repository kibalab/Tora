//! Editor requests used by desktop, loopback HTTP and the Studio worker.
//! Names are *project-relative* and slash-separated even on Windows.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fmt};
use tora_core::{config, safe_part};

mod archive;
mod comparison;
pub use archive::archive_dependencies;
mod memory;
mod projects;
mod settings;
#[cfg(test)]
mod settings_tests;
mod templates;
pub use memory::{preview_memory, request_memory, ValidateMemory};
pub use templates::{normalize_locale, starter, starter_for_import, templates};
/// Generated output belongs to the build job, not the source project.
pub const PROJECT_IGNORE: &[u8] = b"/dist/\n";
#[cfg(not(target_arch = "wasm32"))]
mod disk;
#[cfg(not(target_arch = "wasm32"))]
pub use disk::{create, preview_source, publish, request};
#[cfg(not(target_arch = "wasm32"))]
mod scaffold;
#[cfg(not(target_arch = "wasm32"))]
pub use scaffold::{run_create, CreateOptions};

#[derive(Debug)]
pub struct Error {
    pub status: u16,
    pub message: String,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        use std::io::ErrorKind;
        let status = match err.kind() {
            ErrorKind::AlreadyExists => 409,
            ErrorKind::NotFound => 404,
            ErrorKind::PermissionDenied => 403,
            _ => 422,
        };
        Self::new(status, err.to_string())
    }
}
impl From<String> for Error {
    fn from(message: String) -> Self {
        Self::new(422, message)
    }
}
impl Error {
    fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
    fn bad(message: impl Into<String>) -> Self {
        Self::new(400, message)
    }
    fn invalid_file() -> Self {
        Self::bad("문서 폴더 안의 Markdown 파일을 선택하세요.")
    }
    fn missing_folder() -> Self {
        Self::new(404, "폴더가 없습니다. 기존 문서 폴더를 선택하세요.")
    }
    fn stale(path: &str) -> Self {
        Self::new(
            409,
            if path == "tora.yml" {
                "tora.yml이 변경되었습니다. 프로젝트 목록을 다시 불러오세요."
            } else {
                "디스크에서 문서가 변경되었습니다. 초안을 복사한 뒤 다시 불러오세요."
            },
        )
    }
}

pub type Result<T> = std::result::Result<T, Error>;
pub type Validate<'a> = dyn Fn(&str) -> std::result::Result<(), String> + 'a;
pub type Files = BTreeMap<String, Vec<u8>>;
const MAX: usize = 1024 * 1024;
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}
fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or("")
}
fn text(data: &[u8]) -> Result<&str> {
    if !data.contains(&0) {
        if let Ok(s) = std::str::from_utf8(data) {
            return Ok(s);
        }
    }
    Err(Error::bad("UTF-8 문서만 열 수 있습니다."))
}
fn normalized(raw: &str) -> String {
    raw.strip_prefix('\u{feff}')
        .unwrap_or(raw)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Directory,
    File,
    Other,
}
struct Snapshot {
    raw: String,
    version: String,
    #[cfg(not(target_arch = "wasm32"))]
    permissions: Option<std::fs::Permissions>,
}
impl Snapshot {
    fn new(data: Option<&[u8]>) -> Result<Self> {
        let (raw, version) = match data {
            None => (String::new(), "absent".to_string()),
            Some(bytes) => {
                if bytes.len() > MAX {
                    return Err(Error::new(
                        413,
                        "웹 편집기는 1 MiB 이하의 문서를 열 수 있습니다.",
                    ));
                }
                (text(bytes)?.to_owned(), digest(bytes))
            }
        };
        Ok(Self {
            raw,
            version,
            #[cfg(not(target_arch = "wasm32"))]
            permissions: None,
        })
    }
}

// One implementation of all editor rules, with two transaction mechanisms.
// Snapshot, compare and exclusive publish happen within the store.
trait Store: Sized {
    fn title(&self) -> &str;
    fn kind(&self, path: &str) -> Result<Option<Kind>>;
    fn entries(&self, path: &str) -> Result<Vec<String>>;
    fn snapshot(&self, path: &str) -> Result<Snapshot>;
    // Fingerprint binary resources without relaxing the text editor limit.
    fn resource_digest(&self, path: &str) -> Option<String>;
    fn save(&mut self, path: &str, expected: &Snapshot, bytes: &[u8]) -> Result<()>;
    fn add_page(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.save(path, &Snapshot::new(None)?, bytes)
    }
    fn validate(&self, proposed: &str) -> std::result::Result<(), String>;
    fn publish(
        &mut self,
        path: &str,
        files: &Files,
        register: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()>;
    fn inside_output(&self, _path: &str) -> bool {
        false
    }
    fn contains_output(&self, _path: &str) -> bool {
        false
    }
    fn config(&self, folder: &str) -> Result<Value> {
        Ok(config(&self.snapshot(&join(folder, "tora.yml"))?.raw)?)
    }
    fn basename<'a>(&'a self, folder: &'a str) -> &'a str {
        if folder.is_empty() {
            self.title()
        } else {
            name(folder)
        }
    }
}

fn device_name(part: &str) -> bool {
    let head = part
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(head.as_str(), "con" | "prn" | "aux" | "nul")
        || (head.len() == 4
            && (head.starts_with("com") || head.starts_with("lpt"))
            && head.as_bytes()[3].is_ascii_digit())
}
fn valid_part(part: &str) -> bool {
    part.trim() == part && safe_part(&part.replace(' ', "-"), false) && !device_name(part)
}
fn markdown(path: &str, mdx: bool) -> bool {
    path.ends_with(".md") || mdx && path.ends_with(".mdx")
}
fn folders(c: &Value) -> Vec<String> {
    let mut dirs = Vec::new();
    for ed in c["editions"].as_object().into_iter().flat_map(|o| o.keys()) {
        for lang in c["locales"].as_object().into_iter().flat_map(|o| o.keys()) {
            let folder = if lang == &c["locale"] {
                "docs".to_owned()
            } else {
                format!("translations/{lang}")
            };
            dirs.push(if ed == &c["edition"] {
                folder
            } else {
                format!("editions/{ed}/{folder}")
            });
        }
    }
    dirs
}

fn locate(store: &impl Store, folder: &str, file: &str, mdx: bool, create: bool) -> Result<String> {
    if !markdown(file, mdx)
        || !file.split('/').all(valid_part)
        || !folders(&store.config(folder)?)
            .iter()
            .any(|dir| file.starts_with(&format!("{dir}/")))
    {
        return Err(Error::invalid_file());
    }
    if create && !safe_part(file, true) {
        return Err(Error::bad(
            "새 파일 경로에는 공백 대신 하이픈을 사용하세요.",
        ));
    }
    let mut current = folder.to_string();
    let mut parts = file.split('/').peekable();
    while let Some(part) = parts.next() {
        current = join(&current, part);
        let entry = store.kind(&current)?;
        if entry == Some(Kind::Other) {
            return Err(Error::invalid_file());
        }
        if parts.peek().is_some() {
            if entry != Some(Kind::Directory) {
                return Err(Error::missing_folder());
            }
        } else {
            match (create, entry) {
                (true, Some(_)) => {
                    return Err(Error::new(409, "같은 이름의 파일이 이미 있습니다."))
                }
                (false, None) => return Err(Error::new(404, "파일을 찾을 수 없습니다.")),
                (false, Some(Kind::File)) | (true, None) => {}
                _ => return Err(Error::invalid_file()),
            }
        }
    }
    Ok(current)
}

fn list_files(store: &impl Store, folder: &str, mdx: bool) -> Result<Value> {
    let files = files_in(store, folder, mdx, folders(&store.config(folder)?))?;
    Ok(json!({"project":store.basename(folder),"files":files}))
}
fn files_in(
    store: &impl Store,
    folder: &str,
    mdx: bool,
    mut stack: Vec<String>,
) -> Result<Vec<String>> {
    let mut files = vec![];
    while let Some(dir) = stack.pop() {
        let base = join(folder, &dir);
        if store.kind(&base)? != Some(Kind::Directory) {
            continue;
        }
        for part in store.entries(&base)? {
            if !valid_part(&part) {
                continue;
            }
            let file = join(&dir, &part);
            match store.kind(&join(folder, &file))? {
                Some(Kind::Directory) => stack.push(file),
                Some(Kind::File) if markdown(&part, mdx) => files.push(file),
                _ => {}
            }
        }
    }
    files.sort();
    Ok(files)
}
fn require_text(input: &Value) -> Result<&str> {
    input["text"]
        .as_str()
        .filter(|s| !s.contains('\0') && s.len() <= MAX)
        .ok_or_else(|| Error::bad("문서 크기나 형식이 올바르지 않습니다."))
}
fn save(
    store: &mut impl Store,
    folder: &str,
    mdx: bool,
    file: &str,
    input: &Value,
    create: bool,
) -> Result<Value> {
    let text = require_text(input)?;
    let path = locate(store, folder, file, mdx, create)?;
    let old = if create {
        Snapshot::new(None)?
    } else {
        store.snapshot(&path)?
    };
    if !create && (old.version == "absent" || input["version"] != old.version) {
        return Err(Error::stale(&path));
    }
    let mut next = text.replace("\r\n", "\n").replace('\r', "\n");
    if old.raw.contains("\r\n") {
        next = next.replace('\n', "\r\n");
    }
    if old.raw.starts_with('\u{feff}') {
        next.insert(0, '\u{feff}');
    }
    if next.len() > MAX {
        return Err(Error::new(413, "저장할 문서가 1 MiB를 넘습니다."));
    }
    store.save(&path, &old, next.as_bytes())?;
    Ok(json!({"file":file,"version":digest(next.as_bytes())}))
}

fn preview(store: &impl Store, mdx: bool, input: &Value) -> Result<(String, String)> {
    let folder = projects::folder(store, input)?;
    require_text(input)?;
    let file = input["file"].as_str().ok_or_else(Error::invalid_file)?;
    locate(store, &folder, file, mdx, false)?;
    Ok((folder, file.to_owned()))
}
fn execute(store: &mut impl Store, mdx: bool, input: &Value) -> Result<Value> {
    let action = input["action"]
        .as_str()
        .ok_or_else(|| Error::bad("잘못된 요청입니다."))?;
    if action == "projects" {
        return projects::list(store, mdx, input["discover"] != false);
    }
    if action == "project" {
        return projects::change(store, mdx, input);
    }
    let folder = projects::folder(store, input)?;
    let file = input["file"].as_str().unwrap_or("");
    match action {
        "translations" | "compare" | "review" | "translate" | "locale-add" => {
            comparison::handle(store, &folder, mdx, input)
        }
        "list" => list_files(store, &folder, mdx),
        "read" => {
            let path = locate(store, &folder, file, mdx, false)?;
            let snap = store.snapshot(&path)?;
            if snap.version == "absent" {
                return Err(Error::new(404, "파일을 찾을 수 없습니다."));
            }
            Ok(json!({"file":file,"text":normalized(&snap.raw),"version":snap.version}))
        }
        "save" | "create" => save(store, &folder, mdx, file, input, action == "create"),
        _ => Err(Error::bad("알 수 없는 작업입니다.")),
    }
}
