//! Public metadata derives from the same language, edition and page selection
//! as the navigation. Offline and draft pages never advertise public URLs.
use super::*;
use crate::project::Site;
use std::fmt::Write;
use url::Url;

fn line(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn md(t: &str) -> String {
    let mut out = String::new();
    for ch in line(&t.replace(char::is_control, " ")).chars() {
        if "\\[]<>*_`~".contains(ch) {
            out.push('\\')
        }
        out.push(ch);
    }
    out
}
pub fn description(p: &V, c: &V) -> String {
    let summary = line(s(&p["description"]));
    if !summary.is_empty() {
        return summary;
    }
    let intro = line(s(&p["intro"]));
    if !intro.is_empty() {
        if intro.chars().count() <= 180 {
            return intro;
        }
        return format!(
            "{}…",
            intro.chars().take(179).collect::<String>().trim_end()
        );
    }
    let text = line(s(&c["description"]));
    if p["locale"] == c["locale"] && !text.is_empty() {
        text
    } else {
        line(s(&p["title"]))
    }
}
pub fn title(p: &V, site: &V, version: &str) -> String {
    let title = line(s(&p["title"]));
    let brand = line(s(&site["title"]));
    let label = if title == brand
        || title.starts_with(&format!("{brand} "))
        || title.ends_with(&format!(" {brand}"))
    {
        line(s(&site["docsLabel"]))
    } else {
        brand
    };
    let suffix = [if label == title { "" } else { &label }, version]
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if suffix.is_empty() {
        title
    } else {
        format!("{title} · {suffix}")
    }
}
fn language(id: &str) -> Option<String> {
    let mut parts = id.split('-');
    let base = parts.next()?.to_ascii_lowercase();
    if base == "und"
        || !(2..=3).contains(&base.len())
        || !base.bytes().all(|b| b.is_ascii_alphabetic())
    {
        return None;
    }
    let mut tag = base;
    for part in parts {
        if !(2..=8).contains(&part.len()) || !part.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        tag.push('-');
        match part.len() {
            2 => tag += &part.to_ascii_uppercase(),
            4 => {
                tag += &part[..1].to_ascii_uppercase();
                tag += &part[1..].to_ascii_lowercase()
            }
            _ => tag += &part.to_ascii_lowercase(),
        }
    }
    Some(tag)
}
fn public(p: &V, base: &Url) -> String {
    base.join(clean(s(&p["url"]), false)).unwrap().to_string()
}
pub struct Discovery {
    pub base: Url,
    pub title: String,
}
impl Discovery {
    pub fn new(base: &str, title: &str) -> Result<Self> {
        if !config::valid_public_url(base) {
            return Err("Expected an absolute public URL ending in / without credentials".into());
        }
        Ok(Self {
            base: Url::parse(base).map_err(|e| e.to_string())?,
            title: title.into(),
        })
    }
    fn project_url(&self, site: &Site) -> Url {
        if site.slug.is_empty() {
            self.base.clone()
        } else {
            self.base.join(&format!("{}/", site.slug)).unwrap()
        }
    }
    pub fn entry(&self, site: &Site, p: &V) -> Result<Entry> {
        let base = self.project_url(site);
        let mut translations = vec![];
        if language(s(&p["locale"])).is_some() {
            let mut primary = None;
            for q in site
                .pages
                .iter()
                .filter(|q| q["id"] == p["id"] && q["edition"] == p["edition"])
            {
                if let Some(lang) = language(s(&q["locale"])) {
                    if translations.iter().any(|(l, _)| *l == lang) {
                        return Err(format!("Duplicate language tag {lang} for {}", p["id"]));
                    }
                    let url = public(q, &base);
                    if q["locale"] == site.c["locale"] {
                        primary = Some(url.clone())
                    }
                    translations.push((lang, url))
                }
            }
            if translations.len() < 2 {
                translations.clear()
            } else if let Some(url) = primary {
                translations.push(("x-default".into(), url))
            }
        }
        Ok(Entry {
            url: public(p, &base),
            translations,
        })
    }
    pub fn files(&self, sites: &[Site], out: &mut Files) -> Result<()> {
        let root = &sites[0].c;
        let mut lines = vec![format!("# {}", md(s(&root["title"])))];
        let intro = md(s(&root["description"]));
        if !intro.is_empty() {
            lines.extend([String::new(), format!("> {intro}")])
        }
        let mut rows = vec![];
        for site in sites {
            let base = self.project_url(site);
            let c = &site.c;
            let start = rows.len();
            for p in &site.pages {
                let entry = self.entry(site, p)?;
                rows.push(format!(
                    "<url><loc>{}</loc>{}</url>",
                    esc(&entry.url),
                    entry.alternates(true)
                ));
            }
            if !site.slug.is_empty() {
                insert(
                    out,
                    &join(&site.slug, "sitemap.xml"),
                    sitemap(&rows[start..]),
                )?
            }
            let ordered = |key: &str| {
                let mut all: Vec<_> = keys(&c[format!("{key}s")]).map(String::from).collect();
                all.sort_by_key(|k| c[key] != **k);
                all
            };
            for edition in ordered("edition") {
                for locale in ordered("locale") {
                    let mut group = vec![];
                    for p in site
                        .pages
                        .iter()
                        .filter(|p| p["locale"] == locale && p["edition"] == edition)
                    {
                        let label = md(s(&p["title"]));
                        let note = md(&description(p, c));
                        let url = public(p, &base).replace('(', "%28").replace(')', "%29");
                        let extra = if note.is_empty() || note == label {
                            String::new()
                        } else {
                            format!(": {note}")
                        };
                        group.push(format!("- [{label}]({url}){extra}"));
                    }
                    if group.is_empty() {
                        continue;
                    }
                    let lang = s(&c["locales"][&locale]["label"]);
                    let version = s(&c["editions"][&edition]["label"]);
                    let mut names = vec![];
                    if sites.len() > 1 {
                        names.push(md(&site.label))
                    }
                    if lang != "und" {
                        names.push(md(lang))
                    }
                    if version != "current" {
                        names.push(md(version))
                    }
                    if names.is_empty() {
                        names.push("Documentation".into())
                    }
                    lines.extend([
                        String::new(),
                        format!("## {}", names.join(" · ")),
                        String::new(),
                    ]);
                    lines.extend(group);
                }
            }
        }
        insert(out, "sitemap.xml", sitemap(&rows))?;
        insert(out, "llms.txt", lines.join("\n") + "\n")?;
        if self.base.path() == "/" {
            insert(
                out,
                "robots.txt",
                format!(
                    "User-agent: *\nAllow: /\n\nSitemap: {}sitemap.xml\n",
                    self.base
                ),
            )?
        }
        Ok(())
    }
}
fn insert(out: &mut Files, key: &str, body: String) -> Result<()> {
    if out
        .keys()
        .any(|k| k.eq_ignore_ascii_case(key) || k.to_lowercase().starts_with(&format!("{key}/")))
    {
        return Err(format!(
            "Page or redirect conflicts with generated output: {key}"
        ));
    }
    out.insert(key.into(), body.into_bytes());
    Ok(())
}
fn sitemap(rows: &[String]) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
{}
</urlset>
"#,
        rows.join("\n")
    )
}
pub struct Entry {
    url: String,
    translations: Vec<(String, String)>,
}
impl Entry {
    fn alternates(&self, xml: bool) -> String {
        self.translations
            .iter()
            .map(|(lang, url)| {
                format!(
                    r#"<{}link rel="alternate" hreflang="{}" href="{}"{}>"#,
                    if xml { "xhtml:" } else { "" },
                    esc(lang),
                    esc(url),
                    if xml { "/" } else { "" }
                )
            })
            .collect()
    }
    fn breadcrumbs(&self, data: &V) -> V {
        let site = &data["site"];
        let page = &data["page"];
        let area = array(&site["areas"])
            .iter()
            .find(|v| v["active"] == true)
            .unwrap_or(&V::Null);
        let mut trail = vec![];
        let url = Url::parse(&self.url).unwrap();
        let mut push = |href: &str, name: &str| {
            if let Ok(u) = url.join(href) {
                if u != url && !trail.iter().any(|v: &V| v["item"] == u.as_str()) {
                    trail.push(json!({"@type":"ListItem","position":trail.len()+1,"name":name,"item":u.as_str()}))
                }
            }
        };
        push(
            area["url"].as_str().unwrap_or(s(&site["home"])),
            area["label"]
                .as_str()
                .or(site["docsLabel"].as_str())
                .unwrap_or(s(&site["title"])),
        );
        for (name, first) in theme::ancestors(&theme::section_pages(data), page) {
            if area["label"] != name {
                push(first, name)
            }
        }
        if trail.is_empty() {
            return V::Null;
        }
        trail.push(json!({"@type":"ListItem","position":trail.len()+1,"name":page["title"],"item":self.url}));
        json!({"@type":"BreadcrumbList","itemListElement":trail})
    }
    pub fn head(
        &self,
        website: &Discovery,
        data: &V,
        title: &str,
        desc: &str,
        version: &str,
    ) -> String {
        let url = &self.url;
        let page = &data["page"];
        let site_id = format!("{}#website", website.base);
        let site = json!({"@type":"WebSite","@id":site_id,"url":website.base.as_str(),"name":website.title});
        let page = omit_null(
            json!({"@type":"WebPage","@id":format!("{url}#webpage"),"url":url,"name":title,"headline":page["title"],"description":desc,"inLanguage":language(s(&page["locale"])),"version":(!version.is_empty()).then_some(version),"isPartOf":{"@id":site_id},"breadcrumb":self.breadcrumbs(data)}),
        );
        let mut out = format!(
            r#"<link rel="canonical" href="{}">{}"#,
            esc(url),
            self.alternates(false)
        );
        for (k, v) in [
            ("title", title),
            ("description", desc),
            ("url", url),
            ("site_name", s(&data["site"]["title"])),
            ("type", "website"),
        ] {
            write!(out, r#"<meta property="og:{k}" content="{}">"#, esc(v)).unwrap();
        }
        write!(
            out,
            r#"<script type="application/ld+json">{}</script>"#,
            script_json(&json!({"@context":"https://schema.org","@graph":[site,page]}))
        )
        .unwrap();
        out
    }
}
