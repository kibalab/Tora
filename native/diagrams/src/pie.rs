use super::draw::*;
use super::Result;
use std::f64::consts::{PI, TAU};

pub fn pie(source: &str) -> Result<Drawing> {
    let mut rows = source.split('\n');
    let header = re!(r"(?i)^pie(?:\s+(showData))?(?:\s+title\s+(.+))?$")
        .captures(rows.next().unwrap_or(""))
        .ok_or("Expected pie [showData] [title ...]")?;
    let mut title = header.get(2).map_or("", |m| m.as_str());
    let mut slices = Vec::new();
    let mut sum = 0.;
    for (i, row) in rows.enumerate() {
        let row = row.trim();
        if row.is_empty() {
            continue;
        }
        if title.is_empty() && re!(r"(?i)^title\s+").is_match(row) {
            title = row[6..].trim();
            continue;
        }
        let invalid = || {
            format!(
                "line {}: expected \"label\" and a non-negative value",
                i + 2
            )
        };
        let m = re!(r#"^"((?:[^"\\]|\\.)+)"\s*:\s*([0-9]+(?:\.[0-9]+)?)\s*;?$"#)
            .captures(row)
            .ok_or_else(invalid)?;
        let name = clean(&m[1]);
        if name.is_empty() || m[2].len() > 16 {
            return Err(invalid());
        }
        if slices.len() >= 8 {
            return Err("Maximum 8 slices".into());
        }
        let value = m[2].parse::<f64>().map_err(|_| invalid())?;
        sum += value;
        slices.push((wrap(&name, 170., 14.), value));
    }
    if sum == 0. {
        return Err("Pie chart needs at least one positive value".into());
    }
    let labels: Vec<_> = slices
        .iter()
        .map(|(_, v)| {
            let pct = v / sum * 100.;
            let value = if header.get(1).is_some() {
                format!("{v}  ·  ")
            } else {
                String::new()
            };
            let label = if pct > 0. && pct < 0.1 {
                "<0.1".into()
            } else {
                rounded(pct, 10.).to_string()
            };
            format!("{value}{label}%")
        })
        .collect();
    let legend_h = slices
        .iter()
        .map(|(n, _)| 20. * n.len() as f64 + 16.)
        .sum::<f64>();
    let width = 390f64.max(
        250. + slices
            .iter()
            .map(|(n, _)| widest(n, 14.))
            .fold(0., f64::max)
            + widest(&labels, 13.),
    );
    let heading = if !title.is_empty() {
        wrap(&clean(title), width, 16.)
    } else {
        vec![]
    };
    let top = if heading.is_empty() {
        0.
    } else {
        heading.len() as f64 * 22. + 16.
    };
    let height = top + 176f64.max(legend_h);
    let cy = (height + top) / 2.;
    let mut body = if heading.is_empty() {
        String::new()
    } else {
        lines(
            width / 2.,
            heading.len() as f64 * 11.,
            &heading,
            "md-text md-bold",
            16.,
            "middle",
        )
    };
    let mut offset = 0.;
    let mut y = cy - legend_h / 2.;
    let point = |a: f64, r: f64| {
        format!(
            "{} {}",
            rounded(88. + a.sin() * r, 10000.),
            rounded(cy - a.cos() * r, 10000.)
        )
    };
    for (i, (name, value)) in slices.iter().enumerate() {
        let cls = format!("md-series-{}", i + 1);
        let a = (offset / sum) * TAU;
        offset += value;
        let b = (offset / sum) * TAU;
        let large = usize::from(b - a > PI);
        let r = 88. * 0.57;
        if *value == sum {
            body += &format!(
                r#"<circle class="{cls}" cx="88" cy="{cy}" r="88"/><circle class="md-mask" cx="88" cy="{cy}" r="{r}"/>"#
            );
        } else if *value > 0. {
            body += &path(
                &format!(
                    "M{}A88 88 0 {large} 1 {}L{}A{r} {r} 0 {large} 0 {}Z",
                    point(a, 88.),
                    point(b, 88.),
                    point(b, r),
                    point(a, r)
                ),
                &format!("{cls} md-slice"),
            );
        }
        let center = y + 8. + name.len() as f64 * 10.;
        body += &rect(208., center - 5., 10., 10., &cls, 3.);
        body += &lines(228., center, name, "md-text", 14., "start");
        body += &text(width, center, &labels[i], "md-text md-bold", 13., "end");
        y += name.len() as f64 * 20. + 16.;
    }
    Ok(Drawing::new(width, height, body))
}

#[cfg(test)]
mod tests {
    use crate::render;
    #[test]
    fn values_and_metadata() {
        let html = render(
            "pie showData\naccTitle: 용량\n\"그림\" : 3\n\"음악\" : 1\n\"문서\" : 0",
            "",
            "ko",
            0,
        );
        assert!(html.contains("aria-label=\"용량\"") && html.contains("3  ·  75%"));
        assert_eq!(html.matches("md-slice").count(), 2);
        assert!(render("pie title 상태\n\"완료\":2", "", "ko", 0)
            .contains("<circle class=\"md-series-1\""));
        for data in [
            "\"항목\": 0",
            "\"항목\": -4",
            "\"항목\": 1e395",
            &"\"항목\": 1\n".repeat(9),
        ] {
            assert!(render(&format!("pie\n{data}"), "", "ko", 0).contains("kd-diagram-error"));
        }
    }
}
