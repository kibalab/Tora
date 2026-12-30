use super::*;
use std::collections::{BTreeMap, HashSet};
pub struct Site {
    pub root: String,
    pub slug: String,
    pub id: String,
    pub label: String,
    pub c: V,
    pub pages: Vec<V>,
    pub home: usize,
}
impl Site {
    pub fn home(&self) -> &V {
        &self.pages[self.home]
    }
    pub fn primary(&self, p: &V) -> bool {
        p["edition"] == self.c["edition"] && p["locale"] == self.c["locale"]
    }
}

pub fn metadata<'a>(source: &'a str, file: &str) -> Result<(V, usize, &'a str)> {
    if let Some(content) = source.strip_prefix("---\n") {
        let mut len = 4;
        let mut offset = 1;
        for line in content.split_inclusive('\n') {
            let end = len;
            len += line.len();
            offset += usize::from(line.ends_with('\n'));
            if line.trim_end_matches('\n') == "---" {
                let f = yaml(&source[4..end], file)?;
                if !f.is_object() {
                    return Err(format!("{file}:1 expected front matter map"));
                }
                return Ok((f, offset, &source[len..]));
            }
        }
        return Err(format!("{file}:1 unclosed front matter"));
    }
    Ok((json!({}), 0, source))
}
fn add_entries(p: &mut V, entries: Vec<V>, heading: bool) -> Result<()> {
    for mut record in entries {
        let id = s(&record["section"]).to_string();
        if p["anchors"].get(&id).is_some() {
            return Err(format!("{}: duplicate API section {id}", s(&p["file"])));
        }
        let mut h = json!({"id":id,"label":record["label"],"when":{}});
        if heading {
            h["level"] = json!(3);
            p["headings"].as_array_mut().unwrap().push(h.clone())
        }
        p["anchors"][&id] = h;
        record["when"] = json!({});
        record["code"] = json!("");
        p["records"].as_array_mut().unwrap().push(record);
    }
    Ok(())
}

struct Tree<'a> {
    root: &'a str,
    folder: &'a str,
    locale: &'a str,
    edition: &'a str,
    prefix: &'a str,
    c: &'a V,
    models: &'a V,
}
impl Tree<'_> {
    fn read(
        &self,
        src: &dyn Source,
        file: &str,
        draft: Option<&str>,
        plugins: &[BuildPlugin],
    ) -> Result<V> {
        let Self {
            root,
            folder,
            locale,
            edition,
            prefix,
            c,
            models,
        } = *self;
        let raw = if let Some(d) = draft {
            d.to_string()
        } else {
            src.text(file)?
        };
        let source = raw
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let (mut front, offset, body) = metadata(&source, file)?;
        let rel = &file[folder.len() + 1..];
        let key = rel.rsplit_once('.').unwrap().0;
        let page_id = front.get("id").map_or(key, s).to_owned();
        let id = page_id.as_str();
        let slug = front.get("slug").map_or(key, s);
        if !safe_part(id, true) || !safe_part(slug, true) {
            return Err(format!("{file}: invalid page id/slug"));
        }
        let suffix = if slug == "index" || slug.ends_with("/index") {
            ".html"
        } else {
            "/index.html"
        };
        let url = join(prefix, &format!("{slug}{suffix}"));
        let mut body = if file.ends_with(".mdx") {
            authoring::prepare(body, file, offset)?
        } else {
            body.into()
        };
        let context = Document {
            file: &file[if root.is_empty() { 0 } else { root.len() + 1 }..],
            id,
            locale,
            edition,
        };
        for plugin in plugins {
            body = plugin.apply(&body, &context, offset)?
        }
        let expanded = extensions::expand(src, folder, file, &body, offset, locale, (root, c))?;
        let prepared = panels::prepare(
            &components::Context {
                src,
                root,
                folder,
                file,
                locale,
            },
            models,
            &expanded.text,
            offset,
            &mut front,
        )?;
        let has_components = !prepared.slots.is_empty();
        let mut page = tora_markdown::render_prepared(
            tora_markdown::Input {
                source: &source,
                body: &prepared.text,
                file,
                offset,
                config: c,
                front: &front,
                locale,
                draft: draft.is_some(),
            },
            prepared.slots,
            &body,
            &expanded.generated,
        )?;
        if prepared.diagrams {
            page["diagrams"] = json!(true);
        }
        if has_components {
            page["components"] = json!(true);
        }
        let area = array(&c["areas"])
            .iter()
            .find(|v| {
                array(&v["folders"])
                    .iter()
                    .any(|x| x == rel.split('/').next().unwrap())
            })
            .unwrap_or(&c["areas"][0]);
        let tutorial = tutorial::render(&front["tutorial"], locale)
            .map_err(|e| format!("{file}: tutorial.{e}"))?;
        let (demo, entries) = api_demo::render(src, folder, file, &front["apiDemo"], locale)?;
        let extra = json!({"file":file,"relative":&file[if root.is_empty(){0}else{root.len()+1}..],"folder":folder,"locale":locale,"edition":edition,"id":id,"url":url,"f":front,"area":area["home"],
    "description":s(&front["description"]),"group":s(&front["group"]),"order":front["order"].as_i64().unwrap_or(if key=="index"{0}else{100})});
        page.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        if !tutorial.is_empty() {
            let mut steps = vec![
                json!({"section":"kd-tutorial-title","label":front["tutorial"]["title"],"body":""}),
            ];
            steps.extend(array(&front["tutorial"]["steps"]).iter().map(|step|json!({"section":format!("kd-step-{}",s(&step["id"])),"label":step["title"],"body":""})));
            add_entries(&mut page, steps, false)?;
            page["tutorial"] = V::String(tutorial);
        }
        if !demo.is_empty() {
            add_entries(&mut page, entries, true)?;
            page["apiDemo"] = V::String(demo)
        }
        Ok(page)
    }
}

pub fn read(src: &dyn Source, root: &str, mut c: V, entry: &V, opts: &Options) -> Result<Site> {
    let models = components::registry(src, root, &c)?;
    let mut pages = vec![];
    let mut paths = HashSet::new();
    let mut ids = HashSet::new();
    for edition in keys(&c["editions"]) {
        let edition_root = if edition == c["edition"] {
            root.to_string()
        } else {
            join(root, &format!("editions/{edition}"))
        };
        for locale in keys(&c["locales"]) {
            let folder = join(
                &edition_root,
                &if locale == c["locale"] {
                    "docs".into()
                } else {
                    format!("translations/{locale}")
                },
            );
            let prefix = join(
                s(&c["editions"][edition]["prefix"]),
                s(&c["locales"][locale]["prefix"]),
            );
            let tree = Tree {
                root,
                folder: &folder,
                locale,
                edition,
                prefix: &prefix,
                c: &c,
                models: &models,
            };
            let start = pages.len();
            for file in src.documents(&folder)? {
                if file.ends_with(".mdx") && !opts.mdx {
                    continue;
                }
                let draft = opts
                    .draft
                    .as_ref()
                    .filter(|d| d.0 == file)
                    .map(|d| d.1.as_str());
                let p = tree.read(src, &file, draft, &opts.plugins)?;
                if !paths.insert(s(&p["url"]).to_lowercase())
                    || !ids.insert((edition, locale, s(&p["id"]).to_string()))
                {
                    return Err(format!(
                        "{file}: duplicate id or output {} {}",
                        s(&p["id"]),
                        s(&p["url"])
                    ));
                }
                pages.push(p);
            }
            navigation::assign(src, &folder, &mut pages[start..], opts.mdx)?;
        }
    }
    pages.sort_by_cached_key(|p| (p["order"].as_i64().unwrap(), s(&p["url"]).to_lowercase()));
    let home = pages
        .iter()
        .position(|p| {
            p["locale"] == c["locale"]
                && p["edition"] == c["edition"]
                && s(&p["url"])
                    == join(
                        &join(
                            s(&c["editions"][s(&c["edition"])]["prefix"]),
                            s(&c["locales"][s(&c["locale"])]["prefix"]),
                        ),
                        "index.html",
                    )
        })
        .ok_or_else(|| format!("{root}: docs/index.md required"))?;
    if c["title"].is_null() {
        c["title"] = pages[home]["title"].clone()
    }
    let label = entry["label"]
        .as_str()
        .unwrap_or(s(&c["title"]))
        .to_string();
    let id = c["id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map_or_else(|| hash(s(&c["title"])), String::from);
    Ok(Site {
        root: root.into(),
        slug: s(&entry["slug"]).into(),
        c,
        pages,
        home,
        label,
        id,
    })
}
fn decode(raw: &str) -> Result<String> {
    percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .map(|v| v.into_owned())
        .map_err(|e| e.to_string())
}
fn allowed_asset(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_lowercase().as_str(),
            "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "svg"
                | "avif"
                | "ico"
                | "pdf"
                | "mp4"
                | "webm"
                | "txt"
                | "zip"
        )
    })
}

pub fn resolve(
    src: &dyn Source,
    site: &Site,
    p: &V,
    media: &mut BTreeMap<String, String>,
    help: bool,
) -> Result<String> {
    let mut html = s(&p["html"]).to_string();
    let file = s(&p["file"]);
    let url = s(&p["url"]);
    for item in array(&p["links"]) {
        let href = s(&item["href"]);
        let attr = s(&item["attr"]);
        let fail = |msg: &str| format!("{file}:{} {msg} {href}", item["line"]);
        let (loc, anchor) = href.split_once('#').unwrap_or((href, ""));
        let (name, query) = loc.split_once('?').unwrap_or((loc, ""));
        let shared = name.strip_prefix("@shared/");
        let target = if let Some(path) = shared {
            let path = decode(path)?;
            if !source::valid(&path) || path.split('/').any(|p| p.starts_with('.')) {
                return Err(fail("invalid shared resource"));
            }
            join(&site.root, &format!("shared/{path}"))
        } else if name.is_empty() {
            file.to_string()
        } else {
            source::resolve(parent(file), &decode(name)?)
                .map_err(|_| fail("missing or invalid asset"))?
        };
        let mut download = String::new();
        let mut resolved = if let Some(dest) = site
            .pages
            .iter()
            .find(|v| v["file"] == target && attr == "href")
        {
            let section = &dest["anchors"][decode(anchor)?];
            if !anchor.is_empty() && section.is_null() {
                return Err(fail("missing section"));
            }
            let mut params: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
                .into_owned()
                .collect();
            for key in keys(&section["when"]) {
                let v = &section["when"][key];
                let vals = array(v);
                let chosen = params
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.as_str());
                if !chosen.is_some_and(|c| vals.iter().any(|x| x == c)) {
                    let value = vals.first().map_or_else(|| s(v), s);
                    let pos = params
                        .iter()
                        .position(|(k, _)| k == key)
                        .unwrap_or(params.len());
                    params.retain(|(k, _)| k != key);
                    params.insert(pos, (key.into(), value.into()));
                }
            }
            let mut page = if name.is_empty() {
                String::new()
            } else {
                relative(url, s(&dest["url"]), help)
            };
            if !params.is_empty() {
                page.push('?');
                page += &url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(params)
                    .finish()
            }
            page
        } else {
            let prefix = if shared.is_some() {
                join(&site.root, "shared")
            } else {
                s(&p["folder"]).to_string()
            };
            let rel = target
                .strip_prefix(&format!("{prefix}/"))
                .filter(|_| allowed_asset(&target) && src.exists(&target) && !name.is_empty())
                .ok_or_else(|| fail("missing or invalid asset"))?;
            let dest = if shared.is_some() {
                format!("shared/{rel}")
            } else {
                format!("media/{}/{}/{rel}", s(&p["edition"]), s(&p["locale"]))
            };
            if item["download"] == true {
                download = format!(" download=\"{}\"", esc(target.rsplit('/').next().unwrap()))
            }
            media.insert(dest.clone(), target);
            // The output file uses its original name. Escape each URL segment
            // again so a literal '#' or '%' in a tracked filename survives.
            let mut path = relative(url, &dest, true)
                .split('/')
                .map(encode)
                .collect::<Vec<_>>()
                .join("/");
            if !query.is_empty() {
                path.push('?');
                path.push_str(query);
            }
            path
        };
        if !anchor.is_empty() {
            resolved.push('#');
            resolved += anchor
        }
        html = html.replace(
            &format!("{attr}=\"{}\"", s(&item["token"])),
            &format!("{attr}=\"{}\"{download}", esc(&resolved)),
        );
    }
    html += s(&p["tutorial"]);
    html += s(&p["apiDemo"]);
    Ok(html)
}
