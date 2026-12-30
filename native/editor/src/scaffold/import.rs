use super::*;
use crate::disk::kind;
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use pulldown_cmark::{Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};
use std::{collections::BTreeSet, fs, ops::Range};

fn hidden(part: &str) -> bool {
    part.starts_with('.') || part.eq_ignore_ascii_case("node_modules")
}
fn extension(path: &str) -> String {
    path.rsplit_once('.')
        .map_or(String::new(), |(_, ext)| ext.to_ascii_lowercase())
}
fn filename(path: &Path) -> Result<&str> {
    path.file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(Error::invalid_file)
}
fn collect(root: &Path, dir: &str, files: &mut Vec<String>) -> Result<()> {
    let mut names = fs::read_dir(root.join(dir))?
        .map(|e| e.map(|v| v.path()))
        .collect::<io::Result<Vec<_>>>()?;
    names.sort();
    for path in names {
        let item = filename(&path)?;
        if hidden(item) {
            continue;
        }
        let rel = join(dir, item);
        match kind(&path)? {
            Some(Kind::Directory) => collect(root, &rel, files)?,
            Some(Kind::File) if extension(item) == "md" => files.push(rel),
            Some(Kind::Other) => {
                return Err(Error::bad(format!(
                    "심볼릭 링크를 사용할 수 없습니다. {}",
                    path.display()
                )))
            }
            _ => {}
        }
    }
    Ok(())
}

fn home(all: &[String]) -> Option<String> {
    for candidate in ["index.md", "readme.md"] {
        if let Some(file) = all.iter().find(|p| p.eq_ignore_ascii_case(candidate)) {
            return Some(file.clone());
        }
    }
    if all.len() == 1 && !all[0].contains('/') {
        Some(all[0].clone())
    } else {
        None
    }
}
fn folder(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}
fn encode(file: &str) -> String {
    const URL: &percent_encoding::AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~')
        .remove(b'/');
    utf8_percent_encode(file, URL).to_string()
}
fn relative(dir: &str, to: &str) -> String {
    let a: Vec<_> = dir.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<_> = to.split('/').collect();
    let same = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
    "../".repeat(a.len() - same) + &encode(&b[same..].join("/"))
}

struct Import {
    root: PathBuf,
    home: Option<String>,
    pages: Vec<String>,
    seen: BTreeSet<String>,
    assets: BTreeSet<String>,
}
impl Import {
    fn output(&self, file: &str) -> String {
        if self.home.as_deref() == Some(file) {
            "index.md".to_owned()
        } else {
            format!("{}.md", &file[..file.len() - 3])
        }
    }
    fn file(&self, path: &str) -> Result<PathBuf> {
        if path.contains(['\\', ':', '\0'])
            || path
                .split('/')
                .any(|s| s.is_empty() || hidden(s) || device_name(s))
        {
            return Err(Error::bad(format!(
                "원본 폴더 밖이나 숨겨진 경로를 참조합니다. {path}"
            )));
        }
        let target = local_path(&self.root.join(path))?;
        if !target.starts_with(&self.root) || kind(&target)? != Some(Kind::File) {
            return Err(Error::bad(format!(
                "연결된 파일을 찾을 수 없습니다. {path}"
            )));
        }
        Ok(target)
    }
    fn data(&mut self, dir: &str, name: &str) -> Result<String> {
        let key = name.strip_prefix("./").unwrap_or(name);
        if !safe_part(key, true) {
            return Err(Error::bad(format!(
                "연결된 자료의 상대 경로를 확인하세요. {name}"
            )));
        }
        let path = join(dir, key);
        self.file(&path)?;
        self.assets.insert(path.clone());
        Ok(path)
    }
    fn directive(&mut self, dir: &str, line: &str) -> Result<()> {
        let Some((key, file)) = line
            .strip_prefix(":::")
            .and_then(|s| s.split_once(char::is_whitespace))
        else {
            return Ok(());
        };
        if !matches!(
            key,
            "commands" | "settings" | "openapi" | "artifacts" | "install" | "snippet"
        ) {
            return Ok(());
        }
        if key == "snippet" {
            for source in tora_core::snippet_paths(file.trim()).map_err(Error::bad)? {
                if source.starts_with('@') {
                    return Err(Error::bad("공유 자료와 등록된 소스를 사용하는 문서는 tora.yml이 있는 위키 폴더에서 여세요."));
                }
                self.data(dir, source)?;
            }
            return Ok(());
        }
        let path = self.data(dir, file.trim())?;
        if key == "artifacts" {
            let manifest = self.file(&path)?;
            if !matches!(extension(&path).as_str(), "json" | "yaml" | "yml")
                || manifest.metadata()?.len() > 512 * 1024
            {
                return Err(Error::bad(
                    "배포 목록은 512 KiB 이하의 YAML 또는 JSON 파일이어야 합니다.",
                ));
            }
            let data = tora_core::yaml(&fs::read_to_string(manifest)?, &path)?;
            for row in data["artifacts"].as_array().into_iter().flatten() {
                self.data(
                    folder(&path),
                    row["file"].as_str().ok_or_else(Error::invalid_file)?,
                )?;
            }
        }
        Ok(())
    }
    fn follow(&mut self, page: &str, href: &str) -> Result<Option<String>> {
        let lower = href.to_ascii_lowercase();
        if href.is_empty()
            || ["https:", "http:", "mailto:", "tel:", "//", "#", "?"]
                .iter()
                .any(|prefix| lower.starts_with(prefix))
        {
            return Ok(None);
        }
        let cutoff = href.find(['?', '#']).unwrap_or(href.len());
        let raw = percent_decode_str(&href[..cutoff])
            .decode_utf8()
            .map_err(|_| Error::invalid_file())?;
        let mut parts: Vec<_> = folder(page).split('/').filter(|s| !s.is_empty()).collect();
        for part in raw.split('/') {
            match part {
                "." => {}
                ".." if parts.pop().is_some() => {}
                _ if part.is_empty() || hidden(part) => {
                    return Err(Error::bad(format!(
                        "{page} · 원본 폴더 밖이나 숨겨진 경로를 참조합니다. {raw}"
                    )))
                }
                _ => parts.push(part),
            }
        }
        let rel = parts.join("/");
        self.file(&rel)?;
        match extension(&rel).as_str() {
            "md" => {
                let output = self.output(&rel);
                if self.seen.insert(rel.clone()) {
                    self.pages.push(rel.clone());
                }
                if output != rel {
                    return Ok(Some(relative(folder(page), &output) + &href[cutoff..]));
                }
            }
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "avif" | "ico" | "pdf" | "mp4"
            | "webm" | "txt" | "zip" => {
                self.assets.insert(rel);
            }
            _ => return Err(Error::bad(format!("지원하지 않는 첨부 파일입니다. {raw}"))),
        }
        Ok(None)
    }

    fn page(&mut self, page: &str, index: usize) -> Result<String> {
        let raw = fs::read_to_string(self.file(page)?)?;
        let source = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        let (header, body) = front_matter(source)?;
        let front = tora_core::yaml(header, page)?;
        if let Some(data) = front.get("apiDemo") {
            self.data(folder(page), data.as_str().ok_or_else(Error::invalid_file)?)?;
        }
        let mut edits = BTreeMap::new();
        let mut title = false;
        let mut in_code = false;
        let mut tokens =
            Parser::new_ext(body, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH)
                .into_offset_iter();
        while let Some((event, span)) = tokens.next() {
            match event {
                Event::Start(Tag::Heading {
                    level: HeadingLevel::H1,
                    ..
                }) => title = true,
                Event::Start(Tag::CodeBlock(_)) => in_code = true,
                Event::End(TagEnd::CodeBlock) => in_code = false,
                Event::Text(_) if !in_code => {
                    if (span.start == 0 || body[..span.start].ends_with('\n'))
                        && body[span.start..].starts_with(":::")
                    {
                        if let Some(line) = body[span.start..].lines().next() {
                            self.directive(folder(page), line)?;
                        }
                    }
                }
                Event::Start(
                    Tag::Link {
                        link_type,
                        dest_url,
                        id,
                        ..
                    }
                    | Tag::Image {
                        link_type,
                        dest_url,
                        id,
                        ..
                    },
                ) => {
                    let Some(moved) = self.follow(page, &dest_url)? else {
                        continue;
                    };
                    let (range, marker) = if link_type == LinkType::Inline {
                        (span, "](")
                    } else {
                        let reference = tokens
                            .reference_definitions()
                            .get(&id)
                            .ok_or_else(Error::invalid_file)?;
                        (reference.span.clone(), "]:")
                    };
                    let start = destination_range(body, range, marker, &dest_url)?;
                    edits.insert(start.start, (start.end, moved));
                }
                _ => {}
            }
        }
        let mut additions = json!({});
        let output = self.output(page);
        if !safe_part(&output[..output.len() - 3], true) {
            for k in ["id", "slug"] {
                if front.get(k).is_none() {
                    additions[k] = json!(format!("import-{index}"));
                }
            }
        }
        if !title && front["title"].is_null() {
            additions["title"] = json!(name(page).rsplit_once('.').unwrap().0);
        }
        let mut result = if additions == json!({}) {
            source[..source.len() - body.len()].to_owned()
        } else {
            let extra = serde_yaml_ng::to_string(&additions).map_err(|e| e.to_string())?;
            format!("---\n{extra}{header}---\n")
        };
        let mut cursor = 0;
        for (start, (end, value)) in edits {
            if start < cursor {
                return Err(Error::invalid_file());
            }
            result.push_str(&body[cursor..start]);
            result.push_str(&value);
            cursor = end;
        }
        result.push_str(&body[cursor..]);
        Ok(result)
    }
}

fn front_matter(source: &str) -> Result<(&str, &str)> {
    let Some(after) = source
        .strip_prefix("---\n")
        .or_else(|| source.strip_prefix("---\r\n"))
    else {
        return Ok(("", source));
    };
    let mut header = 0;
    for line in after.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            return Ok((&after[..header], &after[header + line.len()..]));
        }
        header += line.len();
    }
    Err(Error::bad("문서 머리말을 닫아 주세요."))
}

// Only rewrite destinations emitted by the actual Markdown parser. Reference
// definitions can be used repeatedly and are edited once by source offset.
fn destination_range(
    body: &str,
    range: Range<usize>,
    marker: &str,
    href: &str,
) -> Result<Range<usize>> {
    for (i, _) in body[range.clone()].rmatch_indices(marker) {
        let candidate = body[range.start + i + marker.len()..range.end].trim_start();
        let angle = candidate.starts_with('<');
        let start = range.end - candidate.len() + usize::from(angle);
        if body[start..range.end].starts_with(href) {
            return Ok(start..start + href.len());
        }
    }
    Err(Error::bad(format!(
        "연결된 문서 경로를 변경할 수 없습니다. {href}"
    )))
}
fn insert(files: &mut Files, path: &str, data: Vec<u8>) -> Result<()> {
    let path = join("docs", path);
    if files.contains_key(&path) {
        return Err(Error::bad(format!("가져올 파일 이름이 중복됩니다. {path}")));
    }
    files.insert(path, data);
    Ok(())
}

pub(super) fn markdown(files: &mut Files, from: &Path, title: &str) -> Result<(usize, usize)> {
    let origin = local_path(from)?;
    let mut pages = vec![];
    let root = match kind(&origin)? {
        Some(Kind::Directory) => {
            collect(&origin, "", &mut pages)?;
            origin
        }
        Some(Kind::File) if extension(filename(&origin)?) == "md" => {
            pages.push(filename(&origin)?.to_owned());
            origin
                .parent()
                .ok_or_else(Error::missing_folder)?
                .to_path_buf()
        }
        _ => return Err(Error::bad("Markdown 파일(.md)이나 문서 폴더를 선택하세요.")),
    };
    if pages.is_empty() {
        return Err(Error::bad("가져올 Markdown 파일(.md)이 없습니다."));
    }
    let mut graph = Import {
        root,
        home: home(&pages),
        seen: pages.iter().cloned().collect(),
        pages,
        assets: BTreeSet::new(),
    };
    let mut index = 0;
    while let Some(path) = graph.pages.get(index).cloned() {
        index += 1;
        let data = graph.page(&path, index)?;
        insert(files, &graph.output(&path), data.into_bytes())?;
    }
    if graph.home.is_none() {
        let settings =
            serde_yaml_ng::to_string(&json!({"title":title})).map_err(|e| e.to_string())?;
        let mut links = format!("---\n{settings}---\n\n");
        for page in &graph.pages {
            let path = graph.output(page);
            let label = templates::literal(&path[..path.len() - 3]);
            links.push_str(&format!("- [{label}](./{})\n", encode(&path)));
        }
        insert(files, "index.md", links.into_bytes())?;
    }
    for path in &graph.assets {
        insert(files, path, fs::read(graph.file(path)?)?)?;
    }
    Ok((graph.pages.len(), graph.assets.len()))
}
