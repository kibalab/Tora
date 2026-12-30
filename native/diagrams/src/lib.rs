//! Tora's self-contained Mermaid subset. SVG output is deterministic and
//! independent of the host UI, fonts and file system.
macro_rules! re {
    ($s:literal) => {{
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($s).expect("diagram regex"));
        &*RE
    }};
}
type Result<T> = std::result::Result<T, String>;
type Renderer = fn(&str) -> Result<draw::Drawing>;
mod draw;
mod flow;
mod gantt;
mod git;
mod graph;
mod models;
mod nodes;
mod pie;
mod route;
mod sequence;
mod timeline;
use draw::{clean, esc};

fn locale_index(locale: &str) -> usize {
    match locale
        .split('-')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "ko" | "und" => 0,
        "ja" => 2,
        _ => 1,
    }
}
fn renderer(kind: &str) -> Option<([&'static str; 3], Renderer)> {
    Some(match kind {
        "gantt" => (["간트 차트", "Gantt chart", "ガントチャート"], gantt::gantt),
        "gitgraph" => (
            ["브랜치 이력", "Branch history", "ブランチの履歴"],
            git::git_graph,
        ),
        "timeline" => (["연표", "Timeline", "年表"], timeline::timeline),
        "journey" => (
            ["사용자 여정", "User journey", "ユーザージャーニー"],
            timeline::journey,
        ),
        "sequencediagram" => (
            ["시퀀스 다이어그램", "Sequence diagram", "シーケンス図"],
            sequence::sequence,
        ),
        "classdiagram" => (
            ["클래스 다이어그램", "Class diagram", "クラス図"],
            |s| graph::draw(models::parse(s, false)?),
        ),
        "erdiagram" => (
            ["ER 다이어그램", "Entity relationship diagram", "ER 図"],
            |s| graph::draw(models::parse(s, true)?),
        ),
        "flowchart" | "graph" => (["흐름도", "Flowchart", "フローチャート"], |s| {
            graph::draw(flow::flow(s)?)
        }),
        "statediagram" | "statediagram-v2" => {
            (["상태도", "State diagram", "状態遷移図"], |s| {
                graph::draw(flow::state(s)?)
            })
        }
        "mindmap" => (["마인드맵", "Mind map", "マインドマップ"], |s| {
            graph::draw(flow::mindmap(s)?)
        }),
        "pie" => (["원형 차트", "Pie chart", "円グラフ"], pie::pie),
        _ => return None,
    })
}

struct Source {
    source: String,
    title: String,
    description: String,
    start: usize,
}

// Drop non-rendered lines without losing their offsets in diagnostics.
fn prepare(raw: &str) -> Result<Source> {
    if raw.encode_utf16().count() > 24000 {
        return Err("Maximum diagram length is 24000 characters".into());
    }
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut rows = normalized.split('\n').collect::<Vec<_>>();
    if rows.len() > 200 {
        return Err("Maximum diagram length is 200 lines".into());
    }
    let mut title = String::new();
    let mut description = String::new();
    let mut start = None;
    let mut front = false;
    for (i, row) in rows.iter_mut().enumerate() {
        let line = row.trim();
        if front {
            if line == "---" {
                front = false;
            } else if !line.is_empty() {
                title = clean(
                    line.strip_prefix("title:")
                        .filter(|v| !v.is_empty())
                        .ok_or_else(|| {
                            format!(
                                "line {}: only a plain title is supported in front matter",
                                i + 1
                            )
                        })?,
                );
            }
            *row = "";
        } else if re!(r"^%%\s*\{").is_match(line) {
            return Err(format!("line {}: unsupported Mermaid directive", i + 1));
        } else if line.starts_with("%%") || line.is_empty() {
            *row = "";
        } else if start.is_none() && line == "---" {
            front = true;
            *row = "";
        } else if let Some(c) = re!(r"(?i)^acc(Title|Descr)\s*:\s*(.*)$").captures(line) {
            if c[1].eq_ignore_ascii_case("title") {
                title = clean(&c[2]);
            } else {
                description = clean(&c[2]);
            }
            *row = "";
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if front {
        return Err("Unclosed front matter".into());
    }
    let start = start.unwrap_or(0);
    Ok(Source {
        source: rows[start..].join("\n").trim().to_owned(),
        title,
        description,
        start,
    })
}
fn icon(id: &str) -> String {
    format!(
        r##"<svg class="kd-icon" aria-hidden="true" width="18" height="18"><use href="#kd-icon-{id}"/></svg>"##
    )
}

/// Render a static diagram, or its escaped source and localized diagnostic.
/// `fence_line` is the one-based number of the opening Markdown fence.
pub fn render(raw: &str, title: &str, locale: &str, fence_line: usize) -> String {
    let lang = locale_index(locale);
    let code = format!(
        r#"<pre data-lang="mermaid"><code class="hljs language-mermaid">{}</code></pre>"#,
        esc(raw)
    );
    let mut offset = 0;
    let mut run = || -> Result<String> {
        let parsed = prepare(raw)?;
        offset = parsed.start;
        let kind = parsed
            .source
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let (labels, draw) = renderer(&kind).ok_or(
            [
                "지원하지 않는 다이어그램 형식입니다.",
                "Unsupported diagram type.",
                "未対応の図の形式です。",
            ][lang],
        )?;
        let label = esc(if !title.is_empty() {
            title
        } else if !parsed.title.is_empty() {
            &parsed.title
        } else {
            labels[lang]
        });
        let drawing = draw(&parsed.source)?;
        let (w, h) = (drawing.width.ceil() + 44., drawing.height.ceil() + 44.);
        let body = drawing.body;
        if !(w > 44. && h > 44. && w <= 32000. && h <= 32000.)
            || body.encode_utf16().count() > 1500000
        {
            return Err("Diagram too large".into());
        }
        let expand = ["크게 보기", "Expand diagram", "図を拡大"][lang];
        let source = ["원본", "Source", "ソース"][lang];
        let chart = ["도표", "Chart", "図"][lang];
        let desc = if parsed.description.is_empty() {
            String::new()
        } else {
            format!("<desc>{}</desc>", esc(&parsed.description))
        };
        Ok(format!(
            r#"<figure class="kd-diagram">
<figcaption>{}<span>{label}</span><button type="button" hidden data-diagram-expand title="{expand}" aria-label="{expand}" aria-haspopup="dialog">{}</button></figcaption>
<details class="kd-diagram-source"><summary><span class="md-show-code">{source}</span><span class="md-show-diagram">{chart}</span></summary>{code}</details>
<div class="kd-diagram-pane" role="region" aria-label="{label}" tabindex="0">
<svg xmlns="http://www.w3.org/2000/svg" class="md-svg" role="img" aria-label="{label}" width="{w}" height="{h}" viewBox="0 0 {w} {h}" style="--md-width:{w}px"><title>{label}</title>{desc}<g transform="translate(22 22)">{body}</g></svg>
</div></figure>
"#,
            icon("diagram"),
            icon("expand")
        ))
    };
    run().unwrap_or_else(|message| {
        let m = re!(r"(?i)^(?:[\w-]+ )?line (\d+):\s*").captures(&message);
        let at = fence_line.saturating_add(offset).saturating_add(
            m.as_ref()
                .and_then(|m| m[1].parse::<usize>().ok())
                .unwrap_or(1),
        );
        let from = m.map(|m| m[0].len()).unwrap_or(0);
        let reason = esc(&message[from..]
            .chars()
            .take(260_usize.saturating_sub(from))
            .collect::<String>());
        let note = match lang {
            0 => format!("{at}행에서 도표를 그릴 수 없어 원본을 표시합니다."),
            2 => format!("{at} 行目の図を描画できないため、ソースを表示します。"),
            _ => format!("Showing source because the diagram could not be drawn at line {at}."),
        };
        format!("<div class=\"kd-diagram-error\" role=\"note\">{note} {reason}</div>{code}\n")
    })
}
