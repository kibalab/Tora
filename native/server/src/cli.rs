use std::{env, net::SocketAddr, path::PathBuf};

use crate::Result;

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Mode {
    Serve,
    Health,
    Probe,
}

pub struct Options {
    pub mode: Mode,
    pub root: PathBuf,
    pub studio: Option<PathBuf>,
    pub downloads: Option<PathBuf>,
    pub bind: SocketAddr,
    pub revision: String,
}

const HELP: &str = "\
Tora documentation server

Usage: tora-server [options]
       tora-server --prepare-site GUIDE --output NEW_DIR

  --root DIR       Built documentation directory, never a source tree
  --studio DIR     Static browser editor mounted at /studio/
  --downloads DIR  Download page, ZIP files and SHA256SUMS.txt
  --bind IP:PORT   Listener address (default 127.0.0.1:8080)
  --revision TEXT  Release identifier (default REVISION or local)
  --healthcheck    Check a running server's /health and revision, then exit
  --probe          Verify the official guide image on a temporary loopback port
  --prepare-site   Assemble the official website from the repository root
  -h, --help       Print this help
  -V, --version    Print the server version

With no --root, serve dist/ beside the executable and mount adjacent studio/
and downloads/ directories if present. With --root both mounts are opt-in.
This server reads static files only. The hosted editor runs in the browser.";

impl Options {
    pub fn parse() -> Result<Option<Self>> {
        let package = env::current_exe()?
            .parent()
            .ok_or("Missing package directory")?
            .to_owned();
        let mut options = Self {
            mode: Mode::Serve,
            root: package.join("dist"),
            studio: None,
            downloads: None,
            bind: "127.0.0.1:8080".parse()?,
            revision: env::var("REVISION").unwrap_or_else(|_| "local".to_owned()),
        };
        let mut custom_root = false;
        let mut args = env::args_os().skip(1);
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next()
                    .filter(|arg| !arg.is_empty() && !arg.to_string_lossy().starts_with("--"))
                    .ok_or_else(|| format!("{} requires a value", flag.to_string_lossy()))
            };
            match flag.to_str() {
                Some("-h" | "--help") => {
                    println!("{HELP}");
                    return Ok(None);
                }
                Some("-V" | "--version") => {
                    println!("tora-server {}", env!("CARGO_PKG_VERSION"));
                    return Ok(None);
                }
                Some("--root") => {
                    custom_root = true;
                    options.root = value()?.into();
                }
                Some("--studio") => options.studio = Some(value()?.into()),
                Some("--downloads") => options.downloads = Some(value()?.into()),
                Some("--bind") => {
                    options.bind = value()?.to_str().ok_or("Invalid address")?.parse()?
                }
                Some("--revision") => {
                    options.revision = value()?.into_string().map_err(|_| "Invalid revision")?
                }
                Some("--healthcheck") if options.mode == Mode::Serve => options.mode = Mode::Health,
                Some("--probe") if options.mode == Mode::Serve => options.mode = Mode::Probe,
                _ => {
                    return Err(format!(
                        "Unexpected argument {}. Run with --help.",
                        flag.to_string_lossy()
                    )
                    .into())
                }
            }
        }
        if !custom_root && options.mode != Mode::Health {
            for (mount, name) in [
                (&mut options.studio, "studio"),
                (&mut options.downloads, "downloads"),
            ] {
                let folder = package.join(name);
                if mount.is_none() && folder.is_dir() {
                    *mount = Some(folder);
                }
            }
        }
        Ok(Some(options))
    }
}
