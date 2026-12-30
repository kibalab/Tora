//! Deterministic local distributions, built from the workspace executables.
//! Never enumerate a developer's desktop runtime or their manual.
use memchr::memmem;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Cursor, Read, Write},
    path::Path,
};
use tora_pack::{notices, Files, Result};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};
const VERSION: &str = env!("CARGO_PKG_VERSION");
const WIN: &str = "x86_64-pc-windows-msvc";
const LINUX: &str = "x86_64-unknown-linux-gnu";
const WEB: &str = "wasm32-unknown-unknown";
const DOCS: &str = "test-results/studio";
macro_rules! template {
    ($file:literal) => {
        include_str!(concat!("../../downloads/", $file))
    };
}
fn read(file: impl AsRef<Path>) -> Result<Vec<u8>> {
    let file = file.as_ref();
    let stat = fs::symlink_metadata(file).map_err(|e| format!("{}: {e}", file.display()))?;
    if !stat.is_file() || stat.len() == 0 {
        return Err(format!("Expected regular file {}", file.display()).into());
    }
    Ok(fs::read(file)?)
}
fn binary(file: &str, windows: bool) -> Result<Vec<u8>> {
    let bytes = read(file)?;
    let valid = if cfg!(all(target_os = "macos", target_arch = "aarch64"))
        && !windows
        && file == "native/target/release/tora"
    {
        // Native 64-bit Mach-O, CPU_TYPE_ARM64, MH_EXECUTE.
        bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe, 12, 0, 0, 1])
            && bytes.get(12..16) == Some(&[2, 0, 0, 0])
    } else if windows {
        bytes.starts_with(b"MZ")
            && bytes.get(60..64).is_some_and(|v| {
                let offset = u32::from_le_bytes(v.try_into().unwrap()) as usize;
                bytes.get(offset..offset + 6) == Some(b"PE\0\0\x64\x86")
            })
    } else {
        bytes.starts_with(b"\x7fELF\x02\x01") && bytes.get(18..20) == Some(b"\x3e\x00")
    };
    if !valid {
        return Err(format!("Unexpected executable format or architecture: {file}").into());
    }
    Ok(bytes)
}
fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn archive(files: &Files) -> Result<Vec<u8>> {
    let mut private = vec![];
    for path in [
        env::current_dir().ok(),
        env::var_os("USERPROFILE")
            .or_else(|| env::var_os("HOME"))
            .map(Into::into),
    ]
    .into_iter()
    .flatten()
    {
        let p = path.to_string_lossy();
        if p.len() <= 5 {
            continue;
        }
        for v in [p.to_string(), p.replace('\\', "/"), p.replace('\\', "\\\\")] {
            private.push(v.as_bytes().to_vec());
            private.push(v.encode_utf16().flat_map(u16::to_le_bytes).collect());
        }
    }
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        if name.contains(['\\', ':']) || name.split('/').any(|p| p.is_empty() || p.starts_with('.'))
        {
            return Err(format!("Invalid archive path {name}").into());
        }
        if private
            .iter()
            .any(|needle| memmem::find(data, needle).is_some())
        {
            return Err(format!("Private build path in {name}").into());
        }
        let executable = name.ends_with(".exe") || matches!(name.as_str(), "tora-server" | "tora");
        let opts = SimpleFileOptions::default()
            .unix_permissions(if executable { 0o755 } else { 0o644 })
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(6))
            .last_modified_time(zip::DateTime::from_date_and_time(2000, 1, 1, 0, 0, 0)?);
        out.start_file(name, opts)?;
        out.write_all(data)?;
    }
    let bytes = out.finish()?.into_inner();
    let mut check = ZipArchive::new(Cursor::new(&bytes))?;
    if check.len() != files.len() {
        return Err("Incomplete archive".into());
    }
    for (k, expected) in files {
        let mut contents = vec![];
        check.by_name(k)?.read_to_end(&mut contents)?;
        if *expected != contents {
            return Err(format!("Archive mismatch {k}").into());
        }
    }
    drop(check);
    Ok(bytes)
}
fn write(dest: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let file = dest.join(name);
    fs::create_dir_all(file.parent().unwrap())?;
    let mut tmp = tempfile::NamedTempFile::new_in(file.parent().unwrap())?;
    tmp.write_all(bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tmp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o644))?;
    }
    tmp.persist(&file)?;
    if read(&file)? != bytes {
        return Err(format!("Output verification failed: {}", file.display()).into());
    }
    Ok(())
}
fn frontend(files: &mut Files) -> Result<()> {
    for name in [
        "index.html",
        "tora.svg",
        "studio.css",
        "studio.js",
        "editor.css",
        "editor-frame.css",
        "editor-projects.css",
        "editor-compare.css",
        "editor-compare.js",
        "editor-projects.js",
        "editor.js",
        "editor-live.js",
        "studio-engine.js",
        "studio-worker.js",
        "studio.wasm",
    ] {
        let bytes = read(Path::new(DOCS).join(name))?;
        if name == "studio.wasm" && !bytes.starts_with(b"\0asm\x01\0\0\0") {
            return Err("Expected Rust Studio binary".into());
        }
        files.insert(format!("studio/{name}"), bytes);
    }
    for (name, expected) in tora_core::reader_assets() {
        let bytes = read(Path::new(DOCS).join("assets").join(name))?;
        if bytes != *expected {
            return Err("Stale Studio build, regenerate assets".into());
        }
        files.insert(format!("studio/assets/{name}"), bytes);
    }
    Ok(())
}
fn app_files(id: &str, licenses: &Files) -> Result<Files> {
    let mut files = licenses.clone();
    let (bin, manual) = match id {
        "Reader" => {
            files.insert(
                "docs/index.md".into(),
                read("native/desktop/manual/index.md")?,
            );
            ("tora-reader.exe", template!("Reader.txt"))
        }
        "Editor" => ("tora-editor.exe", template!("Editor.txt")),
        "Server" => {
            let source = tora_core::Disk::new(Path::new("."))?;
            let output = tora_core::compile(
                &source,
                &tora_core::Options {
                    studio: true,
                    ..Default::default()
                },
            )?;
            use tora_core::Source;
            let expected = source.documents("docs")?.len();
            if expected == 0
                || output.pages.len() != 3 * expected
                || ["ko", "en", "ja"].iter().any(|lang| {
                    output.pages.iter().filter(|p| p["locale"] == *lang).count() != expected
                })
                || output.pages.iter().any(|p| p["edition"] != VERSION)
            {
                return Err("Check multilingual guide".into());
            }
            for (name, bytes) in output.files {
                files.insert(format!("dist/{name}"), bytes);
            }
            frontend(&mut files)?;
            files.insert(
                "tora-server".into(),
                binary("test-results/linux-rust/tora-server", false)?,
            );
            files.insert(
                "tora".into(),
                binary("test-results/linux-rust/tora", false)?,
            );
            files.insert(
                "tora.exe".into(),
                binary("native/target/release/tora.exe", true)?,
            );
            ("tora-server.exe", template!("Server.txt"))
        }
        _ => return Err("Unknown application".into()),
    };
    files.insert(
        bin.into(),
        binary(&format!("native/target/release/{bin}"), true)?,
    );
    files.insert(
        "README.txt".into(),
        manual.replace("{{version}}", VERSION).into_bytes(),
    );
    Ok(files)
}
fn package(dest: &Path) -> Result<()> {
    let desktop = notices(&[("tora-desktop", WIN)])?;
    let server = notices(&[
        ("tora-cli", WIN),
        ("tora-cli", LINUX),
        ("tora-server", WIN),
        ("tora-server", LINUX),
        ("tora-studio", WEB),
    ])?;
    let translations: Value = serde_json::from_str(template!("labels.json"))?;
    let paths: Value = serde_json::from_str(template!("icons.json"))?;
    let icon = |key: &str| {
        template!("icon.svg")
            .trim()
            .replace("{{path}}", paths[key].as_str().unwrap())
    };
    let mut rows = vec![];
    let mut sums = String::new();
    let mut artifacts = Files::new();
    for (product, id) in [
        ("Reader", "reader"),
        ("Editor", "desktop"),
        ("Server", "server"),
    ] {
        let (suffix, platform, licenses) = if id == "server" {
            ("x64", "Windows x64 · Linux x64", &server)
        } else {
            ("windows-x64", "Windows x64", &desktop)
        };
        let filename = format!("Tora-{product}-{VERSION}-{suffix}.zip");
        let bytes = archive(&app_files(product, licenses)?)?;
        let digest = hash(&bytes);
        let wrapped = digest
            .as_bytes()
            .chunks(16)
            .map(|b| std::str::from_utf8(b).unwrap())
            .collect::<Vec<_>>()
            .join("<wbr>");
        let size = format!("{:.1}", bytes.len() as f64 / 1048576.);
        rows.push(
            template!("package.html")
                .replace("{{id}}", id)
                .replace("{{product}}", product)
                .replace("{{platform}}", platform)
                .replace("{{description}}", translations["ko"][id].as_str().unwrap())
                .replace("{{size}}", &size)
                .replace("{{icon}}", &icon(id))
                .replace("{{downloadIcon}}", &icon("download"))
                .replace("{{filename}}", &filename)
                .replace("{{hash}}", &digest)
                .replace("{{wrappedHash}}", &wrapped),
        );
        sums += &format!("{digest}  {filename}\n");
        println!("{filename}  {size} MiB");
        artifacts.insert(filename, bytes);
    }
    let download_page = template!("index.html")
        .replace("{{version}}", VERSION)
        .replace("{{css}}", template!("downloads.css"))
        .replace(
            "{{wordmark}}",
            &include_str!("../../../design/brand/tora-logo.svg")
                .replace("fill=\"#111317\"", "fill=\"currentColor\""),
        )
        .replace("{{packages}}", &rows.join("\n  "));
    artifacts.insert("index.html".into(), download_page.into_bytes());
    artifacts.insert(
        "downloads.js".into(),
        format!(
            "const labels = {translations}\n{}",
            template!("downloads.js")
        )
        .into_bytes(),
    );
    artifacts.insert("SHA256SUMS.txt".into(), sums.into_bytes());
    let root = dest.join("downloads");
    if root.exists() {
        for entry in fs::read_dir(&root)? {
            let e = entry?;
            if !e.file_type()?.is_file()
                || !artifacts.contains_key(e.file_name().to_string_lossy().as_ref())
            {
                return Err(format!("Unexpected download {}", e.path().display()).into());
            }
        }
    }
    let mut manifest = String::new();
    for (name, bytes) in artifacts {
        write(&root, &name, &bytes)?;
        manifest += &format!("{}  {name}\n", hash(&bytes));
    }
    write(dest, "releases.sha256", manifest.as_bytes())?;
    Ok(())
}
fn checksums(dest: &Path) -> Result<()> {
    let platform = if cfg!(windows) {
        "windows-x64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "macos-arm64"
    } else {
        "linux-x64"
    };
    let mut artifacts = vec![
        format!("Tora-CLI-{VERSION}-{platform}.zip"),
        format!("Tora-Guide-{VERSION}.zip"),
        format!("Tora-Offline-{VERSION}.zip"),
        format!("tora-{VERSION}.vsix"),
    ];
    if cfg!(windows) {
        artifacts.push(format!("Tora-Reader-with-Guide-{VERSION}-windows-x64.zip"));
        artifacts.push("releases.sha256".into());
    }
    artifacts.sort();
    let mut hashes = String::new();
    for name in artifacts {
        hashes += &format!("{}  {name}\n", hash(&read(dest.join(&name))?));
    }
    write(dest, "SHA256SUMS", hashes.as_bytes())
}
fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    let default = format!("test-results/releases/{VERSION}");
    let dest = Path::new(args.get(1).unwrap_or(&default));
    match args.first().map(String::as_str).unwrap_or("desktop") {
        "desktop" => package(dest),
        "checksums" => checksums(dest),
        "desktop-notices" if args.len() == 3 => {
            for (name, data) in notices(&[("tora-desktop", args[2].as_str())])? {
                write(dest, &name, &data)?;
            }
            Ok(())
        }
        "server-notices" => {
            for (name, data) in notices(&[("tora-server", LINUX), ("tora-studio", WEB)])? {
                write(dest, &name, &data)?;
            }
            Ok(())
        }
        "notices" => {
            for (name, data) in notices(&[("tora-studio", WEB)])? {
                write(dest, &name, &data)?
            }
            Ok(())
        }
        "cli" => {
            let (platform, exe, target) = if cfg!(windows) {
                ("windows-x64", "tora.exe", WIN)
            } else if cfg!(all(target_os="macos",target_arch="aarch64")) {
                ("macos-arm64", "tora", "aarch64-apple-darwin")
            } else if !cfg!(all(target_os="linux",target_arch="x86_64")) {
                return Err("Unsupported CLI release target".into());
            } else {
                ("linux-x64", "tora", LINUX)
            };
            let mut files = notices(&[("tora-cli", target)])?;
            files.insert(
                exe.into(),
                binary(&format!("native/target/release/{exe}"), cfg!(windows))?,
            );
            write(
                dest,
                &format!("Tora-CLI-{VERSION}-{platform}.zip"),
                &archive(&files)?,
            )
        }
        "guide" | "guide-reader" => {
            let source = tora_core::Disk::new(Path::new("."))?;
            let mut site = tora_core::compile(
                &source,
                &tora_core::Options {
                    help: true,
                    ..Default::default()
                },
            )?;
            for path in ["LICENSE", "NOTICE.md"] {
                let name = if path == "LICENSE" { "LICENSE.txt" } else { path };
                site.files.insert(name.into(), read(path)?);
            }
            write(
                dest,
                &format!("Tora-Offline-{VERSION}.zip"),
                &archive(&site.files)?,
            )?;
            let mut files = Files::new();
            for tree in ["docs", "translations", "editions", "shared", "components"] {
                let mut pending = vec![std::path::PathBuf::from(tree)];
                while let Some(dir) = pending.pop() {
                    if !dir.exists() {
                        continue;
                    }
                    for entry in fs::read_dir(dir)? {
                        let e = entry?;
                        let name = e.file_name().to_string_lossy().into_owned();
                        if name.starts_with('.') || name == "target" {
                            continue;
                        }
                        if e.file_type()?.is_dir() {
                            pending.push(e.path())
                        } else if e.file_type()?.is_file() {
                            files.insert(
                                e.path().to_string_lossy().replace('\\', "/"),
                                read(e.path())?,
                            );
                        }
                    }
                }
            }
            files.insert("tora.yml".into(), read("tora.yml")?);
            files.insert("LICENSE.txt".into(), read("LICENSE")?);
            files.insert("NOTICE.md".into(), read("NOTICE.md")?);
            if args[0] == "guide-reader" {
                let mut bundle = app_files("Reader", &notices(&[("tora-desktop", WIN)])?)?;
                bundle.remove("docs/index.md");
                let guide = format!("Tora Reader v{VERSION} · Windows x64\n\n압축을 모두 푼 뒤 tora-reader.exe를 실행하세요.\n안내서는 실행 파일 옆의 docs/에서 읽습니다.\n\n프로젝트 설정  docs/tora.yml\n한국어 시작 페이지  docs/docs/index.md\n번역  docs/translations/\n\n프로젝트를 편집하려면 Tora Editor에서 docs 폴더를 여세요.\n제3자 소프트웨어 고지는 LICENSES 폴더에 있습니다.\n");
                bundle.insert("README.txt".into(), guide.into_bytes());
                for (name, bytes) in files {
                    bundle.insert(format!("docs/{name}"), bytes);
                }
                write(
                    dest,
                    &format!("Tora-Reader-with-Guide-{VERSION}-windows-x64.zip"),
                    &archive(&bundle)?,
                )
            } else {
                write(
                    dest,
                    &format!("Tora-Guide-{VERSION}.zip"),
                    &archive(&files)?,
                )
            }
        }
        _ => Err(
            "Usage: tora-pack [desktop|notices|server-notices|cli|guide|guide-reader|checksums] [output] or desktop-notices <output> <target>".into(),
        ),
    }
}
