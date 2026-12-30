//! Run a first-party end-to-end test against a fresh, temporary Chromium
//! profile. Only connect to the loopback endpoints created by this test.
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{BufRead, BufReader},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use tungstenite::{client, Message, WebSocket};

fn hidden(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = c;
        command.creation_flags(0x08000000);
        command
    }
    #[cfg(not(windows))]
    c
}

struct Managed(Child);
impl Drop for Managed {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

pub struct Server {
    _child: Managed,
    pub url: String,
}
impl Server {
    pub fn start(root: &Path, studio: Option<&Path>) -> Self {
        let program = env::var_os("TORA_SERVER")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                env::current_exe()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .join(format!("tora-server{}", env::consts::EXE_SUFFIX))
            });
        let mut command = hidden(&program);
        command
            .args(["--bind", "127.0.0.1:0", "--root"])
            .arg(root)
            .stdout(Stdio::piped());
        if let Some(path) = studio {
            command.arg("--studio").arg(path);
        }
        let mut child = Managed(
            command
                .spawn()
                .unwrap_or_else(|e| panic!("Start {} (set TORA_SERVER): {e}", program.display())),
        );
        let stdout = child.0.stdout.take().unwrap();
        let first = BufReader::new(stdout)
            .lines()
            .next()
            .expect("server startup")
            .unwrap();
        let url = first
            .strip_prefix("Tora server listening on ")
            .expect("listen address")
            .to_owned();
        assert!(url.starts_with("http://127.0.0.1:"));
        Self { _child: child, url }
    }
}

pub struct Browser {
    socket: WebSocket<TcpStream>,
    child: Managed,
    _profile: tempfile::TempDir,
    sequence: u64,
    session: String,
    pub errors: Vec<String>,
    pub requests: Vec<String>,
}

impl Browser {
    pub fn start() -> Self {
        let profile = tempfile::Builder::new()
            .prefix("tora-ui-")
            .tempdir()
            .unwrap();
        let executable = env::var_os("TORA_CHROMIUM")
            .expect("Set TORA_CHROMIUM to the Chromium or chrome-headless-shell executable");
        let mut c = hidden(executable);
        c.arg(format!("--user-data-dir={}", profile.path().display()))
            .args([
                "--headless",
                "--disable-gpu",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--disable-sync",
                "--disable-background-networking",
                "--disable-component-update",
                "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
                "--remote-debugging-address=127.0.0.1",
                "--remote-debugging-port=0",
                "about:blank",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut child = Managed(c.spawn().expect("start isolated Chromium"));
        let port_file = profile.path().join("DevToolsActivePort");
        let started = Instant::now();
        let (port, endpoint) = loop {
            if let Ok(text) = fs::read_to_string(&port_file) {
                let mut lines = text.lines();
                if let (Some(port), Some(path)) = (lines.next(), lines.next()) {
                    if path.starts_with("/devtools/browser/") {
                        break (port.parse::<u16>().unwrap(), path.to_owned());
                    }
                }
            }
            assert!(
                started.elapsed() < Duration::from_secs(45),
                "No browser port in test profile"
            );
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "Browser exited before startup"
            );
            thread::sleep(Duration::from_millis(50));
        };
        let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(90)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let (socket, _) = client(format!("ws://127.0.0.1:{port}{endpoint}"), stream)
            .expect("test browser WebSocket");
        let mut browser = Self {
            socket,
            child,
            _profile: profile,
            sequence: 0,
            session: String::new(),
            errors: vec![],
            requests: vec![],
        };
        browser.new_tab();
        browser
    }
    fn issue(&mut self, method: &str, params: Value, top_level: bool) -> Value {
        self.sequence += 1;
        let mut command = json!({"id":self.sequence,"method":method,"params":params});
        if !top_level {
            command["sessionId"] = json!(self.session);
        }
        self.socket
            .send(Message::Text(command.to_string().into()))
            .unwrap();
        loop {
            let msg = self.socket.read().expect("test browser message");
            let Message::Text(msg) = msg else {
                continue;
            };
            let event: Value = serde_json::from_str(&msg).unwrap();
            if event["id"] == self.sequence {
                assert!(event.get("error").is_none(), "{method}: {}", event["error"]);
                return event["result"].clone();
            }
            match event["method"].as_str() {
                Some("Runtime.exceptionThrown") => self
                    .errors
                    .push(event["params"]["exceptionDetails"].to_string()),
                Some("Log.entryAdded") if event["params"]["entry"]["level"] == "error" => {
                    let entry = &event["params"]["entry"];
                    self.errors
                        .push(format!("{} {}", entry["url"], entry["text"]));
                }
                Some("Network.requestWillBeSent") => {
                    let request = &event["params"]["request"];
                    if let Some(url) = request["url"]
                        .as_str()
                        .filter(|url| url.starts_with("http"))
                    {
                        self.requests.push(format!(
                            "{} {url}",
                            request["method"].as_str().unwrap_or("?")
                        ));
                    }
                }
                _ => {}
            }
        }
    }
    pub fn call(&mut self, method: &str, params: Value) -> Value {
        self.issue(method, params, false)
    }
    pub fn new_tab(&mut self) -> String {
        let prev = self.session.clone();
        let id = self.issue("Target.createTarget", json!({"url":"about:blank"}), true)["targetId"]
            .clone();
        let info = self.issue(
            "Target.attachToTarget",
            json!({"targetId":id,"flatten":true}),
            true,
        );
        self.session = info["sessionId"].as_str().unwrap().to_owned();
        for method in [
            "Network.enable",
            "Runtime.enable",
            "Log.enable",
            "Page.enable",
        ] {
            self.call(method, json!({}));
        }
        prev
    }
    pub fn select(&mut self, session: String) -> String {
        let previous = std::mem::replace(&mut self.session, session);
        self.call("Page.bringToFront", json!({}));
        previous
    }
    pub fn navigate(&mut self, url: &str) {
        assert!(url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:"));
        let result = self.call("Page.navigate", json!({"url":url}));
        assert!(result.get("errorText").is_none(), "{result}");
        let started = Instant::now();
        // The HTML parser reports "interactive" before deferred scripts install
        // the reader's search handlers. Do not send the first shortcut then.
        let expr = format!(
            "(() => {{const target = new URL({}); return location.origin === target.origin && location.pathname === target.pathname && document.readyState === 'complete'}})()",
            json!(url)
        );
        loop {
            let ready = self.call(
                "Runtime.evaluate",
                json!({"expression":expr,"returnByValue":true}),
            );
            if ready["result"]["value"] == true {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(45),
                "Timeout navigating to {url} {:?}",
                self.errors
            );
            thread::sleep(Duration::from_millis(50));
        }
    }
    /// The script should evaluate to a JSON value or a promise for one.
    pub fn eval(&mut self, js: &str) -> Value {
        let result = self.call(
            "Runtime.evaluate",
            json!({"expression":js,"returnByValue":true,"awaitPromise":true,"userGesture":true}),
        );
        assert!(
            result.get("exceptionDetails").is_none(),
            "{}\nBrowser errors: {:?}",
            result["exceptionDetails"],
            self.errors
        );
        result["result"]["value"].clone()
    }
}
impl Drop for Browser {
    fn drop(&mut self) {
        self.sequence += 1;
        let _ = self.socket.send(Message::Text(
            json!({"id":self.sequence,"method":"Browser.close"})
                .to_string()
                .into(),
        ));
        for _ in 0..40 {
            if self.child.0.try_wait().ok().flatten().is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}
