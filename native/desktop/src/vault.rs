//! Vault boundaries, read-only import and portable archives.
use super::{fail, Mode, Result};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};
use zip::{write::SimpleFileOptions, ZipWriter};

const FILE_LIMIT: usize = 16_384;
const SIZE_LIMIT: u64 = 512 * 1024 * 1024;

pub fn local(path: &Path) -> Result<PathBuf> {
    if !path.is_dir() {
        return fail("폴더를 찾을 수 없습니다.");
    }
    let path = fs::canonicalize(path)?;
    if path.parent().is_none() {
        return fail("드라이브 전체 대신 문서 폴더를 선택하세요.");
    }
    Ok(path)
}

fn valid(relative: &Path) -> bool {
    !relative.as_os_str().is_empty()
        && relative.components().all(|part| match part {
            Component::Normal(n) => {
                let name = n.to_string_lossy();
                let stem = name.split('.').next().unwrap_or("").trim().to_uppercase();
                !name.starts_with('.')
                    && !name.ends_with(['.', ' '])
                    && !name.contains([':', '\\', '/', '*', '?', '"', '<', '>', '|'])
                    && !matches!(
                        stem.as_str(),
                        "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$" | "NODE_MODULES"
                    )
                    && !(stem.len() == 4
                        && (stem.starts_with("COM") || stem.starts_with("LPT"))
                        && stem.as_bytes()[3].is_ascii_digit())
            }
            _ => false,
        })
}

#[cfg(windows)]
fn link(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn link(m: &fs::Metadata) -> bool {
    m.is_symlink()
}

fn add_tree(root: &Path, rel: &Path, files: &mut BTreeSet<PathBuf>, depth: usize) -> Result<()> {
    if depth > 64 {
        return fail("폴더가 너무 깊습니다.");
    }
    if !valid(rel) {
        return Ok(());
    }
    let path = root.join(rel);
    let info = fs::symlink_metadata(&path)?;
    if link(&info) || !path.canonicalize()?.starts_with(root) {
        return Ok(());
    }
    if info.is_file() {
        files.insert(rel.to_owned());
        if files.len() > FILE_LIMIT {
            return fail("파일 수가 너무 많습니다.");
        }
    } else if info.is_dir() {
        for child in fs::read_dir(path)? {
            add_tree(root, &rel.join(child?.file_name()), files, depth + 1)?;
        }
    }
    Ok(())
}

fn suffix(file: &Path) -> String {
    file.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

pub fn archive(root: &Path, paths: &[PathBuf], target: &Path) -> Result<()> {
    let mut files = BTreeSet::new();
    for path in paths {
        if !valid(path) {
            return fail("프로젝트 바깥의 경로는 내보낼 수 없습니다.");
        }
        add_tree(root, path, &mut files, 0)?;
    }
    if files.is_empty() {
        return fail("보관할 파일이 없습니다.");
    }
    let mut temp =
        tempfile::NamedTempFile::new_in(target.parent().ok_or("저장 위치를 확인하세요.")?)?;
    let mut writer = ZipWriter::new(&mut temp);
    let mut left = SIZE_LIMIT;
    for file in files {
        let path = root.join(&file);
        if link(&fs::symlink_metadata(&path)?) || !path.canonicalize()?.starts_with(root) {
            return fail("원본 경로가 변경됐습니다.");
        }
        let mut input = fs::File::open(path)?;
        if input.metadata()?.len() > left {
            return fail("512 MiB보다 큰 프로젝트입니다.");
        }
        writer.start_file(
            file.to_string_lossy().replace('\\', "/"),
            SimpleFileOptions::default(),
        )?;
        let size = io::copy(&mut Read::by_ref(&mut input).take(left + 1), &mut writer)?;
        if size > left {
            return fail("내보낼 수 있는 크기를 넘었습니다.");
        }
        left -= size;
    }
    writer.finish()?.flush()?;
    temp.persist_noclobber(target)?;
    Ok(())
}

pub fn prepare(mode: Mode, path: &Path, temp: &Path) -> Result<PathBuf> {
    if mode == Mode::Reader {
        match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_dir() && !link(&meta) => {}
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err.into()),
            _ => return fail(
                "실행 파일 옆에 docs 폴더를 만들어 주세요. 바로가기나 링크는 사용할 수 없습니다.",
            ),
        }
    }
    let root = local(path)?;
    // Treat a nested docs/ as a chapter when the manual has its own index.
    // An extracted, configured project keeps its normal source layout.
    let nested = root.join("docs/index.md").is_file() || root.join("docs/index.mdx").is_file();
    if root.join("tora.yml").is_file()
        || (nested && (mode == Mode::Editor || !root.join("index.md").is_file()))
    {
        return Ok(root);
    }
    if mode == Mode::Editor {
        return fail("tora.yml이 있는 프로젝트 폴더를 열거나 위키 만들기로 시작하세요.");
    }
    // A plain Markdown folder is rendered via a scratch project. Originals,
    // including their original names, timestamps and metadata, stay untouched.
    let dest = temp.join("vault");
    let docs = dest.join("docs");
    fs::create_dir_all(&docs)?;
    let mut files = BTreeSet::new();
    for entry in fs::read_dir(&root)? {
        let name = entry?.file_name();
        if matches!(name.to_str(), Some("dist" | "target" | "build")) {
            continue;
        }
        add_tree(&root, Path::new(&name), &mut files, 0)?;
    }
    let mut count = 0;
    let mut left = SIZE_LIMIT;
    for rel in files {
        let ext = suffix(&rel);
        if !matches!(
            ext.as_str(),
            "md" | "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "svg"
                | "avif"
                | "ico"
                | "pdf"
                | "mp4"
                | "webm"
                | "txt"
        ) {
            continue;
        }
        let src = root.join(&rel);
        let dest = docs.join(&rel);
        let size = src.metadata()?.len();
        if size > left {
            return fail("문서와 첨부 파일이 512 MiB를 넘습니다.");
        }
        left -= size;
        fs::create_dir_all(dest.parent().unwrap())?;
        if ext == "md" {
            count += 1;
            let text = fs::read_to_string(src)?;
            let info = serde_json::json!({"file": rel.to_string_lossy().replace('\\',"/"),"ordinal":count});
            let path = dest.with_extension("md");
            let mut f = fs::File::create_new(path)?;
            // The renderer normalizes arbitrary vault front matter separately.
            writeln!(f, "{}", info)?;
            f.write_all(text.as_bytes())?;
        } else {
            fs::copy(src, dest)?;
        }
    }
    if count == 0 {
        return fail("docs 폴더에 UTF-8 Markdown 파일을 넣어 주세요.");
    }
    local(&dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn reader_requires_a_real_adjacent_directory() -> Result<()> {
        let install = tempfile::tempdir()?;
        let external = tempfile::tempdir()?;
        fs::write(external.path().join("index.md"), "# External")?;
        let docs = install.path().join("docs");
        std::os::unix::fs::symlink(external.path(), &docs)?;
        assert!(prepare(Mode::Reader, &docs, install.path()).is_err());
        assert!(!install.path().join("vault").exists());
        Ok(())
    }

    #[test]
    fn a_chapter_named_docs_does_not_replace_the_manual() -> Result<()> {
        let install = tempfile::tempdir()?;
        let input = install.path().join("docs");
        let out = tempfile::tempdir()?;
        assert!(prepare(Mode::Reader, &input, out.path()).is_err());
        assert!(!input.exists());
        fs::create_dir_all(input.join("docs"))?;
        fs::write(input.join("index.md"), "# Manual")?;
        fs::write(input.join("docs/index.md"), "# Chapter")?;
        let rendered = prepare(Mode::Reader, &input, out.path())?;
        assert!(fs::read_to_string(rendered.join("docs/index.md"))?.ends_with("# Manual"));
        assert!(fs::read_to_string(rendered.join("docs/docs/index.md"))?.ends_with("# Chapter"));
        assert_eq!(fs::read_to_string(input.join("index.md"))?, "# Manual");
        Ok(())
    }
    #[test]
    fn plain_vault_is_read_only_and_hidden_files_stay_private() -> Result<()> {
        let root = tempfile::tempdir()?;
        let out = tempfile::tempdir()?;
        fs::write(root.path().join("한 글.md"), "memo")?;
        fs::write(root.path().join(".secret.md"), "hidden")?;
        let rendered = prepare(Mode::Reader, root.path(), out.path())?;
        assert!(rendered.join("docs/한 글.md").is_file());
        assert!(!rendered.join("docs/.secret.md").exists());
        assert_eq!(fs::read_to_string(root.path().join("한 글.md"))?, "memo");
        assert!(!root.path().join("tora.yml").exists());
        Ok(())
    }
    #[test]
    fn archive_roundtrip_filters_links_and_nonproject_files() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = local(dir.path())?;
        fs::create_dir(root.join("docs"))?;
        fs::write(root.join("docs/index.md"), "# Hello")?;
        fs::write(root.join("docs/.env"), "excluded")?;
        fs::write(root.join("private.txt"), "outside")?;
        let target = root.join("project.zip");
        archive(&root, &["docs".into()], &target)?;
        assert!(archive(&root, &["docs".into()], &target).is_err());
        assert!(prepare(Mode::Reader, &target, dir.path()).is_err());
        let copy = root.join("copy");
        zip::ZipArchive::new(fs::File::open(&target)?)?.extract(&copy)?;
        assert!(copy.join("docs/index.md").is_file());
        assert!(!copy.join("docs/.env").exists() && !copy.join("private.txt").exists());
        assert!(
            !valid(Path::new("../bad"))
                && !valid(Path::new("docs/aux.txt"))
                && !valid(Path::new("a:b"))
        );
        Ok(())
    }
}
