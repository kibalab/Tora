use tora_diagrams::render;
fn check(raw: &str) -> String {
    let html = render(raw, "", "en", 0);
    assert!(html.contains("class=\"md-svg\""), "{html}");
    assert!(
        !html.contains("NaN") && !html.contains("undefined") && !html.contains("Infinity"),
        "{html}"
    );
    html
}
fn invalid(raw: &str) {
    let html = render(raw, "", "en", 0);
    assert!(
        html.contains("kd-diagram-error")
            && html.contains("language-mermaid")
            && !html.contains("class=\"md-svg\""),
        "{html}"
    );
}
#[test]
fn inert_author_content() {
    let dangerous = "</title><script>alert(1)</script><img src=x onerror=alert(2)>";
    let html=check(&format!("---\ntitle: {dangerous}\n---\n%% note\nflowchart TB\naccDescr: {dangerous}\nA[\"{dangerous}\"] --> B[done]"));
    assert!(
        html.contains("<title>&lt;/title&gt;")
            && html.contains("<desc>&lt;/title&gt;")
            && html.contains("<tspan ")
    );
    for bad in ["<script", "<img", "<foreignObject", "<style", "<a "] {
        assert!(!html.contains(bad));
    }
    for input in [
        "flowchart LR\n A-->B\n click A \"javascript:alert(1)\"",
        "%%{init: {}}%%\npie\n\"A\":1",
        "graph TD\nA-->B\nclassDef dangerous fill:red",
        &format!("unsupported\n{dangerous}"),
        "flowchart TD\nA[\"Quote]",
    ] {
        invalid(input);
    }
    assert!(!render("graph TD\nA--->B", "\" onload=\"alert(1)", "ko", 0).contains("\" onload=\""));
}

#[test]
fn line_numbers() {
    let raw = "---\ntitle: Title\n---\n%% note\n\nflowchart TB\nA --> B\n%% skip\nC -->";
    for (locale, at) in [("ko", "21행"), ("en", "at line 21"), ("ja-JP", "21 行目")] {
        let html = render(raw, "", locale, 12);
        assert!(html.contains(at), "{html}");
    }
    assert!(render(&format!("flowchart LR\n{}", "A".repeat(24000)), "", "en", 0).contains("24000"));
    assert!(
        render(&format!("flowchart LR\n{}", "A\n".repeat(200)), "", "en", 0).contains("200 lines")
    );
}

#[test]
fn deterministic_routes() {
    for dir in ["LR", "RL", "TD", "BT"] {
        let raw=format!("flowchart {dir}\nsubgraph job[작업]\n A([시작]) --> B{{계속할까요?}}\n B -->|네| C[(기록)]\n C --> B\n end\n B -->|아니요| D((끝))\n D --> D\n C ----> D");
        let html = check(&raw);
        assert!(html.contains("md-panel"));
        assert_eq!(html, check(&raw));
        assert_eq!(html.matches("class=\"md-tip\"").count(), 6);
    }
    let html=check("flowchart TD\nA[프로필] --> B[(계정 저장소)]\nC[세션] --> B\nP[인증] --> B\nQ[관리] --> B\nR[기록] --> B\nD[연결] --> B\nA --> E[(사진)]\nD --> F[별도 원장]");
    assert!(html.contains("<circle class=\"md-mask\""));
    assert_eq!(html.matches("class=\"md-tip\"").count(), 8);
}
#[test]
fn flow_errors() {
    for line in [
        "A[missing",
        "A -->",
        "A -- no target",
        "A[x]:::special",
        "classDef special fill:green",
        "click A \"https://example.org\"",
        "linkStyle 0 stroke:blue",
        "style A color:red",
        "end",
        "subgraph g; direction RL; X; end",
        "A -->|open B",
    ] {
        let html = render(&format!("flowchart TB\n{line}"), "", "en", 0);
        assert!(html.contains("line 2."), "{html}");
    }
    for input in [
        "graph TD\nsubgraph G\nA",
        "graph TD\nsubgraph G\nend",
        "stateDiagram\nstate Work {\nA",
        "stateDiagram\nA:::red",
        "stateDiagram-v2\nnote left of A\nText",
        "mindmap\nOne\nTwo",
        "mindmap\nOne\n  ::icon(my-icon)",
    ] {
        invalid(input);
    }
}
