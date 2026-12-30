//! Exercise the published archives through the normal /downloads mount.
//! The test uses a clean Chromium profile, a disposable download folder and
//! the local build of Tora Server. It never contacts the deployment.
#[allow(dead_code)]
mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use support::Browser;

struct ReleaseServer(Child);
impl Drop for ReleaseServer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(root: &Path, releases: &Path) -> (ReleaseServer, String) {
    let mut command = Command::new(env::var_os("TORA_SERVER").expect("Set TORA_SERVER"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
        .args(["--bind", "127.0.0.1:0", "--root"])
        .arg(root.join("dist"))
        .arg("--downloads")
        .arg(releases)
        .stdout(Stdio::piped())
        .stdin(Stdio::null());
    let studio = root.join("test-results/studio");
    if studio.join("index.html").is_file() {
        command.arg("--studio").arg(studio);
    }
    let mut server = ReleaseServer(command.spawn().expect("Start Tora Server"));
    let mut line = String::new();
    BufReader::new(server.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let origin = line
        .trim()
        .trim_end_matches('/')
        .strip_prefix("Tora server listening on ")
        .expect("Server exited before listening");
    assert!(origin.starts_with("http://127.0.0.1:"));
    (server, origin.to_owned())
}

fn manifest(browser: &mut Browser) -> BTreeMap<String, String> {
    let raw = browser.eval(
        r#"fetch('SHA256SUMS.txt').then(response => {
            if (!response.ok) throw Error('Manifest HTTP ' + response.status)
            return response.text()
        })"#,
    );
    let mut files = BTreeMap::new();
    for line in raw.as_str().unwrap().lines() {
        let (digest, filename) = line.split_once("  ").expect("SHA256SUMS.txt entry");
        assert!(filename.ends_with(".zip") && !filename.contains(['/', '\\', ':']));
        assert_eq!(digest.len(), 64);
        assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(files.insert(filename.into(), digest.into()).is_none());
    }
    assert_eq!(files.len(), 3);
    files
}

fn download(browser: &mut Browser, downloads: &Path, filename: &str, wanted: &str) {
    let click = format!(
        r#"Array.from(document.querySelectorAll('a.download')).find(
            a => a.getAttribute('href') === {}
        ).click()"#,
        json!(filename)
    );
    browser.eval(&click);
    // Chromium finalizes the download under its suggested filename after
    // writing to a separate temporary file.
    let started = Instant::now();
    let mut file = loop {
        if let Ok(file) = fs::File::open(downloads.join(filename)) {
            break file;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "Missing download {filename}: {:?}",
            browser.errors
        );
        thread::sleep(Duration::from_millis(50));
    };
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher).unwrap();
    assert_eq!(format!("{:x}", hasher.finalize()), wanted, "{filename}");
}

fn switch_language(browser: &mut Browser, lang: &str, width: u32) {
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({
            "width":width, "height":if width > 600 {944} else {780},
            "deviceScaleFactor":1, "mobile":false
        }),
    );
    browser.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[{
            "name":"prefers-color-scheme", "value":if lang == "en" {"dark"} else {"light"}
        }]}),
    );
    if lang != "ko" {
        browser.call(
            "Runtime.evaluate",
            json!({"expression":format!("document.querySelector('.languages a[lang={lang}]').click()")}),
        );
    }
    let start = Instant::now();
    loop {
        let ready = browser.call(
            "Runtime.evaluate",
            json!({"expression":format!(
                "document.readyState === 'complete' && document.documentElement.lang === '{lang}' && !!document.querySelector('.languages a[lang={lang}][aria-current=page]')"
            ),"returnByValue":true}),
        );
        if ready["result"]["value"] == true {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "Language {lang} did not load: {:?}",
            browser.errors
        );
        thread::sleep(Duration::from_millis(50));
    }
}

fn capture(browser: &mut Browser, folder: &Path, lang: &str) {
    let metrics = browser.call("Page.getLayoutMetrics", json!({}));
    let size = &metrics["cssContentSize"];
    let image = browser.call(
        "Page.captureScreenshot",
        json!({"captureBeyondViewport":true, "format":"png",
               "clip":{"x":0,"y":0,"width":size["width"],"height":size["height"],"scale":1}}),
    );
    fs::write(
        folder.join(format!("downloads-{lang}.png")),
        STANDARD.decode(image["data"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
}

#[test]
#[ignore = "requires TORA_SERVER, TORA_CHROMIUM, dist and the packaged release archives"]
fn release_downloads_in_three_languages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let results = root.join("test-results");
    let version = env!("CARGO_PKG_VERSION");
    let releases = results.join("releases").join(version).join("downloads");
    let (_server, origin) = serve(&root, &releases);
    let downloads = tempfile::tempdir().unwrap();
    let mut browser = Browser::start();
    browser.call(
        "Page.setDownloadBehavior",
        json!({"behavior":"allow","downloadPath":downloads.path()}),
    );
    browser.call(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({"source":r#"
            Object.defineProperty(navigator, 'clipboard', {value: {
                writeText: async value => { window.copiedDigest = value }
            }})
            window.consoleErrors = []
            console.error = (...args) => window.consoleErrors.push(args.join(' '))
        "#}),
    );
    browser.navigate(&format!("{origin}/downloads/"));
    let wanted = manifest(&mut browser);
    for (lang, title, width) in [
        ("ko", "다운로드", 1280),
        ("en", "Downloads", 375),
        ("ja", "ダウンロード", 320),
    ] {
        switch_language(&mut browser, lang, width);
        assert_eq!(
            browser.eval("document.querySelector('h1').innerText"),
            title
        );
        assert_eq!(
            browser.eval("document.querySelector('.heading > span').textContent"),
            format!("v{version}")
        );
        assert_eq!(
            browser.eval("document.querySelectorAll('a.download').length"),
            3
        );
        assert_eq!(
            browser.eval(r#"document.querySelector('[data-guide]').pathname"#),
            if lang == "ko" {
                "/docs/".to_owned()
            } else {
                format!("/docs/{lang}/")
            }
        );
        let tools = browser.eval(r#"Array.from(document.querySelectorAll('.tools a'), a=>a.href)"#);
        let tools: Vec<String> = serde_json::from_value(tools).unwrap();
        assert_eq!(tools.len(), 5);
        assert!(tools.iter().all(|url| url
            .starts_with("https://github.com/kibalab/Tora/releases/")
            && url.contains(&format!("/v{version}"))));
        let checks = browser.eval(
            r#"Array.from(document.querySelectorAll('article'), article => [
                article.querySelector('a.download').getAttribute('href'),
                article.querySelector('code').textContent
            ])"#,
        );
        let entries: Vec<(String, String)> = serde_json::from_value(checks).unwrap();
        assert_eq!(entries.len(), wanted.len());
        assert_eq!(entries.iter().cloned().collect::<BTreeMap<_, _>>(), wanted);
        if width > 600 {
            for (name, hash) in &wanted {
                download(&mut browser, downloads.path(), name, hash);
            }
        }
        let copied = browser.eval(
            r#"(async () => {
                document.querySelector('details summary').click()
                document.querySelector('details button').click()
                await new Promise(resolve => requestAnimationFrame(resolve))
                return window.copiedDigest
            })()"#,
        );
        assert_eq!(copied, entries[0].1);
        assert_eq!(
            browser.eval("document.documentElement.scrollWidth <= innerWidth"),
            Value::Bool(true),
            "{lang} overflow at {width}px"
        );
        if env::var_os("TORA_CAPTURE").is_some() {
            capture(&mut browser, &results, lang);
        }
        browser.eval("document.querySelector('details summary').click()");
        assert_eq!(browser.eval("window.consoleErrors"), json!([]));
    }
    for request in &browser.requests {
        let (_, url) = request.split_once(' ').unwrap();
        assert!(
            url.starts_with(&format!("{origin}/")),
            "Unexpected {request}"
        );
    }
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}
