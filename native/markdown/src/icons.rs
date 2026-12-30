//! Fixed SVG paths shared by navigation links and article directories.
pub fn topic_icon(href: &str, size: usize) -> String {
    let loc = href
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let path = ["http://", "https://", "//"]
        .iter()
        .find_map(|prefix| loc.strip_prefix(prefix))
        .map_or(loc.as_str(), |s| s.split_once('/').map_or("", |(_, p)| p));
    let path = [".md", ".mdx", ".html"]
        .iter()
        .find_map(|ext| path.strip_suffix(ext))
        .unwrap_or(path);
    let key = path
        .rsplit('/')
        .find(|s| {
            !matches!(*s, "" | "." | ".." | "index")
                && !s.strip_prefix('v').is_some_and(|v| {
                    v.split('.')
                        .all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
                })
        })
        .unwrap_or("index");
    let stroke = match key {
        "index" | "overview" | "home" => "M3 10 12 3l9 7M5 9v11h5v-7h4v7h5V9",
        "edit" | "editor" => "m14 5 5 5M4 15l12-12 5 5L9 20l-6 1z",
        "diagram" | "diagrams" | "architecture" => {
            "M8 3h8v5H8zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4M6 16v-4h12v4"
        }
        "settings" | "setup" | "choices" => {
            "M5 3v4m0 5v9M3 7h4v5H3ZM12 3v10m0 5v3m-2-8h4v5h-4ZM19 3v3m0 5v10m-2-15h4v5h-4Z"
        }
        "search" | "diagnosis" | "glossary" | "troubleshooting" => {
            "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0ZM15 15l6 6"
        }
        "box" | "create" | "package-layout" | "extensions" | "game" | "projects" => {
            "M3 7l9-5 9 5v10l-9 5-9-5ZM3 7l9 5 9-5M12 12v10M7.5 4.5l9 5"
        }
        "api" | "scripting-api" | "protocol" | "api-demo" => {
            "M9 4H5v6l-2 2 2 2v6h4M15 4h4v6l2 2-2 2v6h-4M9 12h6"
        }
        "verify" | "testing" | "tutorial" | "tasks" => "m3 7 2 2 4-5m-6 12 2 2 4-5M12 7h9M12 16h9",
        "code" | "vscode" | "developer" | "authoring" => "m7 6-5 6 5 6M17 6l5 6-5 6M14 3l-4 18",
        "upload" | "publish" => "M12 15V3m-5 5 5-5 5 5M4 14v6h16v-6",
        "download" | "installation" | "downloads" | "install" => {
            "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5"
        }
        "monitor" | "desktop" => "M3 4h18v13H3ZM12 17v4M9 21h6",
        "terminal" | "workbench" | "cli" | "sdk" | "commands" | "reference" => {
            "m4 5 7 7-7 7M13 19h8"
        }
        "keyboard" | "shortcuts" => {
            "M2 5h20v14H2ZM6 9h.2M10 9h.2M14 9h.2M18 9h.2M6 12h.2M10 12h.2M14 12h.2M18 12h.2M8 15h8"
        }
        "map" | "quickstart" | "journey" => "m3 5 6-2 6 2 6-2v16l-6 2-6-2-6 2ZM9 3v16M15 5v16",
        "capture" => "M3 9V3h6m6 0h6v6M9 21H3v-6m12 6h6v-6M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0Z",
        "arrow" => "M4 12h16m-6-6 6 6-6 6",
        _ => "M5 2h9l5 5v15H5ZM14 2v6h5M8 12h8M8 16h5",
    };
    let px = if matches!(size, 16 | 20) { size } else { 17 };
    format!(
        r#"<svg class="kd-icon kd-topic" aria-hidden="true" focusable="false" width="{px}" height="{px}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="{stroke}"/></svg>"#
    )
}
