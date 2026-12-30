//! Offline API reference generation, with no execution of source modules.
macro_rules! re {
    ($s:literal) => {{
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($s).expect("reference regex"));
        &*RE
    }};
}
type Result<T> = std::result::Result<T, String>;
mod openapi;
mod page;
mod python;
mod typescript;

use page::{Page, MAX_BYTES};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
fn relative(raw: &str) -> Result<String> {
    let name = raw.replace('\\', "/");
    let name = name.trim_start_matches("./");
    if name.is_empty()
        || re!(r#"[:<>"?*\x00-\x1f]"#).is_match(name)
        || name.split('/').any(|p| {
            p.is_empty()
                || p.ends_with(['.', ' '])
                || re!(r"(?i)^(con|prn|aux|nul|com[0-9]|lpt[0-9])(\.|$)").is_match(p)
        })
    {
        return Err("Expected a project-relative path without .., devices or URLs".into());
    }
    Ok(name.into())
}
fn safe(name: &str) -> bool {
    name.split('/').all(|p| {
        re!(r"^[\p{L}\p{N}_-][\p{L}\p{N}._-]*$").is_match(p)
            && !p.ends_with('.')
            && !matches!(
                p,
                "__proto__"
                    | "constructor"
                    | "toString"
                    | "valueOf"
                    | "hasOwnProperty"
                    | "propertyIsEnumerable"
                    | "isPrototypeOf"
                    | "toLocaleString"
                    | "__defineGetter__"
                    | "__defineSetter__"
                    | "__lookupGetter__"
                    | "__lookupSetter__"
            )
    })
}
fn inspect(root: &Path, name: &str) -> Result<Option<fs::Metadata>> {
    let mut cur = root.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        cur.push(part);
        let info = match fs::symlink_metadata(&cur) {
            Ok(info) => info,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{name}: {e}")),
        };
        #[cfg(windows)]
        let reparse = {
            use std::os::windows::fs::MetadataExt;
            info.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let reparse = false;
        if reparse
            || info.file_type().is_symlink()
            || !fs::canonicalize(&cur)
                .map_err(|e| e.to_string())?
                .starts_with(root)
        {
            return Err(format!("Links are not allowed in API paths: {name}"));
        }
        if parts.peek().is_none() {
            if !info.is_file() {
                return Err(format!("Expected a regular file: {name}"));
            }
            return Ok(Some(info));
        }
        if !info.is_dir() {
            return Err(format!("Expected a directory: {name}"));
        }
    }
    Err("Invalid input path".into())
}
const INPUT_LIMIT: usize = 1024 * 1024;
const OUTPUT_LIMIT: usize = MAX_BYTES + 1024;
fn read(root: &Path, name: &str, limit: usize) -> Result<Option<String>> {
    let Some(info) = inspect(root, name)? else {
        return Ok(None);
    };
    let oversized = || format!("File exceeds {} KiB: {name}", limit / 1024);
    if info.len() > limit as u64 {
        return Err(oversized());
    }
    let source = fs::read_to_string(root.join(name)).map_err(|e| format!("{name}: {e}"))?;
    if source.len() > limit {
        return Err(oversized());
    }
    Ok(Some(
        source
            .strip_prefix('\u{feff}')
            .unwrap_or(&source)
            .replace("\r\n", "\n")
            .replace('\r', "\n"),
    ))
}
fn locale(root: &Path, out: &str) -> Result<String> {
    let invalid = "Expected --out docs/name.md or a page in translations/ or editions/";
    let m = re!(r"^(?:editions/[^/]+/)?(?:docs|translations/([^/]+))/(.+)\.md$")
        .captures(out)
        .ok_or(invalid)?;
    if !safe(out) || !safe(&m[2]) {
        return Err(invalid.into());
    }
    if let Some(lang) = m.get(1) {
        return Ok(lang.as_str().into());
    }
    let Some(settings) = read(root, "tora.yml", INPUT_LIMIT)? else {
        return Ok("und".into());
    };
    let value = serde_yaml_ng::from_str::<serde_json::Value>(&settings)
        .map_err(|e| format!("tora.yml: {e}"))?;
    Ok(value["locale"].as_str().unwrap_or("und").into())
}

// Persist in the destination directory. Retry Windows indexing conflicts
// only after revalidating the previous contents and all path components.
fn write(root: &Path, out: &str, previous: &Option<String>, next: &str) -> Result<()> {
    let target = root.join(out);
    let folder = target.parent().ok_or("Expected destination folder")?;
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    inspect(root, out)?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".tora-api-")
        .tempfile_in(folder)
        .map_err(|e| e.to_string())?;
    tmp.write_all(next.as_bytes()).map_err(|e| e.to_string())?;
    tmp.flush().map_err(|e| e.to_string())?;
    for n in 0..=5 {
        if &read(root, out, OUTPUT_LIMIT)? != previous {
            return Err("Output changed during generation".into());
        }
        let outcome = if previous.is_none() {
            tmp.persist_noclobber(&target)
        } else {
            tmp.persist(&target)
        };
        match outcome {
            Ok(_) => return Ok(()),
            Err(e)
                if cfg!(windows)
                    && n < 5
                    && matches!(e.error.raw_os_error(), Some(5 | 32 | 33)) =>
            {
                tmp = e.file;
                std::thread::sleep(Duration::from_millis(20 << n));
            }
            Err(e) => return Err(format!("Could not write {out}: {}", e.error)),
        }
    }
    Err("Could not save generated API document".into())
}

struct Paths {
    root: PathBuf,
    from: String,
    out: String,
    lang: String,
    ext: String,
}
impl Paths {
    fn new(project: &Path, from: &str, out: &str) -> Result<Self> {
        if from.is_empty() || out.is_empty() {
            return Err(
                "Usage: tora api [project] --from file --out docs/api.md [--check | --watch]"
                    .into(),
            );
        }
        let raw = project.to_string_lossy();
        if re!(r"(?i)^(?:[/\\]{2}|[a-z]+://)").is_match(&raw) {
            return Err("Expected a local project directory".into());
        }
        let root = fs::canonicalize(project).map_err(|e| format!("{}: {e}", project.display()))?;
        if !root.is_dir() {
            return Err("Expected a local project directory".into());
        }
        let (from, out) = (relative(from)?, relative(out)?);
        let lang = locale(&root, &out)?;
        let ext = Path::new(&from)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !re!(r"^(?:json|ya?ml|[cm]?[jt]s|[jt]sx|py)$").is_match(&ext) {
            return Err("Unsupported API file extension".into());
        }
        Ok(Self {
            root,
            from,
            out,
            lang,
            ext,
        })
    }
    fn input(&self) -> Result<String> {
        read(&self.root, &self.from, INPUT_LIMIT)?
            .ok_or_else(|| format!("No such input file: {}", self.from))
    }
    fn generate(&self, source: &str, check: bool) -> Result<String> {
        let Self {
            root,
            from,
            out,
            lang,
            ext,
        } = self;
        let mut page = Page::new(lang);
        let file = from.rsplit('/').next().ok_or("Invalid source")?;
        match ext.as_str() {
            "json" | "yaml" | "yml" => openapi::parse(&mut page, source, ext),
            "py" => python::parse(&mut page, source, file),
            _ => typescript::parse(&mut page, source, file),
        }
        .map_err(|e| format!("{from}: {e}"))?;
        let body = page.markdown()?;
        let mark = format!("---\n# Generated by tora api v1 {} ", digest(from));
        let next = format!("{mark}{}\n{body}", digest(&body));
        let previous = read(root, out, OUTPUT_LIMIT)?;
        if previous.as_deref() == Some(&next) {
            return Ok(format!("API up to date · {out}"));
        }
        if check {
            return Err(format!("API documentation missing or out of date: {out}"));
        }
        if let Some(old) = &previous {
            let valid = old
                .strip_prefix(&mark)
                .and_then(|tail| tail.split_once('\n'))
                .is_some_and(|(hash, body)| hash == digest(body));
            if !valid {
                return Err(format!(
                    "Refusing to overwrite a manual, modified or unrelated page: {out}"
                ));
            }
        }
        write(root, out, &previous, &next)?;
        Ok(format!("API generated · {out}"))
    }
}

/// Generate or verify a reference page. Verification never writes to disk.
pub fn generate(project: &Path, from: &str, out: &str, check: bool) -> Result<String> {
    let paths = Paths::new(project, from, out)?;
    paths.generate(&paths.input()?, check)
}
/// Watch the one named source, including atomic saves. Other file changes
/// never trigger generation. Invalid documents keep the last good output.
pub fn watch(project: &Path, from: &str, out: &str) -> Result<()> {
    watch_until(
        project,
        from,
        out,
        || false,
        |result| match result {
            Ok(s) => println!("Tora · {s}"),
            Err(s) => eprintln!("Tora · {s}"),
        },
    )
}
pub fn watch_until(
    project: &Path,
    from: &str,
    out: &str,
    stop: impl Fn() -> bool,
    mut report: impl FnMut(Result<String>),
) -> Result<()> {
    if stop() {
        return Ok(());
    }
    let mut paths = Paths::new(project, from, out)?;
    // Poll metadata on the selected source only. A changed or replaced file
    // is opened once after the debounce period and rechecked for links.
    let revision = |paths: &Paths| {
        inspect(&paths.root, &paths.from)
            .map(|entry| entry.map(|m| (m.modified().ok(), m.created().ok(), m.len())))
    };
    let mut previous = revision(&paths);
    if previous.as_ref().map_err(Clone::clone)?.is_none() {
        return Err(format!("No such input file: {from}"));
    }
    inspect(&paths.root, &paths.out)?;
    report(paths.input().and_then(|s| paths.generate(&s, false)));
    report(Ok(format!("Watching API source · {from}")));
    let mut deadline = None;
    while !stop() {
        std::thread::sleep(Duration::from_millis(70));
        if stop() {
            break;
        }
        let current = revision(&paths);
        if current != previous {
            previous = current;
            deadline = Some(Instant::now() + Duration::from_millis(140));
        } else if deadline.is_some_and(|t| Instant::now() >= t) {
            deadline = None;
            if stop() {
                break;
            }
            report(paths.input().and_then(|s| {
                paths.lang = locale(&paths.root, &paths.out)?;
                paths.generate(&s, false)
            }));
        }
    }
    Ok(())
}
