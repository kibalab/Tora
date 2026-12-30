//! Dates are UTC minutes from 0000-01-01. Gregorian date arithmetic is
//! independent of locale, timezone and host clock on all targets.
use super::{draw::*, Result};
use std::collections::HashMap;

const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;
fn days_before(y: i64) -> i64 {
    365 * y + (y + 3) / 4 - (y + 99) / 100 + (y + 399) / 400
}
fn month_days(y: i64, m: i64) -> i64 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
fn stamp(raw: &str) -> Result<i64> {
    const BAD: &str = "expected valid YYYY-MM-DD date";
    if !re!(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$").is_match(raw) {
        return Err(BAD.into());
    }
    let year = raw[..4].parse::<i64>().map_err(|_| BAD)?;
    let month = raw[5..7].parse::<i64>().map_err(|_| BAD)?;
    let day = raw[8..].parse::<i64>().map_err(|_| BAD)?;
    if !(1..=12).contains(&month) || !(1..=month_days(year, month)).contains(&day) {
        return Err(BAD.into());
    }
    Ok((days_before(year) + (1..month).map(|m| month_days(year, m)).sum::<i64>() + day - 1) * DAY)
}
fn tick(time: i64, pattern: &str) -> String {
    let mut day = time / DAY;
    let (mut year, mut max) = (0, 10000);
    while year + 1 < max {
        let mid = (year + max) / 2;
        if days_before(mid) > day {
            max = mid;
        } else {
            year = mid;
        }
    }
    day -= days_before(year);
    let mut month = 1;
    while day >= month_days(year, month) {
        day -= month_days(year, month);
        month += 1;
    }
    pattern
        .replace("%Y", &format!("{year:04}"))
        .replace("%y", &format!("{:02}", year % 100))
        .replace("%m", &format!("{month:02}"))
        .replace("%d", &format!("{:02}", day + 1))
        .replace("%H", &format!("{:02}", time % DAY / HOUR))
        .replace("%M", &format!("{:02}", time % HOUR))
}
fn iso(time: i64) -> String {
    tick(
        time,
        if time % DAY == 0 {
            "%Y-%m-%d"
        } else {
            "%Y-%m-%d %H:%M"
        },
    )
}

enum Start<'a> {
    Following,
    Fixed(i64),
    After(Vec<&'a str>),
}
enum End {
    Date(i64),
    Duration(i64),
}
struct Task<'a> {
    line: usize,
    title: String,
    section: String,
    flags: Vec<&'a str>,
    start: Start<'a>,
    end: End,
}
#[derive(Clone, Copy)]
struct Span {
    start: i64,
    end: i64,
}
#[derive(Default)]
struct Plan<'a> {
    tasks: Vec<Task<'a>>,
    names: HashMap<&'a str, usize>,
    title: String,
    section: String,
    axis: &'a str,
    weekends: bool,
}
impl<'a> Plan<'a> {
    fn row(&mut self, input: &'a str, at: usize) -> Result<()> {
        if input.is_empty() {
            return Ok(());
        }
        if let Some(m) = re!(r"^(title|section|dateFormat|axisFormat|todayMarker|excludes)\s+(.+)$")
            .captures(input)
        {
            let key = &m[1];
            let value = m.get(2).unwrap().as_str();
            match key {
                "title" | "section" => {
                    let label = clean(value);
                    if value.encode_utf16().count() > 170 || label.is_empty() {
                        return Err("invalid heading".into());
                    }
                    if key == "title" {
                        self.title = label;
                    } else {
                        if !self.section.is_empty() {
                            return Err("empty section".into());
                        }
                        self.section = label;
                    }
                }
                "axisFormat" => {
                    if value.encode_utf16().count() > 36
                        || !value.contains('%')
                        || re!(r"%(?:[^YymdHM]|$)").is_match(value)
                    {
                        return Err("unsupported axisFormat".into());
                    }
                    self.axis = value;
                }
                "excludes" if value == "weekends" => self.weekends = true,
                "todayMarker" if value == "off" => (),
                "dateFormat" if value == "YYYY-MM-DD" => (),
                _ => return Err(format!("unsupported {key}")),
            }
            return Ok(());
        }
        let (label, rest) = input
            .split_once(':')
            .ok_or("expected task label and schedule")?;
        let title = clean(label);
        if title.is_empty()
            || title.encode_utf16().count() > 200
            || re!(r"^(click|style|link)\s").is_match(input)
        {
            return Err("expected task label and schedule".into());
        }
        if self.tasks.len() >= 90 {
            return Err("too many tasks".into());
        }
        let mut tokens = rest.split(',').map(str::trim).peekable();
        let mut flags = Vec::new();
        while let Some(flag) =
            tokens.next_if(|s| matches!(*s, "done" | "active" | "crit" | "milestone"))
        {
            if flags.contains(&flag) {
                return Err("duplicate status".into());
            }
            flags.push(flag);
        }
        if flags.contains(&"active") && flags.contains(&"done") {
            return Err("conflicting statuses".into());
        }
        let id = re!(r"^(?:[\p{L}_][\p{L}\p{M}\p{N}_.-]*|[0-9]+)$");
        if let Some(name) = tokens.next_if(|s| id.is_match(s)) {
            if self.names.insert(name, self.tasks.len()).is_some() {
                return Err("duplicate task ID".into());
            }
        }
        let mut tokens = tokens.collect::<Vec<_>>();
        if !(1..=2).contains(&tokens.len()) || tokens.contains(&"") {
            return Err("invalid task schedule".into());
        }
        let duration = re!(r"^([0-9]{1,5})([hdw])$");
        if flags.contains(&"milestone") && tokens.len() == 1 && !duration.is_match(tokens[0]) {
            tokens.push("0d");
        }
        let start = if tokens.len() == 1 {
            Start::Following
        } else if re!(r"^after\s").is_match(tokens[0]) {
            let refs = tokens[0].split_whitespace().skip(1).collect::<Vec<_>>();
            if refs.len() > 90 || refs.is_empty() || refs.iter().any(|s| !id.is_match(s)) {
                return Err("invalid dependency".into());
            }
            Start::After(refs)
        } else {
            Start::Fixed(stamp(tokens[0])?)
        };
        let last = tokens[tokens.len() - 1];
        let end = if let Some(m) = duration.captures(last) {
            End::Duration(
                m[1].parse::<i64>().map_err(|_| "invalid task duration")?
                    * match &m[2] {
                        "h" => HOUR,
                        "d" => DAY,
                        _ => 7 * DAY,
                    },
            )
        } else {
            End::Date(stamp(last)?)
        };
        self.tasks.push(Task {
            line: at,
            title,
            flags,
            start,
            end,
            section: std::mem::take(&mut self.section),
        });
        Ok(())
    }
    // Forward references are valid. Cache every resolved interval and mark
    // the current recursion path to reject dependency cycles.
    fn resolve(&self, i: usize, done: &mut [Option<Span>], visiting: &mut [bool]) -> Result<Span> {
        if let Some(span) = done[i] {
            return Ok(span);
        }
        let task = &self.tasks[i];
        let fail = |reason: &str| format!("line {}: {reason}", task.line);
        if visiting[i] {
            return Err(fail("circular task dependency"));
        }
        visiting[i] = true;
        let mut start = match &task.start {
            Start::Following => {
                if i == 0 {
                    return Err(fail("first task needs a fixed start or dependency"));
                }
                self.resolve(i - 1, done, visiting)?.end
            }
            Start::After(refs) => {
                let mut latest = 0;
                for name in refs {
                    let index = self
                        .names
                        .get(name)
                        .ok_or_else(|| fail("unknown task dependency"))?;
                    latest = latest.max(self.resolve(*index, done, visiting)?.end);
                }
                latest
            }
            Start::Fixed(value) => *value,
        };
        let end = match task.end {
            End::Date(date) => date,
            End::Duration(span) if self.weekends && span != 0 => {
                if span % DAY != 0 || start % DAY != 0 {
                    return Err(fail("weekend exclusions need whole days"));
                }
                let weekday = (start / DAY + 5) % 7;
                if weekday >= 5 {
                    start += (7 - weekday) * DAY;
                }
                let last = if weekday >= 5 { 0 } else { weekday } + span / DAY - 1;
                start + span + (last / 5) * 2 * DAY
            }
            End::Duration(span) => start + span,
        };
        if end < start
            || (end == start && !task.flags.contains(&"milestone"))
            || end >= days_before(10000) * DAY
        {
            return Err(fail("invalid end date or duration"));
        }
        visiting[i] = false;
        let span = Span { start, end };
        done[i] = Some(span);
        Ok(span)
    }
}
pub fn gantt(source: &str) -> Result<Drawing> {
    let mut plan = Plan::default();
    let mut rows = source.trim().split('\n');
    if rows.next().unwrap_or("").trim() != "gantt" {
        return Err("line 1: expected gantt".into());
    }
    let mut at = 1;
    for row in rows {
        at += 1;
        plan.row(row.trim(), at)
            .map_err(|e| format!("line {at}: {e}"))?;
    }
    if plan.tasks.is_empty() || !plan.section.is_empty() {
        return Err(format!("line {at}: expected task"));
    }
    let n = plan.tasks.len();
    let mut done = vec![None; n];
    let mut visiting = vec![false; n];
    let ranges = (0..n)
        .map(|i| plan.resolve(i, &mut done, &mut visiting))
        .collect::<Result<Vec<_>>>()?;
    let begin = ranges.iter().map(|r| r.start).min().unwrap_or(0);
    let finish = ranges.iter().map(|r| r.end).fold(begin + HOUR, i64::max);
    let extent = finish - begin;
    let x = |t: i64| rounded(264. + (t - begin) as f64 / extent as f64 * 416., 100.);
    let mut y = 0.;
    let mut body = String::new();
    if !plan.title.is_empty() {
        let title = wrap(&plan.title, 670., 16.);
        y = title.len() as f64 * 22.;
        body += &lines(350., y / 2., &title, "md-bold", 16., "middle");
    }
    let tick_y = y + 19.;
    y += 36.;
    let mut grid = line(254., y, 690., y, "md-rule");
    let top = y;
    for (task, Span { start, end }) in plan.tasks.iter().zip(ranges) {
        let point = task.flags.contains(&"milestone");
        if !task.section.is_empty() {
            let rows = wrap(&task.section, 672., 14.);
            let h = rows.len() as f64 * 20. + 14.;
            body += &rect(1., y, 698., h, "md-subtle", 4.);
            body += &lines(12., y + h / 2., &rows, "md-bold", 14., "start");
            y += h;
        }
        let title = wrap(&task.title, 230., 13.);
        let dates = if point {
            iso((start + end) / 2)
        } else {
            format!("{} → {}", iso(start), iso(end))
        };
        let mut flags = task.flags.clone();
        flags.push(&dates);
        let details = wrap(&flags.join(" · "), 236., 11.);
        let h = title.len() as f64 * 19. + details.len() as f64 * 17. + 14.;
        let center = y + h / 2.;
        body += &lines(
            10.,
            y + 7. + title.len() as f64 * 9.5,
            &title,
            "md-text",
            13.,
            "start",
        );
        body += &lines(
            10.,
            y + h - 7. - details.len() as f64 * 8.5,
            &details,
            "md-muted",
            11.,
            "start",
        );
        let tone = if flags.contains(&"crit") {
            "md-note"
        } else if flags.contains(&"done") {
            "md-mint"
        } else if flags.contains(&"active") {
            "md-fill"
        } else {
            "md-primary"
        };
        if point {
            body += &path(
                &format!("M{} {}l8 8-8 8-8-8Z", x((start + end) / 2), center - 8.),
                tone,
            );
        } else {
            body += &rect(
                x(start),
                center - 8.,
                1f64.max(x(end) - x(start)),
                16.,
                tone,
                4.,
            );
        }
        y += h;
        body += &line(1., y, 699., y, "md-rule");
    }
    grid += &line(254., top, 254., y, "md-rule");
    let pattern = if !plan.axis.is_empty() {
        plan.axis
    } else if extent < 2 * DAY {
        "%m-%d %H:%M"
    } else {
        "%Y-%m-%d"
    };
    let width = measure(&tick(begin, pattern), 11.);
    if width > 195. {
        return Err("line 1: axisFormat is too wide".into());
    }
    let unit = if extent % DAY != 0 { HOUR } else { DAY };
    // Reduce tick density until adjacent formatted labels no longer overlap.
    for count in (1..=6.min(extent / unit)).rev() {
        let mut prev = String::new();
        let mut run = String::new();
        let mut last = f64::NEG_INFINITY;
        for i in 0..=count {
            let time =
                begin + ((i * extent) as f64 / count as f64 / unit as f64).round() as i64 * unit;
            let label = tick(time, pattern);
            if label == prev {
                continue;
            }
            let pos = x(time);
            let (start, align) = if i == 0 {
                (pos, "start")
            } else if i == count {
                (pos - width, "end")
            } else {
                (pos - width / 2., "middle")
            };
            if start < last + 7. {
                run.clear();
                break;
            }
            last = start + width;
            if i > 0 {
                run += &line(pos, top, pos, y, "md-rule md-dashed");
            }
            run += &text(pos, tick_y, &label, "md-muted", 11., align);
            prev = label;
        }
        if !run.is_empty() {
            grid += &run;
            break;
        }
    }
    Ok(Drawing::new(700., y + 1., grid + &body))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plain(s: &str) -> String {
        re!(r"<[^>]+>")
            .replace_all(&gantt(s).unwrap().body, " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    #[test]
    fn durations() {
        let text=plain("gantt\ntitle 문서 공개\ndateFormat YYYY-MM-DD\naxisFormat %m/%d\ntodayMarker off\nsection 초안\n집필 :done, draft, 2024-02-27, 2024-02-29\n검수 :active, 2d\nsection 출판\n인쇄 :crit, 1w\n발매 :milestone, 0d");
        for s in [
            "02/27",
            "done · 2024-02-27 → 2024-02-29",
            "active · 2024-02-29 → 2024-03-02",
            "crit · 2024-03-02 → 2024-03-09",
            "milestone · 2024-03-09",
        ] {
            assert!(text.contains(s), "{text}");
        }
        for date in [
            "0000-01-01",
            "0000-02-29",
            "0001-01-01",
            "1900-03-01",
            "2000-02-29",
            "9999-12-31",
        ] {
            assert_eq!(iso(stamp(date).unwrap()), date);
        }
    }
    #[test]
    fn references_and_exclusions() {
        let s=plain("gantt\n검증 :review, after 준비 2, 6h\n배포 :milestone, after review, 0d\n빌드 :2, 2026-01-02, 12h\n자료 :준비, 2026-01-01, 1d");
        assert!(
            s.contains("검증 2026-01-02 12:00 → 2026-01-02 18:00")
                && s.contains("배포 milestone · 2026-01-02 18:00")
        );
        let s=plain("gantt\nexcludes weekends\n금요일 :first, 2026-01-02, 1d\n다음 작업 :after first, 5d\n나흘간 :2026-01-01, 4d");
        assert!(
            s.contains("다음 작업 2026-01-05 → 2026-01-10")
                && s.contains("나흘간 2026-01-01 → 2026-01-07")
        );
    }
    #[test]
    fn rejects_invalid_schedules() {
        for bad in [
            "dateFormat X",
            "axisFormat %Q",
            "excludes holidays",
            "todayMarker stroke-width:2px",
            "section empty",
            "A :1d",
            "A :2024-02-30, 1d",
            "A :2024-02-01, 0d",
            "A :2024-01-02, 2024-01-01",
            "A :after missing, 1d",
            "A :done, active, 2024-01-02, 2d",
            "A :a, after b, 1d\nB :b, after a, 1d",
            "task :a, 2024-02-29, 1d\nB :a, 2024-02-26, 2d",
            "excludes weekends\nA :2024-02-02, 6h",
        ] {
            assert!(
                gantt(&format!("gantt\n{bad}"))
                    .unwrap_err()
                    .starts_with("line "),
                "{bad}"
            );
        }
        assert!(
            gantt(&format!("gantt\n{}", "작업 :2026-04-01, 2d\n".repeat(91)))
                .unwrap_err()
                .contains("too many tasks")
        );
    }
}
