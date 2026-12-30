//! The public and offline pages deliberately share the original HTML contract.
//! All reading controls remain opt-in so plain static documents work without scripts.
use crate::{array, encode, esc, s, tr, wordmark, V};
use std::fmt::Write;
use tora_markdown::topic_icon;

fn icon(id: &str) -> String {
    format!(
        r##"<svg aria-hidden="true" class="kd-icon" width="18" height="18"><use href="#kd-icon-{id}"/></svg>"##
    )
}
fn button(attr: &str, id: &str, label: &str) -> String {
    format!(
        r#"<button type="button" class="kd-icon-btn" {attr} aria-label="{label}" title="{label}">{}</button>"#,
        icon(id)
    )
}
fn links(items: &[V]) -> String {
    items
        .iter()
        .map(|item| {
            format!(
                r#"<a href="{}"{}>{}</a>"#,
                esc(s(&item["url"])),
                if item["active"] == true {
                    r#" aria-current="true""#
                } else {
                    ""
                },
                esc(s(&item["label"]))
            )
        })
        .collect()
}
fn switcher(data: &V, lang: &str) -> String {
    let mut names = vec![];
    let mut active = vec![];
    let mut body = String::new();
    for (id, key, label) in [
        ("language", "locales", tr(lang, "언어", "Language", "言語")),
        (
            "edition",
            "editions",
            tr(lang, "문서판", "Edition", "バージョン"),
        ),
    ] {
        let items = array(&data[key]);
        if items.len() < 2 {
            continue;
        }
        names.push(label);
        active.push(esc(items
            .iter()
            .find(|v| v["active"] == true)
            .map_or(label, |v| s(&v["label"]))));
        write!(
            body,
            r#"<div data-switch="{id}"><strong>{label}</strong>{}</div>"#,
            links(items)
        )
        .unwrap();
    }
    if names.is_empty() {
        return String::new();
    }
    let names = names.join(" · ");
    let active = active.join(" · ");
    format!(
        r#"<details class="kd-pop kd-switch">
    <summary aria-label="{names} · {active}" title="{names}"><span>{active}</span>{}</summary>
    <div class="kd-menu">{body}</div>
  </details>"#,
        icon("down")
    )
}
fn rail(pages: &[&V], data: &V, label: &str, lang: &str) -> String {
    let current = &data["page"]["id"];
    let scope = crate::hash(
        serde_json::to_vec(&[
            &data["site"]["id"],
            &data["site"]["storageEdition"],
            &data["page"]["locale"],
            &data["page"]["area"],
        ])
        .unwrap(),
    );
    let filter = tr(lang, "목록 필터", "Filter pages", "ページを絞り込む");
    let clear = tr(lang, "필터 지우기", "Clear filter", "絞り込みを解除");
    let empty = tr(
        lang,
        "일치하는 문서가 없습니다.",
        "No matching pages.",
        "該当するページがありません。",
    );
    let mut out = format!(
        r#"<nav class="kd-rail" data-nav-scope="{scope}" aria-label="{label}"><div class="kd-nav-filter" data-reader><label for="kd-filter">{}</label><input id="kd-filter" type="search" placeholder="{filter}" aria-label="{filter}" autocomplete="off"><button type="button" hidden aria-label="{clear}" title="{clear}">{}</button></div><div class="kd-tree"><p class="kd-nav-empty" role="status" hidden>{empty}</p>"#,
        icon("search"),
        icon("close")
    );
    let mut previous: &[V] = &[];
    for page in pages {
        let path = array(&page["navPath"]);
        let shared = previous
            .iter()
            .zip(path)
            .take_while(|(a, b)| a == b)
            .count();
        for _ in shared..previous.len() {
            out += "</details>";
        }
        for (level, title) in path.iter().enumerate().skip(shared) {
            let key = crate::hash(serde_json::to_vec(&path[..=level]).unwrap());
            let indent = (level.min(6) * 12).to_string();
            write!(out, r#"<details class="kd-branch" data-nav-key="{key}" open><summary style="--kd-indent:{indent}px"><span>{}</span>{}</summary>"#,esc(s(title)),icon("down")).unwrap();
        }
        previous = path;
        let indent = path.len().saturating_sub(1).min(6) * 12;
        write!(
            out,
            r#"<a data-page-id="{}" href="{}"{} style="--kd-indent:{indent}px">{}<span>{}</span></a>"#,
            esc(s(&page["id"])),
            esc(s(&page["url"])),
            if page["id"] == *current {
                r#" aria-current="page""#
            } else {
                ""
            },
            topic_icon(s(&page["id"]), 17),
            esc(s(&page["title"]))
        )
        .unwrap();
    }
    for _ in 0..previous.len() {
        out += "</details>";
    }
    out + "</div></nav>"
}

pub(crate) fn ancestors<'a>(
    pages: &[&'a V],
    page: &'a V,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    let path = array(&page["navPath"]);
    let mut links = Vec::new();
    for (index, title) in path.iter().enumerate() {
        if let Some(first) = pages
            .iter()
            .find(|item| array(&item["navPath"]).starts_with(&path[..=index]))
        {
            links.push((s(title), s(&first["url"])));
        }
    }
    links.into_iter()
}
fn brand(site: &V) -> String {
    let home = esc(s(&site["home"]));
    let title = esc(s(&site["title"]));
    match s(&site["logo"]) {
        "tora" => format!(
            r#"<a class="kd-brand" href="{home}" aria-label="{title}">{}</a>"#,
            wordmark()
        ),
        "" => format!(
            r#"<a class="kd-brand" href="{home}">
    <svg viewBox="0 0 32 32" width="30" height="30" fill="currentColor" aria-hidden="true">
      <path d="M2 6.5Q2 5 3.5 5l10.8 3v20L3.4 25Q2 24.6 2 23z"/>
      <path d="M17 9 26 2V21L17 28Z"/>
      <path d="M28.2 7.5 30 7v17l-10 3.8 8.2-6z" opacity=".52"/>
    </svg>
    <span>{title}</span>
  </a>"#
        ),
        logo => format!(
            r#"<a class="kd-brand" href="{home}"><img src="{}" width="30" height="30" alt=""><span>{title}</span></a>"#,
            esc(logo)
        ),
    }
}
pub(crate) fn section_pages(data: &V) -> Vec<&V> {
    let area = &data["page"]["area"];
    array(&data["pages"])
        .iter()
        .filter(|v| area.is_null() || v["area"] == *area)
        .collect()
}
pub(crate) fn render(data: &V, html: &str, context: &str) -> String {
    let site = &data["site"];
    let page = &data["page"];
    let pages = section_pages(data);
    let headings = array(&data["headings"]);
    let lang = s(&site["lang"]);
    let t = |ko: &'static str, en: &'static str, ja: &'static str| tr(lang, ko, en, ja);
    let nav = t("문서 목록", "Documentation", "ドキュメント一覧");
    let outline = t("이 문서에서", "On this page", "このページの内容");
    let projects = t("프로젝트", "Projects", "プロジェクト");
    let search = t("문서 검색", "Search", "検索");
    let theme = t("화면 테마", "Theme", "テーマ");
    let more = t("더보기", "More options", "その他");
    let has_rail = page["sidebar"] != false && (pages.len() > 1 || page["sidebar"] == true);
    let has_toc = page["toc"] != false && headings.len() > usize::from(page["toc"] != true);
    let skip = t("본문으로 바로가기", "Skip to content", "本文へスキップ");
    let mut out = format!(
        r##"<a class="kd-skip" href="#kd-main">{skip}</a>
  <svg width="0" height="0" class="kd-symbols" aria-hidden="true"><defs>
    "##
    );
    for line in include_str!("../../../web/symbols.txt").lines() {
        let (id, d) = line.split_once(' ').unwrap();
        write!(
            out,
            r#"<symbol id="kd-icon-{id}" viewBox="0 0 24 24"><path d="{d}"/></symbol>"#
        )
        .unwrap()
    }
    out.push_str("</defs></svg>\n<header class=\"kd-mast\"><div class=\"kd-bar\">");
    if has_rail {
        out += &button(r#"data-reader data-drawer="rail""#, "menu", nav)
    }
    out += &brand(site);
    let areas = array(&site["areas"]);
    let area = areas
        .iter()
        .find(|a| a["active"] == true)
        .unwrap_or(&V::Null);
    let docs = s(&site["docsLabel"]);
    if !docs.is_empty() {
        write!(out, r#"<strong class="kd-label">{}</strong>"#, esc(docs)).unwrap()
    }
    if !areas.is_empty() {
        write!(
            out,
            r#"<nav class="kd-areas" aria-label="{}">{}</nav>"#,
            t("문서 유형", "Documentation area", "ドキュメントの種類"),
            links(areas)
        )
        .unwrap()
    }
    write!(
        out,
        r#"<div class="kd-actions">
        <button class="kd-search" type="button" data-search data-reader aria-label="{search}">
          {}<span>{search}</span><kbd>⌘ K</kbd>
        </button>"#,
        icon("search")
    )
    .unwrap();
    let mut product = String::new();
    for (flag, url, glyph, label) in [
        (
            "studio",
            "/studio/",
            "edit",
            t("웹 편집기", "Web editor", "ウェブエディター"),
        ),
        (
            "downloads",
            t("/downloads/", "/downloads/?lang=en", "/downloads/?lang=ja"),
            "download",
            t("다운로드", "Downloads", "ダウンロード"),
        ),
    ] {
        if site[flag] == true {
            write!(product,r#"<a href="{url}" title="{label}" aria-label="{label}">{}<span>{label}</span></a>"#,icon(glyph)).unwrap()
        }
    }
    if !product.is_empty() {
        write!(out, r#"<div class="kd-product-links">{product}</div>"#).unwrap()
    }
    out += &switcher(data, lang);
    let items = array(&site["projects"]);
    if items.len() > 1 {
        write!(out,r#"<details class="kd-pop kd-projects"><summary>{projects}{}</summary><nav class="kd-menu kd-project-list" aria-label="{projects}">{}</nav></details>"#,icon("down"),links(items)).unwrap()
    }
    write!(
        out,
        r#"<details class="kd-pop kd-tools" data-reader>
          <summary title="{more}" aria-label="{more}">{}</summary>
          <div class="kd-menu">"#,
        icon("more")
    )
    .unwrap();
    if !product.is_empty() {
        write!(out, r#"<div class="kd-mobile-links">{product}</div>"#).unwrap()
    }
    for (attr, glyph, label) in [
        (
            "data-find",
            "find",
            t("이 문서에서 찾기", "Find in this page", "ページ内を検索"),
        ),
        (
            "data-copy-link=\"\"",
            "link",
            t("문서 링크 복사", "Copy page link", "ページのリンクをコピー"),
        ),
        (
            "data-save=\"\"",
            "save",
            t("문서 저장", "Save page", "ページを保存"),
        ),
        (
            "data-library",
            "library",
            t("저장한 문서", "Saved pages", "保存したページ"),
        ),
    ] {
        write!(
            out,
            r#"<button type="button" {attr} title="{label}">{}<span>{label}</span></button>"#,
            icon(glyph)
        )
        .unwrap()
    }
    write!(
        out,
        r#"<div class="kd-theme" role="group" aria-label="{theme}"><strong>{theme}</strong>"#
    )
    .unwrap();
    for (mode, title) in [
        ("system", t("시스템 설정", "System", "システム設定に従う")),
        ("light", t("밝게", "Light", "ライト")),
        ("dark", t("어둡게", "Dark", "ダーク")),
    ] {
        write!(out,r#"<button type="button" data-mode="{mode}" title="{title}" aria-label="{title}">{}</button>"#,icon(mode)).unwrap()
    }
    out += "</div>";
    if items.len() > 1 {
        write!(out,r#"<nav class="kd-mobile-projects" aria-label="{projects}"><strong>{projects}</strong>{}</nav>"#,links(items)).unwrap()
    }
    out += "</div></details></div></div>";
    if has_toc {
        write!(out,r#"<details class="kd-mobile kd-pop" data-reader><summary aria-controls="kd-outline">{outline}<span></span>{}</summary></details>"#,icon("down")).unwrap()
    }
    write!(
        out,
        r#"<div class="kd-progress" hidden aria-hidden="true"></div></header>
  <div class="kd-layout{}{}">"#,
        if has_rail { " has-rail" } else { "" },
        if has_toc { " has-toc" } else { "" }
    )
    .unwrap();
    if has_rail {
        out += &rail(&pages, data, nav, lang)
    }
    out += r#"<main id="kd-main" tabindex="-1"><header class="kd-page-head">"#;
    let group = s(&page["group"]);
    if has_rail && !group.is_empty() && !(area["url"] == page["url"] && area["label"] == group) {
        let home = area["url"].as_str().unwrap_or(s(&site["home"]));
        let label = area["label"]
            .as_str()
            .or_else(|| site["docsLabel"].as_str())
            .unwrap_or(s(&site["title"]));
        write!(
            out,
            r#"<nav class="kd-group" aria-label="{}"><a href="{}">{}</a>"#,
            t("현재 위치", "Breadcrumb", "パンくずリスト"),
            esc(home),
            esc(label)
        )
        .unwrap();
        if array(&data["editions"]).len() == 1 && page["edition"] != "current" {
            write!(
                out,
                r#"<small class="kd-edition">{}</small>"#,
                esc(s(&data["editions"][0]["label"]))
            )
            .unwrap()
        }
        for (name, first) in ancestors(&pages, page) {
            if area["label"] != name {
                write!(
                    out,
                    r#"<span aria-hidden="true">/</span><a href="{}">{}</a>"#,
                    esc(first),
                    esc(name)
                )
                .unwrap()
            }
        }
        out += "</nav>";
    }
    write!(out, "<h1>{}</h1>", esc(s(&page["title"]))).unwrap();
    if let Some(text) = page["description"].as_str().filter(|s| !s.is_empty()) {
        write!(out, "<p>{}</p>", esc(text)).unwrap()
    }
    write!(
        out,
        r#"</header>{context}<article id="kd-content" class="prose">{html}</article>"#
    )
    .unwrap();
    let mut external = String::new();
    for (key, glyph, title) in [
        (
            "edit",
            "edit",
            t("수정 제안", "Edit this page", "このページの編集を提案"),
        ),
        (
            "history",
            "history",
            t("변경 이력", "Page history", "変更履歴"),
        ),
        (
            "issue",
            "report",
            t("오류 제보", "Report an issue", "問題を報告"),
        ),
    ] {
        let url = s(&site["git"][key]);
        if url.starts_with("https://") || url.starts_with("http://") {
            write!(
                external,
                r#"<a href="{}" referrerpolicy="no-referrer">{}{title}</a>"#,
                esc(url),
                icon(glyph)
            )
            .unwrap()
        }
    }
    if !external.is_empty() {
        write!(out, r#"<div class="kd-edit">{external}</div>"#).unwrap()
    }
    if has_rail {
        if let Some(i) = pages.iter().position(|q| q["id"] == page["id"]) {
            write!(
                out,
                r#"<nav class="kd-adjacent" aria-label="{}">"#,
                t("이전 및 다음 문서", "Adjacent pages", "前後のページ")
            )
            .unwrap();
            for (index, dir, label) in [
                (
                    i.wrapping_sub(1),
                    "left",
                    t("이전 문서", "Previous", "前のページ"),
                ),
                (i + 1, "right", t("다음 문서", "Next", "次のページ")),
            ] {
                if let Some(q) = pages.get(index) {
                    write!(
                        out,
                        r#"<a class="kd-{dir}" href="{}">{}
      <span><small>{label}</small>{}</span></a>"#,
                        esc(s(&q["url"])),
                        icon(dir),
                        esc(s(&q["title"]))
                    )
                    .unwrap()
                }
            }
            out += "</nav>";
        }
    }
    out += "</main>";
    if has_toc {
        write!(out,r#"<nav id="kd-outline" class="kd-toc" aria-label="{outline}"><strong>{outline}</strong>"#).unwrap();
        for h in headings {
            write!(
                out,
                r##"<a class="level-{}" href="#{}">{}</a>"##,
                h["level"],
                esc(&encode(s(&h["id"]))),
                esc(s(&h["label"]))
            )
            .unwrap()
        }
        out += "</nav>";
    }
    write!(
        out,
        r#"</div><dialog class="kd-dialog" aria-labelledby="kd-dialog-title">
    <header><h2 id="kd-dialog-title"></h2>{}</header>
    <div class="kd-dialog-body"></div>
  </dialog>
  <div class="kd-status" aria-live="polite" role="status"></div>"#,
        button("data-close", "close", t("닫기", "Close", "閉じる"))
    )
    .unwrap();
    out
}
