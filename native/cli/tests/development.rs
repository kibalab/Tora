//! Use the public CLI and temporary projects. No external network or browser.
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

struct Server(Child, SocketAddr);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Server {
    fn start(root: &Path, mode: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tora"))
            .args([mode, "--port", "0"])
            .arg(root)
            .env_remove("TORA_EDITOR_READY_FILE")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let line = BufReader::new(child.stdout.as_mut().unwrap())
            .lines()
            .map_while(Result::ok)
            .find(|s| s.starts_with("http://127.0.0.1:"))
            .expect("server address");
        let addr = line[7..].split('/').next().unwrap().parse().unwrap();
        Self(child, addr)
    }
    fn get(&self, path: &str) -> String {
        let mut socket = TcpStream::connect_timeout(&self.1, Duration::from_secs(3)).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(
            socket,
            "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.1
        )
        .unwrap();
        let mut out = String::new();
        socket.read_to_string(&mut out).unwrap();
        out
    }
    fn expect(&self, path: &str, text: &str) {
        let begin = Instant::now();
        loop {
            let html = self.get(path);
            if html.starts_with("HTTP/1.1 200") && html.contains(text) {
                break;
            }
            assert!(
                begin.elapsed() < Duration::from_secs(20),
                "missing {text} at {path}: {}",
                html.chars().take(300).collect::<String>()
            );
            sleep(Duration::from_millis(100));
        }
    }
}

#[test]
fn dev_tracks_new_folders_atomic_saves_and_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/index.md"), "# Welcome").unwrap();
    let server = Server::start(root, "dev");
    server.expect("/", "/.tora/live.js");
    assert!(server.get("/.tora/edit").starts_with("HTTP/1.1 404"));
    let folder = root.join("docs/sub/folder");
    let file = folder.join("details.md");
    fs::create_dir_all(&folder).unwrap();
    let page = "/sub/folder/details/";
    for title in [
        "First creation",
        "Second version",
        "External revision",
        "One more save",
    ] {
        let next = folder.join(".save");
        fs::write(&next, format!("# {title}")).unwrap();
        fs::rename(next, &file).unwrap();
        server.expect(page, &format!("<h1>{title}</h1>"));
    }
    fs::write(&file, "# Draft\n\n[Invalid](missing.md)").unwrap();
    sleep(Duration::from_millis(650));
    server.expect(page, "<h1>One more save</h1>");
    fs::write(&file, "# Recovered").unwrap();
    server.expect(page, "<h1>Recovered</h1>");
    drop(server);
    let preview = Server::start(root, "preview");
    preview.expect(page, "<h1>Recovered</h1>");
    assert!(!preview.get(page).contains("/.tora/live.js"));
    assert!(preview.get("/.tora/edit").starts_with("HTTP/1.1 404"));
}
