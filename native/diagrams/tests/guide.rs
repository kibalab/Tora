use tora_diagrams::render;

#[test]
fn every_supported_family_produces_accessible_static_svg() {
    for (input, kind) in [
        ("flowchart TD;A-->B", "Flowchart"),
        (
            "stateDiagram-v2\n[*] --> Active\nActive --> [*]",
            "State diagram",
        ),
        ("mindmap\nGuide\n  Page", "Mind map"),
        ("sequenceDiagram\nAlice->>Bob: Hi", "Sequence diagram"),
        ("classDiagram\nA -- B", "Class diagram"),
        (
            "erDiagram\nA ||--o{ B : includes",
            "Entity relationship diagram",
        ),
        ("gitGraph\ncommit", "Branch history"),
        ("gantt\nRelease :milestone, 2026-07-01, 0d", "Gantt chart"),
        ("pie\n\"Free\":10", "Pie chart"),
        ("timeline\n2026 : Release", "Timeline"),
        ("journey\nRead: 5", "User journey"),
    ] {
        let raw = format!("{input}\naccDescr: <text>");
        let html = render(&raw, "", "en", 0);
        assert!(
            html.contains(&format!(r#"role="img" aria-label="{kind}""#)),
            "{html}"
        );
        assert!(html.contains("<desc>&lt;text&gt;</desc>"));
        assert!(html.contains("data-diagram-expand") && html.contains("md-show-code"));
    }
}

// Point TORA_DIAGRAM_BASELINE at an exported site to compare its guide
// diagrams with the Rust renderer without running any compiler or browser.
#[test]
fn compare_exported_figures() {
    let Some(dir) = std::env::var_os("TORA_DIAGRAM_BASELINE") else {
        return;
    };
    fn decode(s: &str) -> String {
        s.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&")
    }
    let mut count = 0;
    let mut failures = 0;
    for (locale, folder) in [("ko", ""), ("en", "en"), ("ja", "ja")] {
        let file = std::path::Path::new(&dir)
            .join(folder)
            .join("diagrams/index.html");
        let html =
            std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{} {e}", file.display()));
        for section in html.split(r#"<figure class="kd-diagram">"#).skip(1) {
            let (s, _) = section.split_once("</figure>").unwrap();
            let figure = format!("<figure class=\"kd-diagram\">{s}</figure>");
            let title = decode(
                s.split_once("<span>")
                    .unwrap()
                    .1
                    .split_once("</span>")
                    .unwrap()
                    .0,
            );
            let raw = decode(
                s.split_once(r#"<code class="hljs language-mermaid">"#)
                    .unwrap()
                    .1
                    .split_once("</code>")
                    .unwrap()
                    .0,
            );
            let actual = render(&raw, &title, locale, 0);
            count += 1;
            if figure != actual.trim_end() {
                failures += 1;
                let at = figure
                    .chars()
                    .zip(actual.chars())
                    .take_while(|(a, b)| a == b)
                    .count()
                    .saturating_sub(20);
                let chunk = |s: &str| s.chars().skip(at).take(90).collect::<String>();
                eprintln!(
                    "{locale} {title} expected {} | rendered {}",
                    chunk(&figure),
                    chunk(&actual)
                );
            }
        }
    }
    eprintln!("Compared {count} guide figures");
    assert!(count >= 33);
    assert_eq!(failures, 0);
}
