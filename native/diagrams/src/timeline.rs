use super::{draw::*, Result};

struct Column {
    name: String,
    values: Vec<String>,
    score: u8,
    line: usize,
    section: Option<usize>,
}
struct Section {
    name: String,
    start: usize,
    line: usize,
}
#[derive(Default)]
struct Chart {
    title: String,
    columns: Vec<Column>,
    sections: Vec<Section>,
    actors: Vec<String>,
}
fn label(s: &str, at: usize) -> Result<String> {
    let name = clean(s);
    if name.is_empty() {
        return Err(format!("line {at}: expected a label"));
    }
    if name.encode_utf16().count() > 280 || name.split('\n').count() > 10 {
        return Err(format!("line {at}: label too long"));
    }
    Ok(name)
}

// Preserve literal commas, clock times and quoted colons while separating
// task fields. Split the actor list only after parsing the task.
fn fields(raw: &str, at: usize, delimiter: char, clock: bool) -> Result<Vec<&str>> {
    let mut result = Vec::new();
    let mut quote = None;
    let mut start = 0;
    let mut chars = raw.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            chars.next();
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || c == '`' {
            quote = Some(c);
        } else if c == delimiter {
            if clock {
                let digits_before = raw[..i]
                    .bytes()
                    .rev()
                    .take(3)
                    .take_while(u8::is_ascii_digit)
                    .count();
                let digits_after = raw[i + 1..]
                    .bytes()
                    .take(3)
                    .take_while(u8::is_ascii_digit)
                    .count();
                if (1..=2).contains(&digits_before) && digits_after == 2 {
                    continue;
                }
            }
            result.push(raw[start..i].trim());
            start = i + 1;
        }
    }
    if quote.is_some() {
        return Err(format!("line {at}: unclosed quoted text"));
    }
    result.push(raw[start..].trim());
    Ok(result)
}
fn parse(source: &str, kind: &str) -> Result<Chart> {
    let mut rows = source.trim().split('\n');
    if !rows.next().unwrap_or("").trim().eq_ignore_ascii_case(kind) {
        return Err(format!("line 1: expected {kind}"));
    }
    let mut chart = Chart::default();
    let mut count = 0;
    let check_section = |c: &Chart| -> Result<()> {
        if let Some(s) = c.sections.last().filter(|s| s.start == c.columns.len()) {
            return Err(format!("line {}: empty section", s.line));
        }
        Ok(())
    };
    for (i, row) in rows.enumerate() {
        let row = row.trim();
        let at = i + 2;
        if re!(r"(?i)^%%\{|^(?:click|style|classDef|linkStyle)\s").is_match(row) {
            return Err(format!("line {at}: unsupported directive"));
        }
        if row.is_empty() || row.starts_with("%%") {
            continue;
        }
        if let Some(m) = re!(r"(?i)^title(?:\s|$)").find(row) {
            if !chart.title.is_empty() || !chart.sections.is_empty() || !chart.columns.is_empty() {
                return Err(format!(
                    "line {at}: expected a single title before the data"
                ));
            }
            chart.title = label(&row[m.end()..], at)?;
            continue;
        }
        if let Some(m) = re!(r"(?i)^section(?:\s|$)").find(row) {
            check_section(&chart)?;
            chart.sections.push(Section {
                name: label(&row[m.end()..], at)?,
                start: chart.columns.len(),
                line: at,
            });
            continue;
        }
        let data = fields(row, at, ':', kind == "timeline")?;
        let (name, rest) = (data[0], &data[1..]);
        let section = chart.sections.len().checked_sub(1);
        if kind == "timeline" {
            if !name.is_empty() {
                chart.columns.push(Column {
                    name: label(name, at)?,
                    values: Vec::new(),
                    score: 0,
                    line: at,
                    section,
                });
            }
            let period = chart
                .columns
                .last_mut()
                .filter(|c| c.section == section)
                .ok_or_else(|| {
                    format!("line {at}: event needs a preceding period in this section")
                })?;
            count += rest.len();
            if period.values.len() + rest.len() > 18 || count > 120 {
                return Err(format!("line {at}: too many events"));
            }
            for event in rest {
                period.values.push(label(event, at)?);
            }
        } else {
            if !(1..=2).contains(&rest.len()) || !matches!(rest[0].as_bytes(), [b'1'..=b'5']) {
                return Err(format!(
                    "line {at}: expected a task with score 1 to 5 and optional actors"
                ));
            }
            let mut values = Vec::new();
            if let Some(s) = rest.get(1).filter(|s| !s.is_empty()) {
                for actor in fields(s, at, ',', false)? {
                    let name = label(actor, at)?;
                    if !chart.actors.contains(&name) {
                        chart.actors.push(name.clone());
                    }
                    if chart.actors.len() > 8 {
                        return Err(format!("line {at}: up to 8 actors"));
                    }
                    if !values.contains(&name) {
                        values.push(name);
                    }
                }
            }
            chart.columns.push(Column {
                name: label(name, at)?,
                values,
                score: rest[0].as_bytes()[0] - b'0',
                line: at,
                section,
            });
        }
        if chart.columns.len() > 36 {
            return Err(format!("line {at}: up to 36 columns"));
        }
    }
    check_section(&chart)?;
    if chart.columns.is_empty() {
        return Err(format!("line 1: expected {kind} data"));
    }
    if kind == "timeline" {
        if let Some(c) = chart.columns.iter().find(|c| c.values.is_empty()) {
            return Err(format!(
                "line {}: expected an event for this period",
                c.line
            ));
        }
    }
    Ok(chart)
}

fn dot(x: f64, y: f64, r: f64, cls: &str) -> String {
    format!(r#"<circle cx="{x}" cy="{y}" r="{r}" class="{cls}"/>"#)
}
fn series(i: usize) -> String {
    format!("md-series-{}", 1 + i % 8)
}
struct Headings {
    width: f64,
    step: f64,
    y: f64,
    body: String,
}
fn headings(chart: &Chart, left: f64, desired: f64) -> Headings {
    let n = chart.columns.len();
    let step = desired.max(((280. - left) / n as f64).ceil());
    let width = left + step * n as f64 + 12.;
    let mut y = 2.;
    let mut body = String::new();
    if !chart.title.is_empty() {
        let rows = wrap(&chart.title, (width - 24.).min(600.), 16.);
        let h = rows.len() as f64 * 22.;
        body += &lines(
            width / 2.,
            y + h / 2.,
            &rows,
            "md-text md-bold",
            16.,
            "middle",
        );
        y += h + 16.;
    }
    if !chart.sections.is_empty() {
        let bands: Vec<_> = chart
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let end = chart.sections.get(i + 1).map_or(n, |next| next.start);
                let span = step * (end - s.start) as f64 - 8.;
                (
                    left + step * s.start as f64 + 4.,
                    span,
                    wrap(&s.name, span - 26., 13.),
                )
            })
            .collect();
        let h = 12. + 19. * bands.iter().map(|b| b.2.len()).max().unwrap_or(0) as f64;
        for (i, (x, span, rows)) in bands.into_iter().enumerate() {
            body += &rect(x, y, span, h, "md-subtle", 6.);
            body += &rect(x + 3., y + 4., 3., h - 8., &series(i), 1.5);
            body += &lines(
                x + span / 2.,
                y + h / 2.,
                &rows,
                "md-text md-bold",
                13.,
                "middle",
            );
        }
        y += h + 10.;
    }
    let names: Vec<_> = chart
        .columns
        .iter()
        .map(|c| wrap(&c.name, step - 20., 14.))
        .collect();
    let h = names.iter().map(Vec::len).max().unwrap_or(0) as f64 * 20.;
    for (i, rows) in names.iter().enumerate() {
        body += &lines(
            left + step * (i as f64 + 0.5),
            y + h / 2.,
            rows,
            "md-text md-bold",
            14.,
            "middle",
        );
    }
    Headings {
        width,
        step,
        body,
        y: y + h + 14.,
    }
}
pub fn timeline(source: &str) -> Result<Drawing> {
    let chart = parse(source, "timeline")?;
    let desired = chart
        .columns
        .iter()
        .map(|c| (measure(&c.name, 14.) + 20.).max(widest(&c.values, 13.) + 34.))
        .fold(118., f64::max)
        .min(174.);
    let Headings {
        width,
        step,
        y,
        mut body,
    } = headings(&chart, 12., desired);
    body += &line(4., y, width - 3., y, "md-line");
    body += &tip("arrow", width - 2., y, 0.);
    let mut height = 0f64;
    for (i, col) in chart.columns.iter().enumerate() {
        let x = 12. + step * (i as f64 + 0.5);
        let mut bottom = y + 5.;
        for event in &col.values {
            let rows = wrap(event, step - 34., 13.);
            let size = 19. * rows.len() as f64 + 16.;
            let edge = bottom + 12.;
            body += &line(x, bottom, x, edge, "md-rule");
            body += &rect(x - step / 2. + 6., edge, step - 12., size, "md-node", 7.);
            body += &lines(x, edge + size / 2., &rows, "md-text", 13., "middle");
            bottom = edge + size;
        }
        body += &dot(x, y, 8., "md-mask");
        body += &dot(x, y, 5., &series(col.section.unwrap_or(i)));
        height = height.max(bottom + 2.);
    }
    Ok(Drawing::new(width, height, body))
}
pub fn journey(source: &str) -> Result<Drawing> {
    let chart = parse(source, "journey")?;
    let left = (widest(&chart.actors, 13.) + 24.).clamp(32., 126.);
    let desired = chart
        .columns
        .iter()
        .map(|c| measure(&c.name, 14.) + 24.)
        .fold(92., f64::max)
        .min(148.);
    let Headings {
        width,
        step,
        y: top,
        mut body,
    } = headings(&chart, left, desired);
    let at = |score: u8| top + 14. + 30. * (5 - score) as f64;
    let center = |i: usize| left + step * (i as f64 + 0.5);
    for score in (1..=5).rev() {
        let y = at(score);
        body += &text(left - 12., y, &score.to_string(), "md-muted", 12., "end");
        body += &line(left, y, width - 12., y, "md-rule md-dashed");
    }
    let points: Vec<_> = chart
        .columns
        .iter()
        .enumerate()
        .map(|(i, c)| (center(i), at(c.score)))
        .collect();
    if points.len() > 1 {
        let d = points
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{}{x} {y}", if i == 0 { "M" } else { "L" }))
            .collect::<String>();
        body += &path(&d, "md-line md-track-1");
    }
    for (i, (x, y)) in points.into_iter().enumerate() {
        body += &dot(x, y, 11., "md-node md-track-1");
        body += &text(
            x,
            y,
            &chart.columns[i].score.to_string(),
            "md-accent md-bold",
            12.,
            "middle",
        );
    }
    // Participation dots align under the corresponding task, even if actor
    // names wrap or the same actor appears twice in the data.
    let mut y = at(1) + 16.;
    if !chart.actors.is_empty() {
        y += 9.;
        body += &line(2., y, width - 12., y, "md-rule");
        y += 5.;
        for (i, actor) in chart.actors.iter().enumerate() {
            let rows = wrap(actor, left - 18., 13.);
            let h = rows.len() as f64 * 19. + 9.;
            let middle = y + h / 2.;
            body += &lines(left - 12., middle, &rows, "md-text", 13., "end");
            body += &line(left, middle, width - 12., middle, "md-rule md-dashed");
            for (j, c) in chart.columns.iter().enumerate() {
                if !c.values.contains(actor) {
                    continue;
                }
                body += &dot(center(j), middle, 7., "md-mask");
                body += &dot(center(j), middle, 4.5, &series(i));
            }
            y += h;
        }
    }
    Ok(Drawing::new(width, y + 1., body))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timeline_periods() {
        let d=timeline("timeline\ntitle 출시 일정\nsection 준비\n09:30 : 문서 작성 : \"확인: 완료\"\n: 기능 검수\nsection 공개\n14:00 : 서비스 시작\n2026:2027").unwrap();
        let labels: Vec<_> = re!(r#"<tspan x="([\d.]+)" y="([\d.]+)">([^<]*)</tspan>"#)
            .captures_iter(&d.body)
            .collect();
        let x = |s: &str| {
            labels.iter().find(|m| &m[3] == s).unwrap()[1]
                .parse::<f64>()
                .unwrap()
        };
        assert_eq!(x("문서 작성"), x("09:30"));
        assert_eq!(x("기능 검수"), x("09:30"));
        assert!(x("14:00") > x("09:30"));
        assert_eq!(x("2027"), x("2026"));
        assert_eq!(d.body.matches("r=\"5\" class=\"md-series-2\"").count(), 2);
    }
    #[test]
    fn participation() {
        let d=journey("journey\ntitle 메신저 공유\nsection 작성\n캡처 : 1 : 개발자, 개발자\n확인 : 3 : 개발자, \"A, B\"\nsection 검토\n공유 : 5 : \"A, B\"").unwrap();
        assert_eq!(d.body.matches("r=\"4.5\" class=\"md-series-").count(), 4);
        assert_eq!(d.body.matches("개발자").count(), 1);
        assert!(d.body.contains("A, B"));
        assert!(!journey("journey\n\"시작: 문서 열기\":4")
            .unwrap()
            .body
            .contains("md-series-"));
    }
    #[test]
    fn malformed() {
        for s in [
            "timeline\nPeriod",
            "timeline\nDay : \"missing",
            "timeline\nA : Entry\nsection Next\n : Lost",
            "timeline\nclick A \"x\"",
            "timeline\nsection Unused",
        ] {
            assert!(timeline(s).unwrap_err().starts_with("line "));
        }
        for score in ["0", "-1", "6", "2.5", ""] {
            assert!(journey(&format!("journey\nStep : {score} : Reader"))
                .unwrap_err()
                .contains("score"));
        }
        assert!(journey("journey\nRead: 3: A,B,C,D,E,F,G,H,I")
            .unwrap_err()
            .contains("actors"));
        assert!(timeline(&format!("timeline\nA{}", " : event".repeat(19)))
            .unwrap_err()
            .contains("events"));
    }
}
