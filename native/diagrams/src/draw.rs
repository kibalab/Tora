use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub width: f64,
    pub height: f64,
    pub body: String,
}
impl Drawing {
    pub fn new(width: f64, height: f64, body: String) -> Self {
        Self {
            width,
            height,
            body,
        }
    }
}

pub fn esc(value: &str) -> String {
    let mut s = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '&' => s.push_str("&amp;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&#39;"),
            _ => s.push(c),
        }
    }
    s
}
pub fn clean(value: &str) -> String {
    let mut s = value.trim();
    for ch in ['"', '`'] {
        if let Some(inner) = s.strip_prefix(ch).and_then(|s| s.strip_suffix(ch)) {
            s = inner;
        }
    }
    re!(r"(?i)<br\s*/?>|\\n")
        .replace_all(s, "\n")
        .replace("\\\"", "\"")
        .trim()
        .to_owned()
}

// Font-independent width estimates shared by desktop and browser builds.
// Wrap on graphemes, so Korean, combining marks and emoji never split.
fn em(segment: &str) -> f64 {
    match segment.chars().next().unwrap_or(' ') {
        c if c.is_whitespace() => 0.37,
        c if "ijlftI.,:;!|'‘’".contains(c) => 0.39,
        c if "MWmw@#%&".contains(c) => 1.,
        'A'..='Z' => 0.81,
        'a'..='z' | '0'..='9' => 0.64,
        ' '..='~' => 0.65,
        _ => 1.06,
    }
}
pub fn measure(s: &str, size: f64) -> f64 {
    s.split('\n')
        .map(|row| row.graphemes(true).map(|g| em(g) * size).sum::<f64>())
        .fold(0., f64::max)
        .ceil()
}
pub fn widest(rows: &[String], size: f64) -> f64 {
    rows.iter().map(|s| measure(s, size)).fold(0., f64::max)
}
pub fn wrap(s: &str, width: f64, size: f64) -> Vec<String> {
    let mut out = Vec::new();
    for part in s.split('\n') {
        let mut row = String::new();
        let mut w = 0.;
        for word in part.split_whitespace() {
            let len = measure(word, size);
            if !row.is_empty() && w + size * 0.37 + len > width {
                out.push(std::mem::take(&mut row));
                w = 0.;
            }
            if !row.is_empty() {
                row.push(' ');
                w += size * 0.37;
            }
            if len <= width {
                row.push_str(word);
                w += len;
                continue;
            }
            for g in word.graphemes(true) {
                let n = em(g) * size;
                if !row.is_empty() && w + n > width {
                    out.push(std::mem::take(&mut row));
                    w = 0.;
                }
                row.push_str(g);
                w += n;
            }
        }
        out.push(row);
    }
    out
}
pub fn rounded(n: f64, scale: f64) -> f64 {
    let r = (n * scale).round() / scale;
    if r == 0. {
        0.
    } else {
        r
    }
}

// All geometry and classes originate in the renderer. Only escaped text is
// taken from author input. Never copy author-provided markup or URLs.
pub fn text(x: f64, y: f64, s: &str, class: &str, size: f64, anchor: &str) -> String {
    let rows: Vec<_> = s.split('\n').collect();
    spans(x, y, &rows, class, size, anchor, size + 6.)
}
pub fn lines(x: f64, y: f64, rows: &[String], class: &str, size: f64, anchor: &str) -> String {
    spans(x, y, rows, class, size, anchor, size + 6.)
}
pub fn spans<T: AsRef<str>>(
    x: f64,
    y: f64,
    rows: &[T],
    class: &str,
    size: f64,
    anchor: &str,
    step: f64,
) -> String {
    let top = y - (rows.len() as f64 - 1.) * step / 2. + size * 0.34;
    let mut s = format!(r#"<text class="{class}" font-size="{size}" text-anchor="{anchor}">"#);
    for (i, row) in rows.iter().enumerate() {
        let py = rounded(top + step * i as f64, 100.);
        s += &format!(r#"<tspan x="{x}" y="{py}">{}</tspan>"#, esc(row.as_ref()));
    }
    s + "</text>"
}
pub fn rect(x: f64, y: f64, w: f64, h: f64, class: &str, r: f64) -> String {
    format!(r#"<rect class="{class}" x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"/>"#)
}
pub fn path(d: &str, class: &str) -> String {
    format!(r#"<path class="{class}" d="{d}"/>"#)
}
pub fn line(x1: f64, y1: f64, x2: f64, y2: f64, class: &str) -> String {
    path(&format!("M{x1} {y1}L{x2} {y2}"), class)
}
pub fn tip(kind: &str, x: f64, y: f64, angle: f64) -> String {
    let shape = match kind {
        "arrow" => path("M0 0 -9 -4.5 -7.5 0 -9 4.5Z", "md-tip"),
        "open" => path("M-8 -4.5 0 0 -8 4.5", "md-line"),
        "triangle" => path("M0 0 -12 -6 -12 6Z", "md-hollow"),
        "diamond" => path("M0 0 -8 -5 -16 0 -8 5Z", "md-hollow"),
        "filled-diamond" => path("M0 0 -8 -5 -16 0 -8 5Z", "md-tip"),
        "cross" => path("M-9 -4 -1 4M-9 4 -1 -4", "md-line"),
        "circle" => r#"<circle class="md-hollow" cx="-4" r="3.5"/>"#.into(),
        "one" | "zero-one" | "one-many" | "zero-many" => {
            let mut p = path(
                if kind.ends_with("many") {
                    "M0 -6 -11 0 0 6"
                } else {
                    "M-6 -6V6"
                },
                "md-line",
            );
            if kind.starts_with("zero") {
                p += r#"<circle class="md-hollow" cx="-16" r="4"/>"#;
            } else {
                p += &path("M-14 -6V6", "md-line");
            }
            p
        }
        _ => return String::new(),
    };
    format!(r#"<g transform="translate({x} {y}) rotate({angle})">{shape}</g>"#)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrap_graphemes() {
        let cluster = "👨‍👩‍👧‍👧";
        assert_eq!(
            wrap(&cluster.repeat(3), 18., 14.),
            [cluster, cluster, cluster]
        );
        assert_eq!(wrap("e\u{301}\n한글", 18., 14.), ["e\u{301}", "한", "글"]);
        for s in wrap(
            "설치 경로를 선택한 뒤 InstallationLocation을 엽니다",
            90.,
            14.,
        ) {
            assert!(measure(&s, 14.) <= 90.);
        }
    }
}
