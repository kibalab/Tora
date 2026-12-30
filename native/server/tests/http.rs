use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

const BIN: &str = env!("CARGO_BIN_EXE_tora-server");

fn write(dir: &Path, file: &str, data: &str) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

struct Server(Child, String);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Server {
    fn spawn(command: &mut Command) -> Self {
        let child = command
            .env("REVISION", "abc")
            .args(["--bind", "127.0.0.1:0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut instance = Self(child, String::new());
        let mut address = String::new();
        BufReader::new(instance.0.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        instance.1 = address
            .trim()
            .strip_prefix("Tora server listening on http://")
            .unwrap()
            .trim_end_matches('/')
            .to_owned();
        instance
    }

    fn request(&self, method: &str, path: &str, status: u16) -> (String, String) {
        let mut stream = TcpStream::connect(&self.1).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.1
        )
        .unwrap();
        let mut buffer = String::new();
        stream.read_to_string(&mut buffer).unwrap();
        let (head, body) = buffer.split_once("\r\n\r\n").unwrap();
        assert!(
            head.starts_with(&format!("HTTP/1.1 {status} ")),
            "{method} {path} returned {head}"
        );
        let head = head.to_ascii_lowercase();
        assert!(head.contains("x-content-type-options: nosniff"));
        assert!(head.contains("referrer-policy: no-referrer"));
        if method == "HEAD" {
            assert!(body.is_empty());
        }
        (head, body.to_owned())
    }
}

#[test]
fn serves_pages_with_real_headers_and_safe_urls() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("안내서");
    for (name, text) in [
        ("index.html", "Hello, Tora"),
        ("en/index.html", "English"),
        ("문서/index.html", "문서"),
        ("robots.txt", "Agent"),
        ("assets/reader-abc001234567.js", "main()"),
        ("pages.json", "[]"),
        ("plugin/help-map.json", "{}"),
        (".tora/metadata.txt", "private"),
        ("source.map", "private"),
        ("source.ts", "private"),
        ("draft.md", "private"),
        (".secret.txt", "private"),
    ] {
        write(&root, name, text);
    }
    let server = Server::spawn(Command::new(BIN).arg("--root").arg(&root));
    let (headers, content) = server.request("GET", "/", 200);
    assert_eq!(content, "Hello, Tora");
    assert!(headers.contains("text/html; charset=utf-8"));
    assert!(headers.contains("cache-control: no-cache"));
    assert!(headers.contains("frame-ancestors 'none'"));
    assert!(!headers.contains("x-robots-tag:"));
    assert!(!headers.contains("blob:"));
    let headers = server.request("HEAD", "/en?query=xx", 308).0;
    assert!(headers.contains("location: /en/?query=xx"));
    assert_eq!(server.request("GET", "/en/", 200).1, "English");
    assert_eq!(server.request("GET", "/%EB%AC%B8%EC%84%9C/", 200).1, "문서");
    assert!(server
        .request("HEAD", "/robots.txt", 200)
        .0
        .contains("content-length: 5"));
    assert!(server
        .request("GET", "/assets/reader-abc001234567.js", 200)
        .0
        .contains("immutable"));
    for path in [
        "/health",
        "/pages.json?key=value",
        "/plugin/%68elp-map.json",
    ] {
        assert!(server
            .request("GET", path, 200)
            .0
            .contains("x-robots-tag: noindex"));
    }
    for path in [
        "/missing",
        "/.tora/metadata.txt",
        "/.tora/api",
        "/src/%2E./index.html",
        "//en",
        "/%2fexample.org",
        "/en%5cindex.html",
        "/%2esecret.txt",
        "/%FF",
        "/source.map",
        "/source.ts",
        "/draft.md",
        "/index.html/",
        "/index.html%3Astream",
    ] {
        server.request("GET", path, 404);
    }
    for verb in ["POST", "PUT", "DELETE"] {
        assert!(server
            .request(verb, "/index.html", 405)
            .0
            .contains("allow: get, head"));
    }
    assert_eq!(
        fs::read_to_string(root.join("index.html")).unwrap(),
        "Hello, Tora"
    );
    for (revision, ok) in [("abc", true), ("old", false)] {
        let output = Command::new(BIN)
            .args(["--healthcheck", "--bind", &server.1, "--revision", revision])
            .output()
            .unwrap();
        assert_eq!(output.status.success(), ok);
    }
    fs::remove_file(root.join("index.html")).unwrap();
    server.request("GET", "/health", 503);
}

#[test]
fn sibling_mounts_are_read_only_and_explicit_roots_are_isolated() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path();
    let executable = folder.join(Path::new(BIN).file_name().unwrap());
    fs::copy(BIN, &executable).unwrap();
    for (name, text) in [
        ("dist/index.html", "Guide"),
        ("studio/index.html", "Editor"),
        ("studio/editor.js", "run()"),
        ("studio/studio-worker.js", "start()"),
        ("studio/studio.wasm", "module"),
        ("dist/studio.wasm", "private"),
        ("downloads/index.html", "Packages"),
        ("downloads/downloads.js", "copyHash()"),
        ("downloads/SHA256SUMS.txt", "sums"),
        ("downloads/Tora-Server-0.14.0-x64.zip", "zip"),
        ("downloads/internal.txt", "private"),
        ("downloads/drafts/private.zip", "private"),
        ("downloads/index.js", "private"),
    ] {
        write(folder, name, text);
    }
    {
        let server = Server::spawn(&mut Command::new(&executable));
        let (csp, body) = server.request("GET", "/studio/", 200);
        assert_eq!(body, "Editor");
        assert!(csp.contains("worker-src 'self'"));
        assert!(csp.contains("frame-src 'self'"));
        assert!(!csp.contains("unsafe-eval"));
        assert_eq!(server.request("GET", "/studio/editor.js", 200).1, "run()");
        let (worker, _) = server.request("GET", "/studio/studio-worker.js", 200);
        assert!(worker.contains("'wasm-unsafe-eval'"));
        assert!(!worker.contains("'unsafe-eval'"));
        let (module, _) = server.request("GET", "/studio/studio.wasm", 200);
        assert!(module.contains("application/wasm"));
        server.request("GET", "/studio.wasm", 404);
        server.request("POST", "/studio/api", 405);
        assert_eq!(server.request("GET", "/downloads/", 200).1, "Packages");
        assert_eq!(
            server.request("GET", "/downloads/downloads.js", 200).1,
            "copyHash()"
        );
        assert_eq!(
            server.request("GET", "/downloads/SHA256SUMS.txt", 200).1,
            "sums"
        );
        let (headers, data) = server.request("GET", "/downloads/Tora-Server-0.14.0-x64.zip", 200);
        assert_eq!(data, "zip");
        assert!(headers.contains("content-disposition: attachment"));
        assert!(headers.contains("application/zip"));
        for path in [
            "/downloads/internal.txt",
            "/downloads/index.js",
            "/downloads/drafts/private.zip",
            "/studio/../downloads/index.html",
            "/studio/%2e%2e/downloads/index.html",
        ] {
            server.request("GET", path, 404);
        }
    }
    let server = Server::spawn(
        Command::new(&executable)
            .arg("--root")
            .arg(folder.join("dist")),
    );
    server.request("GET", "/studio/", 404);
    server.request("GET", "/downloads/", 404);
}

#[test]
fn rejects_vaults_even_if_they_contain_html() {
    let temp = tempfile::tempdir().unwrap();
    write(temp.path(), "index.html", "private");
    write(temp.path(), "tora.yml", "title: Example");
    let output = Command::new(BIN)
        .arg("--root")
        .arg(temp.path())
        .arg("--probe")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("contains Tora source"));
}

#[test]
fn official_site_redirects_only_previous_guide_routes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("website");
    for (file, data) in [
        ("index.html", "Website"),
        ("en/index.html", "English website"),
        ("showcase/index.html", "Examples"),
        ("docs/index.html", "Guide"),
        ("docs/en/choices/index.html", "Choices"),
        ("docs/secret/index.html", "Unlisted"),
        ("docs/ja/cli/index.html", "CLI"),
    ] {
        write(&root, file, data);
    }
    let start = || Server::spawn(Command::new(BIN).arg("--root").arg(&root));
    // No implicit fallback in a normal wiki that happens to have /docs/.
    start().request("GET", "/en/choices/", 404);
    write(&root, ".tora-site", "en/choices\nja/cli\n");
    let server = start();
    assert_eq!(server.request("GET", "/", 200).1, "Website");
    assert_eq!(server.request("GET", "/en/", 200).1, "English website");
    assert_eq!(server.request("GET", "/showcase/", 200).1, "Examples");
    assert_eq!(server.request("GET", "/docs/", 200).1, "Guide");
    assert_eq!(server.request("GET", "/docs/en/choices/", 200).1, "Choices");
    for old in ["/en/choices", "/en/choices/", "/en/%63hoices/index.html"] {
        let (headers, _) = server.request("HEAD", &format!("{old}?os=windows&cpu=arm64"), 308);
        assert!(headers.contains("location: /docs/en/choices/?os=windows&cpu=arm64"));
    }
    assert!(server
        .request("GET", "/ja/cli/", 308)
        .0
        .contains("location: /docs/ja/cli/"));
    for path in [
        "/.tora-site",
        "/secret/",
        "/%2e%2e/en/choices/",
        "/en%2fchoices/",
    ] {
        server.request("GET", path, 404);
    }
    server.request("GET", "/health", 200);
    fs::remove_file(root.join("docs/index.html")).unwrap();
    server.request("GET", "/health", 503);
}

#[test]
fn prepare_site_never_replaces_an_existing_directory() {
    let temp = tempfile::tempdir().unwrap();
    let guide = temp.path().join("guide");
    let existing = temp.path().join("existing");
    write(&guide, "index.html", "Guide");
    write(&guide, ".tora-output", "Tora v1\n");
    write(
        &guide,
        "sitemap.xml",
        "<urlset><url><loc>https://tora.kiba.red/docs/</loc></url></urlset>",
    );
    write(
        &guide,
        "pages.json",
        r#"[{"url":"index.html"},{"url":"cli/index.html"}]"#,
    );
    write(&existing, "index.html", "Keep");
    for path in [&guide, &existing, &guide.join("nested")] {
        let output = Command::new(BIN)
            .arg("--prepare-site")
            .arg(&guide)
            .arg("--output")
            .arg(path)
            .output()
            .unwrap();
        assert!(!output.status.success());
    }
    assert!(!guide.join("nested").exists());
    assert_eq!(
        fs::read_to_string(existing.join("index.html")).unwrap(),
        "Keep"
    );
}

#[cfg(unix)]
#[test]
fn rejects_symlinks_even_for_files_inside_the_root() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("dist");
    write(&root, "index.html", "public");
    write(temp.path(), "hidden/index.html", "private");
    symlink(root.join("index.html"), root.join("alias.html")).unwrap();
    symlink(temp.path().join("hidden"), root.join("link")).unwrap();
    let server = Server::spawn(Command::new(BIN).arg("--root").arg(&root));
    server.request("GET", "/alias.html", 404);
    server.request("GET", "/link/", 404);
}
