mod article;
mod fonts;
mod plain;
mod vault;
mod window;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tora_core::{compile, Disk, Options, Source};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn fail<T>(msg: &str) -> Result<T> {
    Err(msg.to_string().into())
}
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Mode {
    Reader,
    Editor,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Self::Editor => "Editor",
            Self::Reader => "Reader",
        }
    }
}

fn clean_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        s.trim_start_matches(r"\\?\").to_string()
    }
    #[cfg(not(windows))]
    s.into_owned()
}
fn create(root: &Path, template: &str, title: &str, locale: &str) -> Result<()> {
    // Let the editor validate the original path before any links are resolved.
    tora_editor_core::create(root, template, title, locale)?;
    Ok(())
}

// On macOS the system temp path may start with the /var symlink. The
// editor intentionally rejects project creation through any linked parent.
#[cfg(test)]
fn test_folder() -> std::io::Result<TempDir> {
    tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)
}

// Keep mutations serialized with previews and disk conflict checks.
struct Engine {
    root: PathBuf,
    out: PathBuf,
}
impl Engine {
    fn request(&mut self, input: &Value) -> Result<Value> {
        if input["action"] != "preview" {
            let validate = |text: &str| {
                compile(
                    &Disk::new(&self.root)?,
                    &Options {
                        settings: Some(text.into()),
                        mdx: true,
                        help: true,
                        ..Options::default()
                    },
                )
                .map(|_| ())
            };
            return Ok(tora_editor_core::request(
                &self.root, &self.out, true, input, &validate,
            )?);
        }
        let (folder, file) = tora_editor_core::preview_source(&self.root, true, input)?;
        let path = file
            .strip_prefix(&folder)?
            .to_string_lossy()
            .replace('\\', "/");
        let text = input["text"].as_str().ok_or("내용을 확인하세요.")?;
        let mut result = compile(
            &Disk::new(&folder)?,
            &Options {
                draft: Some((path, text.into())),
                help: true,
                mdx: true,
                ..Options::default()
            },
        )?;
        let url = result.draft["url"]
            .as_str()
            .ok_or("미리보기를 찾지 못했습니다.")?;
        let html = String::from_utf8(
            result
                .files
                .remove(url)
                .ok_or("미리보기를 찾지 못했습니다.")?,
        )?;
        let mut media = json!({});
        for (url, name) in result.media {
            let path = folder.join(name).canonicalize()?;
            if !path.starts_with(&folder) {
                return fail("프로젝트 안의 파일만 열 수 있습니다.");
            }
            media[url] = json!(path);
        }
        Ok(
            json!({"path":url,"pages":result.draft["pages"],"html":html,"media":media,"live":result.draft["live"]}),
        )
    }
}
struct Session {
    engine: Arc<Mutex<Engine>>,
    root: PathBuf,
    initial: Value,
    _temp: TempDir,
}
impl Session {
    fn request(&self, input: Value) -> Result<Value> {
        self.engine
            .lock()
            .map_err(|_| "편집기에 다시 연결해 주세요.")?
            .request(&input)
    }
    fn output(&self) -> PathBuf {
        self._temp.path().join("preview")
    }
    fn open(mode: Mode, path: &Path) -> Result<Self> {
        let temp = tempfile::Builder::new().prefix("Tora-").tempdir()?;
        let root = vault::prepare(mode, path, temp.path())?;
        let output = temp.path().join("preview");
        let initial = if mode == Mode::Reader {
            if root == temp.path().join("vault").canonicalize().unwrap_or_default() {
                plain::normalize(&root)?;
            }
            tora_core::build(
                &root,
                &output,
                &Options {
                    help: true,
                    mdx: true,
                    ..Options::default()
                },
            )?
            .reader
        } else {
            json!({"ready":true})
        };
        let engine = Arc::new(Mutex::new(Engine {
            root: root.clone(),
            out: output,
        }));
        Ok(Self {
            root,
            engine,
            initial,
            _temp: temp,
        })
    }
    fn export(&self, target: &Path, web: bool) -> Result<()> {
        if target.exists() {
            return fail("이미 같은 이름의 파일이 있습니다. 다른 이름을 선택하세요.");
        }
        if web {
            let dir = tempfile::tempdir()?;
            let output = dir.path().join("site");
            tora_core::build(
                &self.root,
                &output,
                &Options {
                    mdx: true,
                    ..Options::default()
                },
            )?;
            let paths = fs::read_dir(&output)?
                .map(|item| item.map(|i| PathBuf::from(i.file_name())))
                .collect::<std::io::Result<Vec<_>>>()?;
            let paths = paths
                .into_iter()
                .filter(|p| !p.starts_with(".tora-output"))
                .collect::<Vec<_>>();
            vault::archive(&vault::local(&output)?, &paths, target)
        } else {
            let src = Disk::new(&self.root)?;
            let c = src.settings("")?;
            let mut sources = Vec::new();
            for prefix in std::iter::once("").chain(
                c["projects"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p["path"].as_str()),
            ) {
                let settings = src.settings(prefix)?;
                let extra = tora_editor_core::archive_dependencies(&src, prefix, &settings)?;
                for name in [
                    "docs",
                    "tora.yml",
                    "translations",
                    "editions",
                    "shared",
                    "components",
                ]
                .into_iter()
                .chain(extra.iter().map(String::as_str))
                {
                    let path = PathBuf::from(prefix).join(name);
                    if self.root.join(&path).exists() {
                        sources.push(path)
                    }
                }
            }
            vault::archive(&self.root, &sources, target)
        }
    }
}
pub fn launch(mode: Mode) {
    if let Err(e) = window::start(mode) {
        eprintln!("{e}");
        if std::env::var_os("TORA_APP_CHECK").is_some() {
            std::process::exit(1)
        }
        rfd::MessageDialog::new()
            .set_title("Tora")
            .set_level(rfd::MessageLevel::Error)
            .set_description(e.to_string())
            .show();
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn clean_device_and_unc_names() {
        assert_eq!(clean_path(Path::new(r"\\?\C:\Docs")), r"C:\Docs");
        assert_eq!(clean_path(Path::new(r"\\?\UNC\host\Docs")), r"\\host\Docs");
    }

    #[cfg(unix)]
    #[test]
    fn unix_paths_keep_backslashes() {
        assert_eq!(clean_path(Path::new(r"\\?\name")), r"\\?\name");
    }

    #[test]
    fn editor_exports_reopen_in_the_reader_and_keep_originals() -> Result<()> {
        use std::io::Read;
        let scratch = tempfile::tempdir()?;
        let root = scratch.path().join("한국어 설명서");
        fs::create_dir_all(root.join("docs"))?;
        fs::create_dir_all(root.join("child/docs"))?;
        let cfg = "title: Parent\nlocale: ko\nprojects: [{path: child, slug: plugin}]\n";
        let text = "# 시작하기\n\n설정에서 **저장**을 누르세요.";
        fs::write(root.join("tora.yml"), cfg)?;
        fs::write(root.join("docs/index.md"), text)?;
        fs::write(
            root.join("child/tora.yml"),
            "snippetRoots: {game: examples}\n",
        )?;
        fs::create_dir(root.join("child/examples"))?;
        fs::write(root.join("child/examples/count.cs"), "int count = 8;")?;
        fs::write(root.join("child/examples/other.cs"), "// unrelated")?;
        fs::write(
            root.join("child/docs/index.md"),
            "# 플러그인\n\n:::snippet @game/count.cs\n",
        )?;
        fs::write(root.join("docs/.private"), "private")?;
        fs::write(root.join("large.tmp"), "ignored")?;
        let editor = Session::open(Mode::Editor, &root)?;
        for web in [false, true] {
            let target = scratch
                .path()
                .join(if web { "site.zip" } else { "manual.zip" });
            editor.export(&target, web)?;
            assert!(editor.export(&target, web).is_err());
            let mut archive = zip::ZipArchive::new(fs::File::open(&target)?)?;
            assert!(!archive
                .file_names()
                .any(|s| s.contains(".private") || s == "large.tmp" || s == ".tora-output"));
            if web {
                let mut html = String::new();
                archive.by_name("index.html")?.read_to_string(&mut html)?;
                assert!(html.contains("<strong>저장</strong>"));
                assert!(archive.by_name("plugin/index.html").is_ok());
                assert!(archive.by_name("tora.yml").is_err());
                assert!(archive.by_name("child/examples/count.cs").is_err());
            } else {
                assert!(archive.by_name("child/examples/count.cs").is_ok());
                assert!(archive.by_name("child/examples/other.cs").is_err());
                let docs = scratch.path().join("Reader/docs");
                archive.extract(&docs)?;
                assert_eq!(fs::read_to_string(docs.join("docs/index.md"))?, text);
                let reader = Session::open(Mode::Reader, &docs)?;
                assert_eq!(reader.initial["pages"].as_array().unwrap().len(), 2);
                assert!(reader.output().join("plugin/index.html").is_file());
            }
        }
        assert_eq!(fs::read_to_string(root.join("tora.yml"))?, cfg);
        assert_eq!(fs::read_to_string(root.join("docs/index.md"))?, text);
        Ok(())
    }

    #[test]
    fn loose_notes_and_wiki_links_are_normalized_in_scratch_only() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let docs = tmp.path().join("docs");
        fs::create_dir(&docs)?;
        let original = "---\ncustom: title\n---\n# 내 문서\n\n[[시작하기|다음 페이지]]";
        fs::write(docs.join("index.md"), original)?;
        fs::write(docs.join("시작하기.md"), "# 시작하기\n\n**저장**")?;
        let reader = Session::open(Mode::Reader, &docs)?;
        assert!(reader.root.starts_with(reader._temp.path().canonicalize()?));
        let html = fs::read_to_string(reader.output().join("index.html"))?;
        assert!(html.contains(">다음 페이지</a>"));
        assert_eq!(fs::read_to_string(docs.join("index.md"))?, original);
        assert!(!docs.join("tora.yml").exists());
        Ok(())
    }
}
