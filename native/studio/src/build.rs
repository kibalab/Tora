//! Assemble a static Studio distribution. The client worker contains no
//! document compiler of its own; it hosts the workspace's Rust WASM binary.
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tora_core::{reader_assets, wordmark, Files};

fn site(wasm: Vec<u8>) -> io::Result<Files> {
    if !wasm.starts_with(b"\0asm\x01\0\0\0") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Expected a WebAssembly module",
        ));
    }
    let html = include_str!("../../../web/editor.html")
        .replace(
            r#"<meta name="editor-key" content="__EDITOR_KEY__">"#,
            r#"<meta name="robots" content="noindex">"#,
        )
        .replace("<!-- TORA_WORDMARK -->", &wordmark())
        .replace(
            "<!-- TORA_STUDIO_HEAD -->",
            r#"<link rel="stylesheet" href="studio.css">
  <script defer src="studio-engine.js"></script>
  <script defer src="studio.js"></script>"#,
        )
        .replace(
            "<!-- TORA_STUDIO -->",
            include_str!("../../../web/studio.html"),
        );
    if !html.contains("id=\"studio-shelf\"")
        || !html.contains("src=\"studio-engine.js\"")
        || !html.contains("class=\"tora-wordmark\"")
        || html.contains("__EDITOR_KEY__")
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Missing Studio entry markers",
        ));
    }
    let mut out = Files::new();
    out.insert("tora.svg".into(), tora_core::favicon().into_bytes());
    macro_rules! copy {($($file:literal),+)=>{$(
        out.insert($file.into(),include_bytes!(concat!("../../../web/",$file)).to_vec());
    )+}}
    copy!(
        "editor.css",
        "editor-projects.css",
        "editor-compare.css",
        "editor-compare.js",
        "editor-frame.css",
        "editor.js",
        "editor-live.js",
        "editor-projects.js",
        "studio.css",
        "studio.js"
    );
    for (name, data) in reader_assets() {
        out.insert(format!("assets/{name}"), data.clone());
    }
    let worker = format!(
        "{}\n{}",
        include_str!("../web/storage.js"),
        include_str!("../web/worker.js")
    );
    let bridge = format!(
        "(()=>{{\n'use strict';\n{}\n}})();\n",
        include_str!("../web/bridge.js")
    );
    out.insert("studio-worker.js".into(), worker.into_bytes());
    out.insert("studio-engine.js".into(), bridge.into_bytes());
    out.insert("index.html".into(), html.into_bytes());
    out.insert("studio.wasm".into(), wasm);
    Ok(out)
}
fn directory(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected a local output directory",
        ));
    }
    Ok(())
}
fn main() -> io::Result<()> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let mut args = env::args_os().skip(1).map(PathBuf::from);
    let out = args
        .next()
        .unwrap_or_else(|| repo.join("test-results/studio"));
    let module = args.next().unwrap_or_else(|| {
        repo.join("native/target/wasm32-unknown-unknown/release/tora_studio.wasm")
    });
    if args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "tora-studio-build [output] [module.wasm]",
        ));
    }
    let files = site(fs::read(module)?)?;
    directory(&out)?;
    directory(&out.join("assets"))?;
    for (path, data) in files {
        let dest = out.join(path);
        let mut file = tempfile::NamedTempFile::new_in(dest.parent().unwrap())?;
        file.write_all(&data)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.as_file()
                .set_permissions(fs::Permissions::from_mode(0o644))?;
        }
        file.persist(dest)?;
    }
    println!("Tora Studio · {}", out.display());
    Ok(())
}

#[test]
fn release_uses_first_party_static_assets_and_has_no_local_editor_secret() {
    let files = site(b"\0asm\x01\0\0\0".to_vec()).unwrap();
    let html = std::str::from_utf8(&files["index.html"]).unwrap();
    assert!(!html.contains("editor-key") && !html.contains("TORA_STUDIO"));
    assert!(html.contains(r#"name="robots" content="noindex""#));
    assert!(files.contains_key("studio.wasm"));
    assert!(html.contains(r#"rel="icon" href="tora.svg""#) && !files["tora.svg"].is_empty());
    for script in regex::Regex::new(r#"<script defer src="([^"]+)""#)
        .unwrap()
        .captures_iter(html)
    {
        assert!(!files[&script[1]].is_empty());
    }
    let worker = std::str::from_utf8(&files["studio-worker.js"]).unwrap();
    assert!(
        worker.contains("WebAssembly.instantiate")
            && worker.contains("indexedDB.open('tora-studio', 1)")
    );
}
