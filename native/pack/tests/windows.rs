//! Run the actual release payloads in a fresh folder with no development tree.
#![cfg(windows)]
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};
use tora_pack::Result;
use zip::ZipArchive;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn unpack(zip: &Path, out: &Path) -> Result<()> {
    let mut archive = ZipArchive::new(fs::File::open(zip)?)?;
    for name in archive.file_names() {
        let lower = name.to_ascii_lowercase();
        assert!(
            !lower.starts_with("runtime/") && !lower.ends_with(".mjs") && !lower.ends_with(".ts")
        );
        assert!(
            !lower.contains("node_modules")
                && !lower.ends_with("node.exe")
                && !lower.ends_with("package.json")
        );
    }
    archive.extract(out)?;
    Ok(())
}

fn check_app(
    exe: &Path,
    root: &Path,
    project: Option<&Path>,
    shot: &str,
    title: Option<&str>,
    success: bool,
) -> Result<()> {
    let log = root.join(format!("{shot}.log"));
    let out = root.join(format!("{shot}.png"));
    let mut command = Command::new(exe);
    command
        .current_dir(root)
        .creation_flags(0x08000000)
        .env("TORA_APP_CHECK", "1")
        .env("TORA_CHECK_LOG", &log)
        .env("TORA_CHECK_PNG", &out)
        .env("TORA_CHECK_LAYOUT", "live")
        .env("TORA_CHECK_THEME", "light")
        .env(
            "PATH",
            Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32"),
        );
    if let Some(value) = title {
        command.env("TORA_CHECK_READER_TITLE", value);
    }
    if let Some(path) = project {
        command.arg(path);
    }
    let status = command.status()?;
    let error = fs::read_to_string(&log).unwrap_or_default();
    assert_eq!(status.success(), success, "{shot}: {status} {error}");
    if success {
        assert!(fs::read(&out)?.starts_with(b"\x89PNG\r\n\x1a\n"));
        if let Some(target) = std::env::var_os("TORA_CHECK_OUTPUT") {
            fs::create_dir_all(&target)?;
            fs::copy(out, Path::new(&target).join(format!("{shot}.png")))?;
        }
    } else {
        assert!(error.to_ascii_lowercase().contains("docs"), "{error}");
    }
    Ok(())
}

type Snapshot = BTreeMap<PathBuf, (SystemTime, Vec<u8>)>;
fn snapshot(root: &Path) -> Result<Snapshot> {
    let mut files = Snapshot::new();
    let mut dirs = vec![root.to_owned()];
    while let Some(path) = dirs.pop() {
        for entry in fs::read_dir(path)? {
            let item = entry?;
            if item.file_type()?.is_dir() {
                dirs.push(item.path())
            } else {
                files.insert(
                    item.path(),
                    (item.metadata()?.modified()?, fs::read(item.path())?),
                );
            }
        }
    }
    Ok(files)
}

#[test]
#[ignore = "requires the Windows release archives and GPU desktop session"]
fn extracted_packages_work_in_isolation() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-results/releases")
        .join(VERSION);
    let downloads = base.join("downloads");
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    for (name, folder, count) in [
        ("releases.sha256", base.clone(), 6),
        ("SHA256SUMS.txt", downloads.clone(), 3),
    ] {
        let text = fs::read_to_string(folder.join(name))?;
        assert_eq!(text.lines().count(), count);
        for line in text.lines() {
            let (sum, file) = line.split_once("  ").unwrap();
            assert!(Path::new(file).file_name().unwrap() == file);
            assert_eq!(
                sum,
                format!("{:x}", Sha256::digest(fs::read(downloads.join(file))?))
            );
        }
    }
    for (app, arch) in [
        ("Reader", "windows-x64"),
        ("Editor", "windows-x64"),
        ("Server", "x64"),
    ] {
        unpack(
            &downloads.join(format!("Tora-{app}-{VERSION}-{arch}.zip")),
            &root.join(app),
        )?;
    }
    let bundled = root.join("Server/tora.exe");
    let studio = root.join("Server/studio");
    assert!(fs::read_to_string(studio.join("index.html"))?.contains(r#"href="tora.svg""#));
    assert_eq!(
        fs::read_to_string(studio.join("tora.svg"))?,
        tora_core::favicon()
    );
    assert!(fs::read(root.join("Server/tora"))?.starts_with(b"\x7fELF"));
    let version = Command::new(&bundled).arg("--version").output()?;
    assert_eq!(
        String::from_utf8(version.stdout)?.trim(),
        format!("Tora {VERSION}")
    );
    let server = root.join("Server/tora-server.exe");
    let version = Command::new(&server)
        .current_dir(root)
        .arg("--version")
        .output()?;
    assert_eq!(
        String::from_utf8(version.stdout)?.trim(),
        format!("tora-server {VERSION}")
    );
    assert!(Command::new(&server)
        .current_dir(root)
        .args(["--probe", "--revision", "packaged"])
        .status()?
        .success());

    let guide = root.join("안내서 패키지");
    unpack(
        &base.join(format!("Tora-Reader-with-Guide-{VERSION}-windows-x64.zip")),
        &guide,
    )?;
    let project = guide.join("docs");
    let original = snapshot(&project)?;
    unpack(
        &base.join(format!("Tora-CLI-{VERSION}-windows-x64.zip")),
        &root.join("CLI"),
    )?;
    let mut cli = Command::new(root.join("CLI/tora.exe"));
    cli.current_dir(root)
        .creation_flags(0x08000000)
        .env(
            "PATH",
            Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32"),
        )
        .arg("build")
        .arg(&project)
        .args(["--target", "help", "--out"])
        .arg(root.join("offline"));
    let built = cli.output()?;
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for page in [
        "index.html",
        "en/index.html",
        "ja/index.html",
        "help-map.json",
    ] {
        assert!(root.join("offline").join(page).is_file());
    }
    // Hosted runners verify the extracted CLI, server and guide. The release
    // workstation additionally opens both native apps in a GPU session.
    if std::env::var("TORA_HEADLESS").as_deref() == Ok("1") {
        assert_eq!(snapshot(&project)?, original);
        return Ok(());
    }
    let reader = root.join("Reader/tora-reader.exe");
    let docs = root.join("Reader/docs");
    let starter = snapshot(&docs)?;
    check_app(
        &reader,
        root,
        Some(&project),
        "reader",
        Some("사용 설명서"),
        true,
    )?;
    assert_eq!(snapshot(&docs)?, starter);
    fs::rename(&docs, root.join("original"))?;
    check_app(&reader, root, Some(&project), "missing", None, false)?;
    assert!(!docs.exists());
    fs::create_dir(&docs)?;
    check_app(&reader, root, None, "empty", None, false)?;
    assert!(snapshot(&docs)?.is_empty());
    fs::write(
        docs.join("index.md"),
        "# 한글 설명서\n\n설치하려면 **저장**을 선택하세요.",
    )?;
    let zip = base.join(format!("Tora-Guide-{VERSION}.zip"));
    check_app(
        &reader,
        root,
        Some(&zip),
        "plain",
        Some("한글 설명서"),
        true,
    )?;
    check_app(
        &guide.join("tora-reader.exe"),
        root,
        Some(&docs),
        "guide",
        Some("Tora 시작하기"),
        true,
    )?;
    let editor = root.join("Editor/tora-editor.exe");
    check_app(&editor, root, None, "editor", None, true)?;
    check_app(&editor, root, Some(&project), "live", None, true)?;
    assert_eq!(snapshot(&project)?, original);
    Ok(())
}
