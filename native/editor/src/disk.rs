use super::*;
use same_file::Handle;
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;

fn is_link(info: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        info.is_symlink()
    }
}

pub(crate) fn kind(path: &Path) -> Result<Option<Kind>> {
    Ok(match fs::symlink_metadata(path) {
        Ok(m) => Some(if is_link(&m) {
            Kind::Other
        } else if m.is_dir() {
            Kind::Directory
        } else if m.is_file() {
            Kind::File
        } else {
            Kind::Other
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    })
}

/// All missing ancestors are created separately by the publisher. Never walk
/// through an existing symlink or Windows junction, including internal ones.
pub(crate) fn local_path(input: &Path) -> Result<PathBuf> {
    let value = input.to_string_lossy();
    let invalid = || Error::bad("로컬 파일이나 폴더 경로를 입력하세요.");
    if value.trim().is_empty()
        || value.chars().any(|c| c < ' ')
        || value.contains("://")
        || value.starts_with("//")
        || (value.starts_with(r"\\") && !value.starts_with(r"\\?\"))
        || value.starts_with(r"\\?\UNC\")
    {
        return Err(invalid());
    }
    let absolute = std::path::absolute(input)?;
    let mut path = PathBuf::new();
    for part in absolute.components() {
        match part {
            Component::ParentDir => {
                path.pop();
            }
            Component::Normal(component) => {
                path.push(component);
                if kind(&path)? == Some(Kind::Other) {
                    return Err(Error::bad(format!(
                        "심볼릭 링크를 사용할 수 없습니다. {}",
                        path.display()
                    )));
                }
            }
            _ => path.push(part),
        }
    }
    Ok(path)
}

fn single(file: &File) -> Result<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(file.metadata()?.nlink() == 1)
    }
    #[cfg(windows)]
    {
        Ok(winapi_util::file::information(file)?.number_of_links() == 1)
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(file.metadata()?.is_file())
    }
}

fn open(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    let info = file.metadata()?;
    if is_link(&info) || !info.is_file() || !single(&file)? {
        return Err(Error::invalid_file());
    }
    Ok(file)
}

fn rel_valid(path: &str) -> bool {
    !path.contains(['\\', ':', '\0'])
        && path
            .split('/')
            .all(|s| !matches!(s, "" | "." | "..") && !device_name(s))
}
fn subpath(root: &Path, path: &str) -> PathBuf {
    path.split('/')
        .filter(|s| !s.is_empty())
        .fold(root.to_path_buf(), |p, part| p.join(part))
}
fn inside(root: &Path, other: &Path) -> bool {
    #[cfg(windows)]
    {
        let normalize = |p: &Path| {
            PathBuf::from(
                p.to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_lowercase(),
            )
        };
        normalize(other).starts_with(normalize(root))
    }
    #[cfg(not(windows))]
    {
        other.starts_with(root)
    }
}
struct Disk<'a> {
    root: PathBuf,
    root_id: Handle,
    out: Option<PathBuf>,
    validate: &'a Validate<'a>,
}
impl<'a> Disk<'a> {
    fn new(root: &Path, out: Option<&Path>, validate: &'a Validate<'a>) -> Result<Self> {
        if kind(root)? != Some(Kind::Directory) {
            return Err(Error::new(422, "프로젝트 폴더를 확인하세요."));
        }
        let root = local_path(root)?;
        let root_id = Handle::from_path(&root)?;
        let out = out.map(std::path::absolute).transpose()?;
        Ok(Self {
            root,
            root_id,
            out,
            validate,
        })
    }
    fn check(&self) -> Result<()> {
        let stale = || Error::stale("tora.yml");
        if kind(&self.root)? != Some(Kind::Directory)
            || Handle::from_path(&self.root).map_err(|_| stale())? != self.root_id
        {
            return Err(stale());
        }
        Ok(())
    }
    fn current(&self, path: &str, snapshot: &Snapshot) -> Result<()> {
        self.check()?;
        let now = self.snapshot(path)?;
        if now.version != snapshot.version || now.permissions != snapshot.permissions {
            return Err(Error::stale(path));
        }
        Ok(())
    }
}
fn temporary(path: &Path, bytes: &[u8], old: Option<&fs::Permissions>) -> Result<NamedTempFile> {
    let dir = path.parent().ok_or_else(Error::invalid_file)?;
    let mut next = tempfile::Builder::new()
        .prefix(".tora-")
        .suffix(".tmp")
        .tempfile_in(dir)?;
    #[cfg(unix)]
    if old.is_none() {
        use std::os::unix::fs::PermissionsExt;
        next.as_file()
            .set_permissions(fs::Permissions::from_mode(0o644))?;
    }
    if let Some(mode) = old {
        next.as_file().set_permissions(mode.clone())?;
    }
    next.write_all(bytes)?;
    next.as_file().sync_all()?;
    Ok(next)
}
impl Store for Disk<'_> {
    fn title(&self) -> &str {
        self.root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Tora")
    }
    fn inside_output(&self, path: &str) -> bool {
        self.out
            .as_ref()
            .is_some_and(|out| inside(out, &subpath(&self.root, path)))
    }
    fn contains_output(&self, path: &str) -> bool {
        self.out
            .as_ref()
            .is_some_and(|out| inside(&subpath(&self.root, path), out))
    }
    fn validate(&self, next: &str) -> std::result::Result<(), String> {
        (self.validate)(next)
    }
    fn kind(&self, path: &str) -> Result<Option<Kind>> {
        if path.is_empty() {
            return kind(&self.root);
        }
        if !rel_valid(path) {
            return Ok(Some(Kind::Other));
        }
        let mut absolute = self.root.clone();
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            absolute.push(part);
            let found = kind(&absolute)?;
            if parts.peek().is_none() || found.is_none() {
                return Ok(found);
            }
            if found != Some(Kind::Directory) {
                return Ok(Some(Kind::Other));
            }
        }
        Ok(None)
    }
    fn entries(&self, path: &str) -> Result<Vec<String>> {
        if self.kind(path)? != Some(Kind::Directory) {
            return Err(Error::missing_folder());
        }
        let mut names = Vec::new();
        for e in fs::read_dir(subpath(&self.root, path))? {
            if let Ok(s) = e?.file_name().into_string() {
                names.push(s);
            }
        }
        names.sort();
        Ok(names)
    }
    fn resource_digest(&self, path: &str) -> Option<String> {
        if self.kind(path).ok()?? != Kind::File {
            return None;
        }
        let file = open(&subpath(&self.root, path)).ok()?;
        let mut hasher = Sha256::new();
        let bytes = io::copy(&mut file.take(8 * 1024 * 1024 + 1), &mut hasher).ok()?;
        (bytes <= 8 * 1024 * 1024).then(|| format!("{:x}", hasher.finalize()))
    }
    fn snapshot(&self, path: &str) -> Result<Snapshot> {
        let invalid = || {
            if name(path) == "tora.yml" {
                Error::bad("프로젝트 폴더의 일반 tora.yml 파일만 편집할 수 있습니다.")
            } else {
                Error::invalid_file()
            }
        };
        match self.kind(path)? {
            None => return Snapshot::new(None),
            Some(Kind::File) => {}
            _ => return Err(invalid()),
        }
        let file = subpath(&self.root, path);
        let fd = open(&file).map_err(|e| if e.status == 400 { invalid() } else { e })?;
        let identity = Handle::from_file(fd.try_clone()?)?;
        let info = fd.metadata()?;
        if info.len() > MAX as u64 {
            return Err(Error::new(
                413,
                if name(path) == "tora.yml" {
                    "tora.yml이 1 MiB를 넘습니다."
                } else {
                    "웹 편집기는 1 MiB 이하의 문서를 열 수 있습니다."
                },
            ));
        }
        let mut bytes = Vec::with_capacity(info.len() as usize);
        (&fd).take((MAX + 1) as u64).read_to_end(&mut bytes)?;
        if self.kind(path)? != Some(Kind::File)
            || !single(&fd)?
            || Handle::from_path(file)? != identity
        {
            return Err(Error::stale(path));
        }
        let mut snap = Snapshot::new(Some(&bytes))?;
        snap.permissions = Some(info.permissions());
        Ok(snap)
    }
    fn save(&mut self, path: &str, expected: &Snapshot, bytes: &[u8]) -> Result<()> {
        self.current(path, expected)?;
        let dest = subpath(&self.root, path);
        let mut next = temporary(&dest, bytes, expected.permissions.as_ref())?;
        let mut attempts = 0;
        loop {
            self.current(path, expected)?;
            // Publish only entire, flushed files. A failed Windows rename must
            // never cause us to unlink the file we were trying to update.
            let error = match if expected.version == "absent" {
                next.persist_noclobber(&dest)
            } else {
                next.persist(&dest)
            } {
                Ok(_) => return Ok(()),
                Err(e) => e,
            };
            if error.error.kind() == io::ErrorKind::AlreadyExists {
                return Err(Error::stale(path));
            }
            if !cfg!(windows) || !matches!(error.error.raw_os_error(), Some(5 | 32 | 33)) {
                return Err(error.error.into());
            }
            if attempts >= 6 {
                return Err(Error::new(
                    423,
                    "저장할 수 없습니다. 다른 프로그램의 파일 잠금과 쓰기 권한을 확인하세요.",
                ));
            }
            next = error.file;
            std::thread::sleep(std::time::Duration::from_millis(20 << attempts));
            attempts += 1;
        }
    }
    fn add_page(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.check()?;
        if !rel_valid(path) || self.kind(path)?.is_some() || self.inside_output(path) {
            return Err(Error::new(
                409,
                "대상 파일이 이미 있거나 사용할 수 없는 경로입니다.",
            ));
        }
        let dest = local_path(&subpath(&self.root, path))?;
        let mut created = Vec::new();
        let result = ensure_new(
            dest.parent().ok_or_else(Error::missing_folder)?,
            &mut created,
        )
        .and_then(|_| self.save(path, &Snapshot::new(None)?, bytes));
        if result.is_err() {
            for entry in created.into_iter().rev() {
                entry.rollback();
            }
        }
        result
    }
    fn publish(
        &mut self,
        path: &str,
        files: &Files,
        register: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        self.check()?;
        let target = subpath(&self.root, path);
        install(&target, files, true, || register(self))
    }
}

pub fn request(
    root: &Path,
    out: &Path,
    mdx: bool,
    input: &Value,
    validate: &Validate<'_>,
) -> Result<Value> {
    execute(&mut Disk::new(root, Some(out), validate)?, mdx, input)
}

pub fn preview_source(root: &Path, mdx: bool, input: &Value) -> Result<(PathBuf, PathBuf)> {
    let disk = Disk::new(root, None, &|_| Ok(()))?;
    let (path, file) = preview(&disk, mdx, input)?;
    let folder = subpath(&disk.root, &path);
    disk.snapshot(&join(&path, &file))?;
    Ok((folder.clone(), subpath(&folder, &file)))
}

// Rollback never recursively deletes a path. The identity and contents of
// every file are rechecked, and only directories we created and left empty
// may be removed.
struct Created {
    path: PathBuf,
    id: Handle,
    digest: Option<String>,
}
impl Created {
    fn rollback(self) {
        let Ok(path) = local_path(&self.path) else {
            return;
        };
        if !Handle::from_path(&path).is_ok_and(|id| id == self.id) {
            return;
        }
        if let Some(expected) = self.digest {
            if fs::read(&path).is_ok_and(|bytes| digest(&bytes) == expected) {
                let _ = fs::remove_file(path);
            }
        } else {
            let _ = fs::remove_dir(path);
        }
    }
}
fn ensure_new(dir: &Path, created: &mut Vec<Created>) -> Result<()> {
    let mut missing = vec![];
    let mut current = dir;
    while kind(current)?.is_none() {
        missing.push(current.to_path_buf());
        current = current.parent().ok_or_else(Error::missing_folder)?;
    }
    if kind(current)? != Some(Kind::Directory) {
        return Err(Error::missing_folder());
    }
    for path in missing.into_iter().rev() {
        local_path(&path)?;
        fs::create_dir(&path)?;
        created.push(Created {
            id: Handle::from_path(&path)?,
            path,
            digest: None,
        });
    }
    Ok(())
}
pub(crate) fn destination(target: &Path) -> Result<PathBuf> {
    let root = local_path(target)?;
    if root.parent().is_none()
        || root.components().any(|part| {
            part.as_os_str()
                .to_string_lossy()
                .trim_end_matches([' ', '.'])
                .eq_ignore_ascii_case(".git")
        })
    {
        return Err(Error::bad("프로젝트를 저장할 작업 폴더를 선택하세요."));
    }
    if !matches!(kind(&root)?, None | Some(Kind::Directory)) {
        return Err(Error::bad(format!(
            "프로젝트 경로가 폴더가 아닙니다. {}",
            root.display()
        )));
    }
    for field in ["docs", "tora.yml"] {
        if kind(&root.join(field))?.is_some() {
            return Err(Error::new(
                409,
                format!(
                    "기존 경로를 덮어쓸 수 없습니다. {}",
                    root.join(field).display()
                ),
            ));
        }
    }
    Ok(root)
}

fn install(
    root: &Path,
    files: &Files,
    exclusive: bool,
    register: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let root = destination(root)?;
    if exclusive && kind(&root)?.is_some() {
        return Err(Error::bad(
            "이미 존재하는 폴더입니다. 새 폴더를 선택하세요.",
        ));
    }
    let mut created = vec![];
    let result = (|| {
        ensure_new(&root, &mut created)?;
        if exclusive && !created.iter().any(|item| item.path == root) {
            return Err(Error::bad(
                "이미 존재하는 폴더입니다. 새 폴더를 선택하세요.",
            ));
        }
        // Only a fresh wiki gets Git defaults. Never change an existing
        // checkout's ignore policy, including projects nested in a parent.
        if files.contains_key("tora.yml") && !exclusive && fs::read_dir(&root)?.next().is_none() {
            let path = root.join(".gitignore");
            let fd = temporary(&path, PROJECT_IGNORE, None)?
                .persist_noclobber(&path)
                .map_err(|e| e.error)?;
            created.push(Created {
                path,
                id: Handle::from_file(fd)?,
                digest: Some(digest(PROJECT_IGNORE)),
            });
        }
        let docs = root.join("docs");
        fs::create_dir(&docs)?;
        created.push(Created {
            id: Handle::from_path(&docs)?,
            path: docs,
            digest: None,
        });
        for (file, data) in files {
            if !rel_valid(file)
                || !(file == "tora.yml"
                    || file.starts_with("docs/")
                    || file == templates::INSPECTOR_FILE)
            {
                return Err(Error::invalid_file());
            }
            let path = local_path(&subpath(&root, file))?;
            ensure_new(
                path.parent().ok_or_else(Error::missing_folder)?,
                &mut created,
            )?;
            let fd = temporary(&path, data, None)?
                .persist_noclobber(&path)
                .map_err(|e| e.error)?;
            created.push(Created {
                path,
                id: Handle::from_file(fd)?,
                digest: Some(digest(data)),
            });
        }
        register()
    })();
    if result.is_err() {
        for file in created.into_iter().rev() {
            file.rollback();
        }
    }
    result
}
pub fn publish(root: &Path, files: &Files) -> Result<()> {
    install(root, files, false, || Ok(()))
}
pub fn create(root: &Path, template: &str, title: &str, locale: &str) -> Result<()> {
    let root = local_path(root)?;
    if kind(&root)? != Some(Kind::Directory) {
        return Err(Error::missing_folder());
    }
    // The selected folder can already contain code and other project files.
    // The shared publisher reserves docs/ and tora.yml without replacing either.
    publish(&root, &starter(template, title, locale)?)
}
