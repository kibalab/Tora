//! Exercise the actual VSIX and WASM binary without an extension host runtime.
#![cfg(not(target_arch = "wasm32"))]

#[allow(dead_code)]
#[path = "../../studio/tests/support/mod.rs"]
mod support;
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
};
use support::Browser;
use tora_pack::Result;

#[test]
#[ignore = "requires a packaged VSIX and TORA_CHROMIUM"]
fn packaged_language_service_in_isolated_browser() -> Result<()> {
    let vsix = env::var_os("TORA_VSIX")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                "../../test-results/vscode/tora-{}.vsix",
                env!("CARGO_PKG_VERSION")
            ))
        });
    let mut zip = zip::ZipArchive::new(fs::File::open(vsix)?)?;
    let mut wasm = Vec::new();
    zip.by_name("extension/tora_vscode.wasm")?
        .read_to_end(&mut wasm)?;
    let mut code = String::new();
    zip.by_name("extension/extension.cjs")?
        .read_to_string(&mut code)?;
    let host = include_str!("../../../editors/vscode/test/host.cjs");
    let body = include_str!("browser.js")
        .replace(
            "// EXTENSION_ENTRY",
            &format!(";(function (exports, require){{\n{code}\n}})(extension, require)"),
        )
        .replace(
            "// EXTENSION_HOST",
            &format!(";(function (exports, require){{\n{host}\n}})(test, require)"),
        );
    // An extension host has no webpage's CSP or static HTTP routes.
    // Feed the local VSIX bytes directly to the isolated blank test tab.
    let mut browser = Browser::start();
    browser.eval(&format!(
        "globalThis.fixtureWasm = new Uint8Array({}); true",
        wasm.len()
    ));
    for (chunk, bytes) in wasm.chunks(65536).enumerate() {
        browser.eval(&format!(
            "fixtureWasm.set({},{}); true",
            serde_json::to_string(bytes)?,
            chunk * 65536
        ));
    }
    let result = browser.eval(&format!("(async()=>{{\n{body}\n}})()"));
    assert_eq!(result, serde_json::json!({"commands":3,"issues":2}));
    Ok(())
}

#[test]
#[ignore = "requires built TORA_CLI"]
fn native_check_editor_and_ready_file() -> Result<()> {
    use std::{
        io::Write,
        net::TcpStream,
        process::{Child, Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    let cli = env::var_os("TORA_CLI")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../target/release/tora{}", env::consts::EXE_SUFFIX))
        });
    let dir = tempfile::tempdir()?;
    let project = dir.path().join("Documentation sample");
    let ready = dir.path().join("editor.txt");
    let command = || {
        let mut command = Command::new(&cli);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        command.current_dir(dir.path()).stdin(Stdio::null());
        command
    };
    let created = command()
        .arg("create")
        .arg(&project)
        .args(["--template", "desktop", "--yes"])
        .output()?;
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    assert!(command()
        .arg("check")
        .arg(&project)
        .output()?
        .status
        .success());
    struct Editor(Child);
    impl Drop for Editor {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut editor = Editor(
        command()
            .arg("edit")
            .arg(&project)
            .args(["--port", "0", "--file", "docs/index.md"])
            .env("TORA_EDITOR_READY_FILE", &ready)
            .spawn()?,
    );
    let start = Instant::now();
    let message = loop {
        if let Ok(value) = fs::read_to_string(&ready) {
            if !value.is_empty() {
                break value;
            }
        }
        assert_eq!(editor.0.try_wait()?, None);
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "editor never became ready"
        );
        thread::sleep(Duration::from_millis(50));
    };
    let port = message
        .strip_prefix("http://127.0.0.1:")
        .and_then(|s| s.split_once("/.tora/edit?file="))
        .unwrap()
        .0
        .parse::<u16>()?;
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    write!(stream,"GET /.tora/edit?file=docs%2Findex.md HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    assert!(
        response.starts_with("HTTP/1.1 200"),
        "{}",
        response.lines().next().unwrap_or_default()
    );
    assert!(response.contains("Tora"));
    drop(editor);
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
    Ok(())
}
