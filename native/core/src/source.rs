use crate::{join, Result};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
pub type Files = BTreeMap<String, Vec<u8>>;

// Every compiler input uses a slash-separated, project-relative name on
// both the local disk and the private in-browser workspace.
pub fn valid(name: &str) -> bool {
    !name.contains(['\\', ':', '\0'])
        && name
            .split('/')
            .all(|x| !matches!(x, "" | "." | "..") && !x.ends_with([' ', '.']))
}
pub fn resolve(dir: &str, raw: &str) -> Result<String> {
    if raw.contains(['\\', ':', '\0']) || raw.starts_with('/') {
        return Err(format!("invalid local path {raw}"));
    }
    let mut path: Vec<_> = dir.split('/').filter(|x| !x.is_empty()).collect();
    for part in raw.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                path.pop()
                    .ok_or_else(|| format!("path outside project {raw}"))?;
            }
            _ => path.push(part),
        }
    }
    let name = path.join("/");
    if !valid(&name) {
        return Err(format!("invalid local path {raw}"));
    }
    Ok(name)
}
pub trait Source {
    fn read(&self, name: &str) -> Result<Vec<u8>>;
    fn read_limit(&self, name: &str, limit: usize) -> Result<Vec<u8>> {
        let bytes = self.read(name)?;
        if bytes.len() > limit {
            return Err(format!(
                "{name}: expected a file up to {} KiB",
                limit / 1024
            ));
        }
        Ok(bytes)
    }
    fn checksum(&self, name: &str) -> Result<(u64, String)> {
        let bytes = self.read(name)?;
        Ok((bytes.len() as u64, format!("{:x}", Sha256::digest(&bytes))))
    }
    fn exists(&self, name: &str) -> bool;
    fn documents(&self, folder: &str) -> Result<Vec<String>>;
    fn text(&self, name: &str) -> Result<String> {
        String::from_utf8(self.read(name)?).map_err(|_| format!("{name} expected UTF-8"))
    }
    fn settings(&self, prefix: &str) -> Result<serde_json::Value> {
        let file = join(prefix, "tora.yml");
        crate::config(&if self.exists(&file) {
            self.text(&file)?
        } else {
            String::new()
        })
    }
}
fn document(name: &str) -> bool {
    (name.ends_with(".md") || name.ends_with(".mdx"))
        && !name.split('/').any(|part| part.starts_with('.'))
}
impl Source for Files {
    fn read(&self, name: &str) -> Result<Vec<u8>> {
        if !valid(name) {
            return Err(format!("invalid file {name}"));
        }
        self.get(name)
            .cloned()
            .ok_or_else(|| format!("missing file {name}"))
    }
    fn exists(&self, name: &str) -> bool {
        valid(name) && self.contains_key(name)
    }
    fn documents(&self, folder: &str) -> Result<Vec<String>> {
        let prefix = format!("{folder}/");
        Ok(self
            .keys()
            .filter(|key| key.starts_with(&prefix) && valid(key) && document(key))
            .cloned()
            .collect())
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod disk {
    use super::*;
    use std::{
        fs,
        path::{Path, PathBuf},
    };
    #[derive(Debug)]
    pub struct Disk(PathBuf);
    impl Disk {
        pub fn new(root: &Path) -> Result<Self> {
            let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
            if !root.is_dir() {
                return Err(format!("expected folder {}", root.display()));
            }
            Ok(Self(root))
        }
        pub fn root(&self) -> &Path {
            &self.0
        }
        /// Track dependencies without re-reading the content on each tick.
        /// The native editor watches its Markdown separately to detect conflicts.
        pub fn change_stamp(&self, include_pages: bool) -> u64 {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut pending = Vec::new();
            let mut roots = vec![String::new()];
            if let Ok(settings) = self.settings("") {
                for child in crate::array(&settings["projects"]) {
                    if let Some(name) = child["path"]
                        .as_str()
                        .filter(|name| self.file(name).is_ok())
                    {
                        roots.push(name.to_owned());
                    }
                }
            }
            for dir in roots {
                let mut names = vec![
                    "tora.yml",
                    "docs",
                    "translations",
                    "editions",
                    "components",
                    "shared",
                ];
                let settings = self.settings(&dir).unwrap_or_default();
                if let Some(paths) = settings["snippetRoots"].as_object() {
                    names.extend(
                        paths
                            .values()
                            .filter_map(serde_json::Value::as_str)
                            .filter(|name| valid(name)),
                    );
                }
                for name in names {
                    if let Ok(local) = self.file(&join(&dir, name)) {
                        pending.push(local)
                    }
                }
            }
            let mut seen = std::collections::BTreeSet::new();
            let mut files = std::collections::BTreeMap::new();
            while let Some(path) = pending.pop() {
                let Ok(m) = fs::symlink_metadata(&path) else {
                    continue;
                };
                if link(&m) {
                    continue;
                }
                if m.is_dir() {
                    if !seen.insert(path.clone()) {
                        continue;
                    }
                    if let Ok(list) = fs::read_dir(path) {
                        for entry in list.flatten() {
                            let name = entry.file_name();
                            if !name.to_string_lossy().starts_with('.') && name != "node_modules" {
                                pending.push(entry.path())
                            }
                        }
                    }
                } else if include_pages
                    || !matches!(
                        path.extension().and_then(|x| x.to_str()),
                        Some("md" | "mdx")
                    )
                {
                    files.insert(path, (m.modified().ok(), m.len()));
                }
            }
            let mut digest = DefaultHasher::new();
            files.hash(&mut digest);
            digest.finish()
        }
        fn file(&self, name: &str) -> Result<PathBuf> {
            if !valid(name) {
                return Err(format!("invalid file {name}"));
            }
            let mut path = self.0.clone();
            for part in name.split('/') {
                path.push(part);
                let info = fs::symlink_metadata(&path).map_err(|e| format!("{name}: {e}"))?;
                if link(&info) {
                    return Err(format!("expected a local file or folder {name}"));
                }
            }
            Ok(path)
        }
    }
    #[cfg(windows)]
    fn link(meta: &fs::Metadata) -> bool {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    fn link(meta: &fs::Metadata) -> bool {
        meta.is_symlink()
    }
    impl Source for Disk {
        fn read_limit(&self, name: &str, limit: usize) -> Result<Vec<u8>> {
            use std::io::Read;
            let path = self.file(name)?;
            if !path.is_file() {
                return Err(format!("expected a local file {name}"));
            }
            let file = fs::File::open(path).map_err(|e| format!("{name}: {e}"))?;
            let mut data = Vec::new();
            file.take((limit as u64).saturating_add(1))
                .read_to_end(&mut data)
                .map_err(|e| format!("{name}: {e}"))?;
            if data.len() > limit {
                return Err(format!(
                    "{name}: expected a file up to {} KiB",
                    limit / 1024
                ));
            }
            Ok(data)
        }
        fn checksum(&self, name: &str) -> Result<(u64, String)> {
            use std::io::Read;
            let path = self.file(name)?;
            if !path.is_file() {
                return Err(format!("expected a local file {name}"));
            }
            let mut file = fs::File::open(path).map_err(|e| format!("{name}: {e}"))?;
            let mut digest = Sha256::new();
            let mut buffer = vec![0u8; 64 * 1024];
            let mut size = 0;
            loop {
                let count = file.read(&mut buffer).map_err(|e| format!("{name}: {e}"))?;
                if count == 0 {
                    break;
                }
                size += count as u64;
                digest.update(&buffer[..count]);
            }
            Ok((size, format!("{:x}", digest.finalize())))
        }
        fn read(&self, name: &str) -> Result<Vec<u8>> {
            let file = self.file(name)?;
            if !file.is_file() {
                return Err(format!("expected a local file {name}"));
            }
            fs::read(file).map_err(|e| format!("{name}: {e}"))
        }
        fn exists(&self, name: &str) -> bool {
            valid(name) && fs::symlink_metadata(self.0.join(name)).is_ok()
        }
        fn documents(&self, folder: &str) -> Result<Vec<String>> {
            if !self.exists(folder) {
                return Ok(vec![]);
            }
            let mut files = vec![];
            let mut pending = vec![folder.to_string()];
            while let Some(name) = pending.pop() {
                let entries =
                    fs::read_dir(self.file(&name)?).map_err(|e| format!("{name}: {e}"))?;
                for entry in entries {
                    let entry = entry.map_err(|e| e.to_string())?;
                    let base = entry
                        .file_name()
                        .into_string()
                        .map_err(|_| "UTF-8 filenames required")?;
                    if base.starts_with('.') {
                        continue;
                    }
                    let path = join(&name, &base);
                    let meta = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
                    if link(&meta) {
                        return Err(format!("expected a local file or folder {path}"));
                    }
                    if meta.is_dir() {
                        pending.push(path)
                    } else if document(&path) {
                        files.push(path)
                    }
                }
            }
            files.sort();
            Ok(files)
        }
    }
    fn move_dir(from: &Path, to: &Path) -> std::io::Result<()> {
        for retry in 0..=5 {
            match fs::rename(from, to) {
                Err(e)
                    if cfg!(windows)
                        && retry < 5
                        && matches!(e.raw_os_error(), Some(5 | 32 | 33))
                        && !to.exists() =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(20 << retry))
                }
                result => return result,
            }
        }
        unreachable!()
    }
    fn can_replace(dest: &Path) -> std::io::Result<()> {
        let m = match fs::symlink_metadata(dest) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        if link(&m)
            || !m.is_dir()
            || (fs::read_dir(dest)?.next().is_some()
                && fs::read(dest.join(".tora-output")).as_deref().ok() != Some(b"Tora v1\n"))
        {
            return Err(std::io::Error::other(format!(
                "Refusing to replace unmarked directory {}",
                dest.display()
            )));
        }
        Ok(())
    }
    /// Stage on the same volume, retaining the old site if publication fails.
    pub fn publish(dest: &Path, roots: &[PathBuf], files: &Files) -> Result<()> {
        let go = || -> std::io::Result<()> {
            let dest = std::path::absolute(dest)?;
            let base = dest
                .parent()
                .ok_or_else(|| std::io::Error::other("Invalid output directory"))?;
            let name = dest
                .file_name()
                .ok_or_else(|| std::io::Error::other("Invalid output name"))?;
            let ancestor = base
                .ancestors()
                .find(|p| p.exists())
                .ok_or_else(|| std::io::Error::other("Invalid parent"))?;
            let resolved = fs::canonicalize(ancestor)?
                .join(base.strip_prefix(ancestor).unwrap())
                .join(name);
            for root in roots {
                let root = root.canonicalize()?;
                let settings = Disk::new(&root)
                    .and_then(|d| d.settings(""))
                    .unwrap_or_default();
                let overlaps_snippets = settings["snippetRoots"].as_object().is_some_and(|paths| {
                    paths
                        .values()
                        .filter_map(serde_json::Value::as_str)
                        .filter(|name| valid(name))
                        .any(|d| resolved.starts_with(root.join(d)))
                });
                if root.starts_with(&resolved)
                    || overlaps_snippets
                    || ["docs", "editions", "translations", "shared", "components"]
                        .iter()
                        .any(|d| resolved.starts_with(root.join(d)))
                {
                    return Err(std::io::Error::other(format!(
                        "Output overlaps source {}",
                        dest.display()
                    )));
                }
            }
            can_replace(&dest)?;
            fs::create_dir_all(base)?;
            let stage = tempfile::Builder::new()
                .prefix(".tora-build-")
                .tempdir_in(base)?;
            let next = stage.path().join("next");
            let previous = stage.path().join("previous");
            fs::create_dir(&next)?;
            for (key, bytes) in files {
                if !valid(key) {
                    return Err(std::io::Error::other(format!("invalid output {key}")));
                }
                let file = next.join(key);
                fs::create_dir_all(file.parent().unwrap())?;
                fs::write(file, bytes)?;
            }
            fs::write(next.join(".tora-output"), b"Tora v1\n")?;
            can_replace(&dest)?;
            if dest.exists() {
                move_dir(&dest, &previous)?
            }
            if let Err(e) = move_dir(&next, &dest) {
                if previous.exists() && (dest.exists() || move_dir(&previous, &dest).is_err()) {
                    let rescue = stage.keep();
                    return Err(std::io::Error::other(format!(
                        "{e}. Previous site preserved in {}",
                        rescue.display()
                    )));
                }
                return Err(e);
            }
            Ok(())
        };
        go().map_err(|e| e.to_string())
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use disk::{publish, Disk};
