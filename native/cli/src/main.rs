//! Standalone command-line front end for the shared Tora engine.
mod development;
mod reports;
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};
use tora_core::{compile, Disk, Options};
use tora_editor_core::{run_create, CreateOptions};
use tora_server::{cli, site, Result};
const HELP: &str = r#"Tora · Toramaki
  tora create [project] [--template plain|web|desktop|game|sdk|interactive] [--title NAME] [--locale ko] [--yes]
  tora create [project] --from <file.md|folder> [--title NAME] [--locale ko]
  tora init [project] [--wizard]
  tora edit [project] [--file docs/index.md] [--port 4173] [--mdx]
  tora dev|check|build|preview [project] [--out dist] [--target web|help] [--port 4173] [--mdx]
  tora check|build [project] --url https://example.org/wiki/
  tora translations [project] [--edition ID] [--check] [--json] [--mdx]
  tora compare [project] --from ID [--edition ID] [--locale CODE] [--json] [--mdx]
  tora api [project] --from relative/file --out docs/api.md [--check | --watch]"#;
struct Args {
    args: Vec<String>,
    options: HashMap<String, String>,
    flags: HashSet<String>,
}
impl Args {
    fn parse() -> Result<Self> {
        let mut args = vec![];
        let mut flags = HashSet::new();
        let mut options = HashMap::new();
        let mut iter = env::args().skip(1);
        while let Some(raw) = iter.next() {
            let arg = match raw.as_str() {
                "-h" => "--help",
                "-y" => "--yes",
                "-V" => "--version",
                other => other,
            };
            if arg == "--" {
                args.extend(iter);
                break;
            }
            if let Some(name) = arg.strip_prefix("--") {
                let (k, value) = name
                    .split_once('=')
                    .map_or((name, None), |(k, v)| (k, Some(v.to_string())));
                match k {
                    "from" | "out" | "target" | "port" | "file" | "template" | "title"
                    | "locale" | "url" | "edition" => {
                        let v = value
                            .or_else(|| iter.next().filter(|v| !v.starts_with("--")))
                            .ok_or_else(|| format!("--{k} requires a value"))?;
                        options.insert(k.into(), v);
                    }
                    "check" | "watch" | "mdx" | "wizard" | "yes" | "help" | "version" | "json"
                        if value.is_none() =>
                    {
                        flags.insert(k.into());
                    }
                    _ => return Err(format!("Unknown option {arg}").into()),
                }
            } else if arg.starts_with('-') {
                return Err(format!("Unknown option {arg}").into());
            } else {
                args.push(raw)
            }
        }
        Ok(Self {
            args,
            options,
            flags,
        })
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.options.get(k).map(String::as_str)
    }
    fn flag(&self, k: &str) -> bool {
        self.flags.contains(k)
    }
}
#[tokio::main(worker_threads = 2)]
async fn main() -> ExitCode {
    if let Err(err) = run().await {
        eprintln!("Tora · {err}");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
async fn run() -> Result<()> {
    let a = Args::parse()?;
    if a.flag("version") {
        println!("Tora {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if a.flag("help") || a.args.is_empty() {
        println!("{HELP}");
        return Ok(());
    }
    if a.args.len() > 2 {
        return Err("Unknown arguments. See tora --help".into());
    }
    let cmd = a.args[0].as_str();
    if a.get("url").is_some()
        && (!matches!(cmd, "build" | "check") || a.get("target").is_some_and(|v| v != "web"))
    {
        return Err("--url requires a web build or check".into());
    }
    let arg = a.args.get(1).map(Path::new);
    let root = std::path::absolute(arg.unwrap_or(Path::new(".")))?;
    if matches!(cmd, "translations" | "compare") {
        return reports::run(&root, &a, cmd == "compare");
    }
    if a.get("edition").is_some() || a.flag("json") {
        return Err("--edition and --json require translations or compare".into());
    }
    if a.get("file").is_some() && cmd != "edit" {
        return Err("--file requires tora edit".into());
    }
    let creating = a.flag("wizard")
        || a.flag("yes")
        || ["title", "locale", "template"]
            .iter()
            .any(|k| a.get(k).is_some());
    if cmd == "api" {
        if creating {
            return Err("Options for create cannot be used with api".into());
        }
        let from = a.get("from").ok_or("Expected --from")?;
        let out = a.get("out").ok_or("Expected --out")?;
        if a.flag("watch") {
            if a.flag("check") {
                return Err("Choose either --check or --watch".into());
            }
            tora_reference::watch(&root, from, out)?;
        } else {
            println!(
                "Tora · {}",
                tora_reference::generate(&root, from, out, a.flag("check"))?
            )
        }
        return Ok(());
    }
    if a.flag("check") || a.flag("watch") {
        return Err("--check and --watch require tora api".into());
    }
    let creating = creating || a.get("from").is_some();
    if cmd == "create" || cmd == "init" && creating {
        let opts = CreateOptions {
            template: a.get("template").map(String::from),
            title: a.get("title").map(String::from),
            locale: a.get("locale").map(String::from),
            from: a.get("from").map(PathBuf::from),
            wizard: a.flag("wizard"),
            yes: a.flag("yes"),
        };
        run_create(arg, opts, &|root| {
            compile(&Disk::new(root)?, &Options::default()).map(|c| c.pages.len())
        })?;
        return Ok(());
    }
    if creating {
        return Err("프로젝트 생성 옵션은 create 또는 init에서 사용하세요.".into());
    }
    if cmd == "init" {
        let file = root.join("docs/index.md");
        fs::create_dir_all(file.parent().unwrap())?;
        fs::File::create_new(&file)?
            .write_all("# 첫 번째 안내서\n\n여기에 첫 문서를 작성하세요.\n".as_bytes())?;
        println!("{}", file.display());
        return Ok(());
    }
    let help = match a.get("target").unwrap_or("web") {
        "web" => false,
        "help" => true,
        v => return Err(format!("Unknown target {v}").into()),
    };
    let opts = Options {
        help,
        url: a.get("url").map(|v| {
            if v.ends_with('/') {
                v.into()
            } else {
                format!("{v}/")
            }
        }),
        mdx: a.flag("mdx"),
        studio: env::var("TORA_STUDIO").as_deref() == Ok("1"),
        downloads: env::var("TORA_DOWNLOADS").as_deref() == Ok("1"),
        ..Default::default()
    };
    let temp = if cmd == "edit" && a.get("out").is_none() {
        Some(tempfile::tempdir()?)
    } else {
        None
    };
    let out = temp.as_ref().map_or_else(
        || root.join(a.get("out").unwrap_or("dist")),
        |tmp| tmp.path().join("site"),
    );
    match cmd {
        "check" => {
            let result = compile(&Disk::new(&root)?, &opts)?;
            if result.pages.iter().any(|p| p["locale"] == "und") {
                eprintln!("Set locale in tora.yml to declare your document language.")
            }
            println!("Tora · {} pages checked", result.pages.len());
        }
        "build" => {
            let result = tora_core::build(&root, &out, &opts)?;
            println!("Tora · {} pages → {}", result.pages.len(), out.display());
        }
        "preview" | "dev" | "edit" => {
            let port = a
                .get("port")
                .unwrap_or("4173")
                .parse::<u16>()
                .map_err(|_| "Invalid port")?;
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
            if cmd == "preview" {
                if !out.join(".tora-output").is_file() || !out.join("index.html").is_file() {
                    return Err("Run build before preview".into());
                }
                let bind = listener.local_addr()?;
                let site = Arc::new(site::Site::open(&cli::Options {
                    mode: cli::Mode::Serve,
                    root: out,
                    studio: None,
                    downloads: None,
                    bind,
                    revision: "local".into(),
                })?);
                println!("http://{bind}/");
                axum::serve(
                    listener,
                    axum::Router::new().fallback(site::serve).with_state(site),
                )
                .await?;
            } else {
                development::run(
                    listener,
                    root.canonicalize()?,
                    out,
                    opts,
                    cmd == "edit",
                    a.get("file"),
                )
                .await?;
            }
        }
        _ => return Err("Unknown arguments. See tora --help".into()),
    }
    Ok(())
}
