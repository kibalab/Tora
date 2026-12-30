use super::*;
use crate::discovery::Discovery;
use crate::project::Site;
use std::{collections::BTreeMap, fmt::Write};

#[derive(Default, Clone)]
pub struct Options {
    pub plugins: Vec<BuildPlugin>,
    pub help: bool,
    pub mdx: bool,
    pub studio: bool,
    pub downloads: bool,
    /// Replace a single source without touching the backing store.
    pub draft: Option<(String, String)>,
    /// Validate proposed settings before committing editor changes.
    pub settings: Option<String>,
    pub url: Option<String>,
}
#[derive(Default)]
pub struct Output {
    pub files: Files,
    pub pages: Vec<V>,
    pub reader: V,
    pub draft: V,
    pub media: BTreeMap<String, String>,
    pub projects: Vec<String>,
}

fn info(p: &V, q: &V, help: bool) -> V {
    omit_null(
        json!({"id":q["id"],"sidebar":q["f"]["sidebar"],"toc":q["f"]["toc"],"area":q["area"],"title":q["title"],"description":q["description"],"group":q["group"],"navPath":q["navPath"],"url":relative(s(&p["url"]),s(&q["url"]),help),"axes":keys(&q["used"]).collect::<Vec<_>>(),"locale":q["locale"],"edition":q["edition"]}),
    )
}
fn variants(site: &Site, p: &V, help: bool, key: &str) -> V {
    let other = if key == "locale" { "edition" } else { "locale" };
    let entries = &site.c[format!("{key}s")];
    V::Array(keys(entries).filter_map(|id|{
  let q=site.pages.iter().find(|q|q[key]==id&&q[other]==p[other]&&q["id"]==p["id"])?;
  let active=q["url"]==p["url"];
  let sections=(key=="locale"&&!active).then(||keys(&p["anchors"]).filter(|a|q["anchors"].get(*a).is_some()).collect::<Vec<_>>());
  Some(omit_null(json!({"id":id,"label":entries[id]["label"],"url":relative(s(&p["url"]),s(&q["url"]),help),"axes":keys(&q["used"]).collect::<Vec<_>>(),"active":active,"sections":sections})))
 }).collect())
}
fn git_links(g: &V, p: &V) -> V {
    let Some(repo) = g["repo"].as_str() else {
        return V::Null;
    };
    let branch = encode(g["ref"].as_str().unwrap_or("main"));
    let path = s(&p["relative"])
        .split('/')
        .map(encode)
        .collect::<Vec<_>>()
        .join("/");
    json!({"edit":format!("{repo}/edit/{branch}/{path}"),"history":format!("{repo}/commits/{branch}/{path}"),"issue":format!("{repo}/issues/new?title={}",encode(s(&p["title"])))})
}
fn projects(menu: &[&Site], site: &Site, p: &V, help: bool) -> V {
    if menu.len() < 2 {
        return V::Null;
    }
    let from = join(&site.slug, s(&p["url"]));
    V::Array(menu.iter().map(|target|{
   let active=site.root==target.root;
   let edition=if active{&p["edition"]}else{&target.c["edition"]};
   let home=target.pages.iter().find(|q|q["locale"]==p["locale"]&&q["id"]==target.home()["id"]&&q["edition"]==*edition).unwrap_or_else(||target.home());
   json!({"label":target.label,"active":active,"url":relative(&from,&join(&target.slug,s(&home["url"])),help)})
 }).collect())
}
struct Context<'a> {
    project: &'a Site,
    menu: &'a [&'a Site],
    opts: &'a Options,
    discovery: Option<&'a Discovery>,
}
impl Context<'_> {
    fn data(&self, list: &[&V], nav: &[&V], p: &V, logo: &str) -> Result<V> {
        let site = self.project;
        let c = &site.c;
        let opts = self.opts;
        let help = opts.help;
        let url = s(&p["url"]);
        let locale = s(&p["locale"]);
        let edition = s(&p["edition"]);
        let link = |q: &V| relative(url, s(&q["url"]), help);
        let base = relative(url, "index.html", false);
        let home = list
            .iter()
            .find(|q| q["id"] == site.home()["id"])
            .copied()
            .unwrap_or(list[0]);
        let mut areas = vec![];
        for a in array(&c["areas"]) {
            if !list.iter().any(|q| q["area"] == a["home"]) {
                continue;
            }
            let start = list
                .iter()
                .find(|q| q["area"] == a["home"] && q["id"] == a["home"])
                .ok_or_else(|| format!("Missing area home {} in {locale}", a["home"]))?;
            areas.push(json!({"label":a["labels"][locale].as_str().unwrap_or(s(&a["label"])),"url":link(start),"active":p["area"]==a["home"]}));
        }
        let public = opts.draft.is_none() && !help;
        let logo = if c["logo"] == "tora" {
            Some("tora".into())
        } else if logo.is_empty() {
            None
        } else {
            Some(format!("{base}{logo}"))
        };
        let lang = if locale != "und" {
            locale
        } else if c["locale"] == "und" {
            "ko"
        } else {
            s(&c["locale"])
        };
        let meta = omit_null(json!({
          "title":c["title"],"studio":(public&&opts.studio).then_some(true),"downloads":(public&&opts.downloads).then_some(true),
          "logo":logo,"areas":(areas.len()>1).then_some(areas),"docsLabel":c["docsLabel"].as_str().or_else(||c["docsLabel"][locale].as_str()),
          "description":c["description"],"accent":c["accent"],"base":base,"id":site.id,
          "storageEdition":c["editions"][edition]["storageId"].as_str().unwrap_or(edition),"lang":lang,"home":link(home),
          "projects":projects(self.menu,site,p,help),"wikiBase":(!site.slug.is_empty()).then(||format!("{base}../")),"git":git_links(&c["git"],p)
        }));
        let nav: Vec<_> = nav
            .iter()
            .map(|q| {
                let mut item = info(p, q, help);
                if q["locale"] != locale {
                    item["title"] = json!(format!(
                        "{} · {}",
                        s(&q["title"]),
                        s(&c["locales"][s(&c["locale"])]["label"])
                    ));
                }
                item
            })
            .collect();
        Ok(
            json!({"site":meta,"page":info(p,p,help),"pages":nav,"headings":p["headings"],"locales":variants(site,p,help,"locale"),
    "editions":variants(site,p,help,"edition"),"axes":c["axes"],"aliases":array(&c["aliases"])}),
        )
    }
    fn render(&self, src: &dyn Source, result: &mut Output, reader: &mut Vec<V>) -> Result<()> {
        let site = self.project;
        let c = &site.c;
        let opts = self.opts;
        let help = opts.help;
        let draft = opts.draft.as_ref();
        let mut files = Files::new();
        let mut media = BTreeMap::new();
        let mut helps = json!({});
        let mut report = vec![];
        let mut lists: BTreeMap<(&str, &str), Vec<&V>> = BTreeMap::new();
        let mut logo = String::new();
        if let Some(name) = c["logo"].as_str().filter(|s| *s != "tora") {
            let file = join(&site.root, name);
            logo = format!(
                "assets/logo-{}.{}",
                hash(src.read(&file)?),
                name.rsplit('.').next().unwrap().to_lowercase()
            );
            media.insert(logo.clone(), file);
        }
        let favicon = if c["logo"] == "tora" {
            let art = assets::favicon();
            let path = format!("assets/tora-{}.svg", hash(&art));
            files.insert(path.clone(), art.into_bytes());
            path
        } else {
            logo.clone()
        };
        let js = assets::add(&mut files, "reader", "js");
        let css = assets::add(&mut files, "style", "css");
        let pre = assets::add(&mut files, "appearance", "js");
        let mut html = BTreeMap::new();
        for p in &site.pages {
            let url = s(&p["url"]);
            let edition = s(&p["edition"]);
            let locale = s(&p["locale"]);
            html.insert(url, project::resolve(src, site, p, &mut media, help)?);
            lists.entry((edition, locale)).or_default().push(p);
            let mut page = json!({"id":p["id"],"locale":locale,"edition":edition,"url":url,"sections":array(&p["headings"]).iter().map(|h|&h["id"]).collect::<Vec<_>>()});
            report.push(page.clone());
            page["url"] = json!(join(&site.slug, url));
            result.pages.push(page);
            if draft.is_some() {
                result.draft["pages"][url] = p["relative"].clone()
            }
            for key in keys(&p["f"]["help"]) {
                let id = s(&p["f"]["help"][key]);
                let name = if site.primary(p) {
                    key.into()
                } else {
                    format!("{edition}/{locale}/{key}")
                };
                if !safe_part(key, false)
                    || helps.get(&name).is_some()
                    || p["anchors"].get(id).is_none()
                {
                    return Err(format!("{}: invalid help id {name}", s(&p["file"])));
                }
                helps[name] = json!(format!("{url}#{id}"));
            }
            if opts.help && draft.is_none() {
                let text = array(&p["records"])
                    .iter()
                    .map(|r| {
                        ["label", "body", "code"]
                            .iter()
                            .map(|&k| s(&r[k]))
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                reader.push(json!({"url":join(&site.slug,url),"id":p["id"],"locale":locale,"edition":edition,"title":p["title"],"group":p["group"],"text":text}))
            }
        }
        if draft.is_some() {
            result.media = media
        } else {
            for (dest, file) in media {
                files.insert(dest, src.read(&file)?);
            }
        }
        for ((edition, locale), list) in lists {
            if draft.is_some_and(|d| !list.iter().any(|p| p["file"] == d.0)) {
                continue;
            }
            let mut index = vec![];
            for p in &list {
                for record in array(&p["records"]) {
                    let href = clean(s(&p["url"]), help);
                    let mut row = json!({"id":p["id"],"title":p["title"],"group":p["group"],"description":p["description"],
         "url":if href.is_empty(){"./"}else{href},"aliases":array(&p["f"]["aliases"]),"kind":p["f"]["kind"].as_str().unwrap_or("guide"),
         "locale":p["locale"],"edition":edition,"symbols":[]});
                    row.as_object_mut()
                        .unwrap()
                        .extend(record.as_object().unwrap().clone());
                    index.push(row)
                }
            }
            let payload = format!("window.__KD_INDEX={};", script_json(&V::Array(index)));
            let idx = format!("assets/search-{}.js", hash(&payload));
            files.insert(idx.clone(), payload.into_bytes());
            let nav = navigation::catalog(&list, &site.pages, edition, locale, s(&c["locale"]));
            for p in &list {
                let url = s(&p["url"]);
                if let Some(d) = draft {
                    if p["file"] != d.0 {
                        continue;
                    }
                    result.draft["live"] = p["live"].clone();
                    result.draft["url"] = json!(url)
                }
                let data = self.data(&list, &nav, p, &logo)?;
                let meta = &data["site"];
                let base = s(&meta["base"]);
                let controls = keys(&p["used"])
                    .filter(|key| c["axes"][key]["scope"] != "block")
                    .map(|key| format!("<div data-control=\"{key}\" hidden></div>"))
                    .collect::<String>();
                let mut extras = String::new();
                for (key, kind) in [
                    ("tutorial", "tutorial"),
                    ("components", "components"),
                    ("apiDemo", "api-demo"),
                    ("diagrams", "diagrams"),
                ] {
                    if p[key] != true && s(&p[key]).is_empty() {
                        continue;
                    }
                    let style = assets::add(&mut files, kind, "css");
                    let script = assets::add(&mut files, kind, "js");
                    write!(extras,r#"<link rel="stylesheet" href="{base}{style}"><script defer src="{base}{script}"></script>"#).unwrap();
                }
                let body = theme::render(&data, &html[url], &controls);
                let version = if edition == "current" {
                    ""
                } else {
                    s(&c["editions"][edition]["label"])
                };
                let title = discovery::title(p, meta, version);
                let description = discovery::description(p, c);
                let metas = if let Some(web) = self.discovery {
                    web.entry(site, p)?
                        .head(web, &data, &title, &description, version)
                } else {
                    String::new()
                };
                let icon = if favicon.is_empty() {
                    // A wiki on a subpath must not request the host's /favicon.ico.
                    r#"<link rel="icon" href="data:,">"#.to_owned()
                } else {
                    format!(r#"<link rel="icon" href="{base}{favicon}">"#)
                };
                let accent = c["accent"]
                    .as_str()
                    .map(|color| format!("<style>:root{{--brand:{color}}}</style>"))
                    .unwrap_or_default();
                let document = format!(
                    r#"<!doctype html>
<html lang="{}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{}</title>
{icon}
<meta name="description" content="{}">{metas}
<script src="{base}{pre}"></script><link rel="stylesheet" href="{base}{css}">
{accent}
<script defer src="{base}{idx}"></script><script defer src="{base}{js}"></script>{extras}</head>
<body>{body}<script id="kd-data" type="application/json">{}</script></body></html>"#,
                    esc(s(&p["locale"])),
                    esc(&title),
                    esc(&description),
                    script_json(&data)
                );
                files.insert(url.into(), document.into_bytes());
            }
        }
        if draft.is_none() {
            let mut redirects = c["redirects"].as_object().cloned().unwrap_or_default();
            if site.home()["url"] != "index.html" {
                redirects.insert("index".into(), site.home()["id"].clone());
            }
            for (key, id) in redirects {
                let path = if key == "index" {
                    "index.html".to_string()
                } else {
                    format!("{key}/index.html")
                };
                let q = site
                    .pages
                    .iter()
                    .find(|q| q["id"] == id && site.primary(q))
                    .filter(|_| safe_part(&key, true) && !files.contains_key(&path))
                    .ok_or_else(|| format!("invalid redirect {key}"))?;
                let url = esc(&relative(&path, s(&q["url"]), help));
                files.insert(path,format!(r#"<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0;url={url}"><title>{}</title><a href="{url}">{}</a>"#,esc(s(&q["title"])),esc(s(&q["title"]))).into_bytes());
            }
            files.insert(
                "help-map.json".into(),
                script_json(&json!({"fallback":site.home()["url"],"topics":helps})).into_bytes(),
            );
            files.insert(
                "pages.json".into(),
                script_json(&V::Array(report)).into_bytes(),
            );
        }
        for (name, bytes) in files {
            result.files.insert(join(&site.slug, &name), bytes);
        }
        Ok(())
    }
}
pub fn compile(src: &dyn Source, opts: &Options) -> Result<Output> {
    plugin::validate(&opts.plugins)?;
    let main = match &opts.settings {
        Some(value) => config(value)?,
        None => src.settings("")?,
    };
    let mut sites = vec![project::read(src, "", main, &V::Null, opts)?];
    if opts.draft.is_none() {
        let children = sites[0].c["projects"].clone();
        for entry in array(&children) {
            let root = s(&entry["path"]);
            let cfg = src.settings(root)?;
            if !array(&cfg["projects"]).is_empty() {
                return Err(format!("{root}: declare all projects in the root tora.yml"));
            }
            let child = project::read(src, root, cfg, entry, opts)?;
            if sites.iter().any(|p| p.id == child.id) {
                return Err(format!("{root}: duplicate project id {}", child.id));
            }
            if sites.iter().any(|p| p.label == child.label) {
                return Err(format!("{root}: duplicate project label {}", child.label));
            }
            sites.push(child);
        }
    }
    let main = &sites[0];
    let c = &main.c;
    let mut menu: Vec<_> = sites.iter().skip(1).collect();
    menu.insert(
        (c["projectPosition"].as_u64().unwrap_or(0) as usize).min(menu.len()),
        main,
    );
    let web = if opts.help || opts.draft.is_some() {
        None
    } else {
        opts.url
            .as_deref()
            .or(c["url"].as_str())
            .map(|url| Discovery::new(url, s(&c["title"])))
            .transpose()?
    };
    let mut result = Output::default();
    result.files.insert(
        "assets/tora-license.txt".into(),
        concat!(
            include_str!("../../../LICENSE"),
            "\n",
            include_str!("../../../NOTICE.md")
        )
        .as_bytes()
        .to_vec(),
    );
    let mut reader = vec![];
    for site in &sites {
        if !site.slug.is_empty()
            && result.files.keys().any(|path| {
                path.split('/').next().unwrap().to_lowercase() == site.slug.to_lowercase()
            })
        {
            return Err(format!(
                "Project slug conflicts with existing output: {}",
                site.slug
            ));
        }
        result.projects.push(site.root.clone());
        Context {
            project: site,
            menu: &menu,
            opts,
            discovery: web.as_ref(),
        }
        .render(src, &mut result, &mut reader)?;
    }
    if opts.draft.is_some() && result.draft["url"].is_null() {
        return Err("Document is outside the configured editions or languages".into());
    }
    if let Some(web) = web {
        web.files(&sites, &mut result.files)?
    }
    if opts.help && opts.draft.is_none() {
        reader.sort_by_key(|p| {
            if p["url"] == main.home()["url"] {
                0
            } else if p["locale"] != c["locale"] {
                3
            } else if p["edition"] != c["edition"] {
                2
            } else {
                1
            }
        });
        result.reader =
            json!({"title":c["title"],"locale":c["locale"],"edition":c["edition"],"pages":reader})
    }
    Ok(result)
}
#[cfg(not(target_arch = "wasm32"))]
pub fn build(root: &std::path::Path, out: &std::path::Path, opts: &Options) -> Result<Output> {
    let src = Disk::new(root)?;
    let result = compile(&src, opts)?;
    let roots: Vec<_> = result
        .projects
        .iter()
        .map(|name| src.root().join(name))
        .collect();
    publish(out, &roots, &result.files)?;
    Ok(result)
}
