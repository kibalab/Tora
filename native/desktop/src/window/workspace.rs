use super::edit::Editor;
use super::*;

use url::Url;

#[derive(serde::Deserialize, Clone, Default)]
#[serde(default)]
struct Page {
    url: String,
    id: String,
    title: String,
    group: String,
    locale: String,
    edition: String,
    text: String,
}
pub(super) struct Workspace {
    pub(super) path: PathBuf,
    session: Session,
    // The compiler's read-only output root lives for exactly one session.
    output: PathBuf,
    editor: Option<Editor>,
    pages: Vec<Page>,
    selected: usize,
    article: Option<Article>,
    query: String,
    back: Vec<usize>,
    forward: Vec<usize>,
    anchor: Option<String>,
    last_title: String,
    reader: reader::Reader,
}

fn decoded(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}
pub(super) fn local_url(base: &str, link: &str) -> Option<(String, Option<String>)> {
    let mut origin = Url::parse("https://tora.invalid/").ok()?;
    origin.set_path(base);
    let url = origin.join(link).ok()?;
    if origin.origin() != url.origin() {
        return None;
    }
    let mut path = decoded(url.path().strip_prefix('/')?);
    if path.ends_with('/') || path.is_empty() {
        path.push_str("index.html")
    }
    if path.contains(['\\', ':', '\0']) || path.split('/').any(|x| x == ".." || x == ".") {
        return None;
    }
    Some((path, url.fragment().map(decoded)))
}
pub(super) fn open_web(link: &str) {
    if let Ok(url) = Url::parse(link) {
        if matches!(url.scheme(), "http" | "https")
            && confirm(&format!("기본 브라우저에서 여시겠어요?\n{url}"))
        {
            if let Err(error) = platform::open(url.as_str()) {
                MessageDialog::new()
                    .set_title("Tora")
                    .set_description(format!("기본 브라우저를 열지 못했습니다. {error}"))
                    .show();
            }
        }
    }
}
pub(super) enum Action {
    Stay,
    Home,
    Reload,
}
#[cfg(test)]
mod perf;
mod reader;
impl Workspace {
    pub(super) fn new(
        mode: Mode,
        path: PathBuf,
        mut session: Session,
        ctx: &egui::Context,
    ) -> Result<Self> {
        let pages: Vec<Page> = if mode == Mode::Reader {
            serde_json::from_value(session.initial["pages"].take())?
        } else {
            Vec::new()
        };
        let editor = if mode == Mode::Editor {
            {
                let mut edit = Editor::new(&session, ctx)?;
                if std::env::var_os("TORA_APP_CHECK").is_some() {
                    edit.layout = match std::env::var("TORA_CHECK_LAYOUT").as_deref() {
                        Ok("live") => 3,
                        Ok("preview") => 2,
                        Ok("source") => 1,
                        _ => 0,
                    };
                }
                Some(edit)
            }
        } else {
            None
        };
        let output = if mode == Mode::Reader {
            session.output().canonicalize()?
        } else {
            PathBuf::new()
        };
        let mut ws = Self {
            path,
            session,
            output,
            editor,
            pages,
            selected: 0,
            article: None,
            query: String::new(),
            back: Vec::new(),
            forward: Vec::new(),
            anchor: None,
            last_title: String::new(),
            reader: Default::default(),
        };
        if mode == Mode::Reader {
            ws.reader.init(&ws.path);
            ws.reader
                .load(&ws.output, &ws.pages[0].url, &mut ws.article)?;
        }
        Ok(ws)
    }
    pub(super) fn ready(&self) -> bool {
        self.editor
            .as_ref()
            .map_or_else(|| self.article.is_some(), Editor::ready)
    }
    pub(super) fn reader_title(&self) -> Option<&str> {
        self.pages.get(self.selected).map(|p| p.title.as_str())
    }
    pub(super) fn can_leave(&mut self) -> bool {
        self.editor
            .as_mut()
            .is_none_or(|e| e.can_leave(&self.session))
    }
    pub(super) fn view(
        &mut self,
        ctx: &egui::Context,
        sidebar: &mut bool,
        error: &mut String,
    ) -> Result<Action> {
        let mut action = Action::Stay;
        let title = if let Some(edit) = &mut self.editor {
            edit.tick(&self.session, ctx, error)?;
            super::header::show(
                ctx,
                edit,
                &self.session,
                sidebar,
                &mut self.query,
                &mut action,
                error,
            )?;
            format!(
                "{}{} · Tora Editor",
                if edit.dirty() { "• " } else { "" },
                edit.file
            )
        } else {
            self.reader_ui(ctx, &mut action)?;
            format!("{} · Tora Reader", self.article.as_ref().unwrap().title())
        };
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        Ok(action)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_links() {
        assert_eq!(
            local_url("start/index.html", "../a/%ED%95%9C.html#%EA%B0%80"),
            Some(("a/한.html".into(), Some("가".into())))
        );
        assert!(local_url("index.html", "file:///c:/a").is_none());
        assert!(local_url("index.html", "//external.example/page").is_none());
        assert!(local_url("index.html", "..%2fprivate").is_none());
    }
}
