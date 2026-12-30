use super::{draw::*, Result};
const TOO_TALL: &str = "sequenceDiagram too tall, split the interaction into smaller diagrams";
struct Person {
    key: String,
    label: String,
    actor: bool,
    declared: bool,
    depth: usize,
}
enum Event {
    Message {
        from: usize,
        to: usize,
        label: String,
        number: String,
        dashed: bool,
        head: &'static str,
        both: bool,
        change: String,
    },
    Activation {
        who: usize,
        on: bool,
    },
    Note {
        from: usize,
        to: usize,
        side: String,
        label: String,
    },
    Fragment {
        branch: bool,
        keyword: String,
        label: String,
    },
    End,
}
const ID: &str = r#"("(?:[^"\\]|\\.)+"|'(?:[^'\\]|\\.)+'|[\p{L}\p{N}_.$][\p{L}\p{M}\p{N}_.$]*(?:-[\p{L}\p{M}\p{N}_.$]+)*)"#;
macro_rules! rule {
    ($pat:literal) => {{
        static RULE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(&$pat.replace("@id", ID)).expect("sequence regex")
        });
        &*RULE
    }};
}
fn literal(s: &str) -> String {
    if let Some(inner) = s.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        clean(&inner.replace("\\'", "'"))
    } else {
        clean(s)
    }
}
#[derive(Default)]
struct Sequence {
    people: Vec<Person>,
    events: Vec<Event>,
    stack: Vec<(String, usize)>,
    title: String,
    max_depth: usize,
    step: usize,
    counter: usize,
}
impl Sequence {
    fn person(&mut self, name: &str) -> Result<usize> {
        let key = literal(name);
        if key.is_empty() {
            return Err("empty participant name".into());
        }
        if let Some(i) = self.people.iter().position(|p| p.key == key) {
            return Ok(i);
        }
        if self.people.len() >= 16 {
            return Err("at most 16 participants".into());
        }
        self.people.push(Person {
            label: key.clone(),
            key,
            actor: false,
            declared: false,
            depth: 0,
        });
        Ok(self.people.len() - 1)
    }
    fn change(&mut self, who: usize, on: bool) -> Result<()> {
        let level = &mut self.people[who].depth;
        if on {
            *level += 1;
        } else {
            *level = level
                .checked_sub(1)
                .ok_or("cannot deactivate an inactive participant")?;
        }
        if *level > 6 {
            return Err("at most 6 nested activations".into());
        }
        Ok(())
    }
    fn statement(&mut self, n: usize, row: &str) -> Result<()> {
        if row.is_empty() {
            return Ok(());
        }
        if row.encode_utf16().count() > 2048 {
            return Err("statement exceeds 2048 characters".into());
        }
        if row.bytes().any(|b| b < 32 && b != 9) {
            return Err("invalid control character".into());
        }
        if let Some(m) =
            rule!(r"^@id\s*(<<--?>>|--?(?:>>?|[x)]))\s*([+-]?)\s*@id\s*:\s*(.*)$").captures(row)
        {
            let from = self.person(&m[1])?;
            let to = self.person(&m[4])?;
            let (arrow, flag) = (&m[2], &m[3]);
            match flag {
                "+" => self.change(to, true)?,
                "-" => self.change(from, false)?,
                _ => (),
            }
            let head = if arrow.ends_with(">>") {
                "arrow"
            } else if arrow.ends_with(')') {
                "open"
            } else if arrow.ends_with('x') {
                "cross"
            } else {
                "none"
            };
            let number = if self.step > 0 {
                (self.counter as f64 / 100.).to_string()
            } else {
                String::new()
            };
            self.events.push(Event::Message {
                from,
                to,
                label: literal(&m[5]),
                number,
                dashed: arrow.contains("--"),
                head,
                both: arrow.starts_with("<<"),
                change: flag.into(),
            });
            self.counter += self.step;
        } else if let Some(m) =
            rule!(r"(?i)^(actor|participant)\s+@id(?:\s+as\s+(.+))?$").captures(row)
        {
            let i = self.person(&m[2])?;
            let p = &mut self.people[i];
            if p.declared {
                return Err("duplicate participant declaration".into());
            }
            p.declared = true;
            p.actor = m[1].eq_ignore_ascii_case("actor");
            p.label = literal(m.get(3).map_or(&m[2], |m| m.as_str()));
            if p.label.is_empty() {
                return Err("empty participant alias".into());
            }
        } else if let Some(m) = rule!(r"(?i)^(activate|deactivate)\s+@id$").captures(row) {
            let who = self.person(&m[2])?;
            let on = m[1].eq_ignore_ascii_case("activate");
            self.change(who, on)?;
            self.events.push(Event::Activation { who, on });
        } else if let Some(m) =
            rule!(r"(?i)^note\s+(left\s+of|right\s+of|over)\s+@id(?:\s*,\s*@id)?\s*:\s*(.+)$")
                .captures(row)
        {
            let side = m[1].split_whitespace().next().unwrap().to_ascii_lowercase();
            if m.get(3).is_some() && side != "over" {
                return Err("a side note must name one participant".into());
            }
            let from = self.person(&m[2])?;
            let to = if let Some(to) = m.get(3) {
                self.person(to.as_str())?
            } else {
                from
            };
            self.events.push(Event::Note {
                from,
                to,
                side,
                label: literal(&m[4]),
            });
        } else if let Some(m) = re!(
            r"(?i)^autonumber(?:\s+([0-9]{1,4}(?:\.[0-9]{1,2})?)\s+([0-9]{1,4}(?:\.[0-9]{1,2})?))?$"
        )
        .captures(row)
        {
            let value = |i| {
                (m.get(i).map_or(1., |m| m.as_str().parse::<f64>().unwrap()) * 100.).round()
                    as usize
            };
            self.counter = value(1);
            self.step = value(2);
            if self.step == 0 {
                return Err("autonumber increment must be positive".into());
            }
        } else if let Some(m) = re!(r"(?i)^title(?:\s+|:\s*)(.+)$").captures(row) {
            if !self.title.is_empty() {
                return Err("duplicate title".into());
            }
            self.title = literal(&m[1]);
        } else if let Some(m) =
            re!(r"(?i)^(loop|opt|alt|par|critical|break|and|else|option)(?:\s+(.+))?$")
                .captures(row)
        {
            let keyword = m[1].to_ascii_lowercase();
            let label = literal(m.get(2).map_or("", |m| m.as_str()));
            let parent = match keyword.as_str() {
                "else" => "alt",
                "and" => "par",
                "option" => "critical",
                _ => "",
            };
            if !parent.is_empty() {
                if self.stack.last().is_none_or(|g| g.0 != parent) {
                    return Err(format!("{keyword} requires {parent}"));
                }
            } else {
                if self.stack.len() >= 6 {
                    return Err("at most 6 nested fragments".into());
                }
                self.stack.push((keyword.clone(), n));
                self.max_depth = self.max_depth.max(self.stack.len());
            }
            self.events.push(Event::Fragment {
                branch: !parent.is_empty(),
                keyword,
                label,
            });
        } else if row.eq_ignore_ascii_case("end") {
            self.stack.pop().ok_or("unexpected end")?;
            self.events.push(Event::End);
        } else {
            return Err("unsupported or malformed statement".into());
        }
        Ok(())
    }
}

pub fn sequence(source: &str) -> Result<Drawing> {
    let mut input = source.lines();
    if input.next().unwrap_or("").trim() != "sequenceDiagram" {
        return Err("Expected sequenceDiagram on line 1".into());
    }
    let mut seq = Sequence::default();
    for (i, row) in input.enumerate() {
        let n = i + 2;
        seq.statement(n, row.trim())
            .map_err(|e| format!("sequenceDiagram line {n}: {e}"))?;
    }
    if let Some((key, n)) = seq.stack.last() {
        return Err(format!("sequenceDiagram line {n}: missing end for {key}"));
    }
    let Sequence {
        people,
        title,
        events,
        max_depth,
        ..
    } = seq;
    if people.is_empty() {
        return Err("sequenceDiagram needs a participant".into());
    }
    let last = people.len() - 1;
    let at_edge = |name: &str, i: usize| {
        events
            .iter()
            .any(|e| matches!(e,Event::Note{from,side,..} if *from==i&&side==name))
    };
    let left = if at_edge("left", 0) { 166f64 } else { 88. };
    let right = if last == 0 {
        220.
    } else if at_edge("right", last) {
        166.
    } else {
        88.
    };
    let gap = match last {
        1 => 246.,
        2 => ((596. - left - right) / 2.).floor(),
        _ => 186.,
    };
    let width = left + last as f64 * gap + right;
    let inset = 10. + max_depth as f64 * 7.;
    let x = |i: usize| left + i as f64 * gap;
    let labels: Vec<_> = people
        .iter()
        .map(|p| wrap(&p.label, (gap - 36.).min(126.), 14.))
        .collect();
    let head_height = labels
        .iter()
        .zip(&people)
        .map(|(rows, p)| rows.len() as f64 * 20. + if p.actor { 41. } else { 20. })
        .fold(0., f64::max);
    let mut frames = Vec::new();
    let mut rails = String::new();
    let mut bars = Vec::new();
    let mut front = String::new();
    let mut groups: Vec<(f64, f64)> = Vec::new();
    let mut y = 2.;
    if !title.is_empty() {
        let rows = wrap(&title, width - 24., 16.);
        let h = rows.len() as f64 * 22.;
        front += &lines(width / 2., y + h / 2., &rows, "md-bold", 16., "middle");
        y += h + 14.;
    }
    let top = y + head_height;
    for (i, rows) in labels.iter().enumerate() {
        let cx = x(i);
        if people[i].actor {
            let cy = top - rows.len() as f64 * 20. - 22.;
            front += &rect(cx - 5., cy - 13., 10., 10., "md-primary", 5.);
            front += &path(
                &format!(
                    "M{cx} {}v13m-10 -8h20M{} {}l8 -8 8 8",
                    cy - 3.,
                    cx - 8.,
                    cy + 17.
                ),
                "md-line",
            );
            front += &lines(
                cx,
                top - rows.len() as f64 * 10.,
                rows,
                "md-bold",
                14.,
                "middle",
            );
        } else {
            let w = 92f64.max(widest(rows, 14.) + 24.);
            let h = rows.len() as f64 * 20. + 20.;
            front += &rect(cx - w / 2., top - h, w, h, "md-primary", 8.);
            front += &lines(cx, top - h / 2., rows, "md-bold", 14., "middle");
        }
    }
    let mut running = vec![Vec::<f64>::new(); people.len()];
    let port = |i: usize, dir: f64, depth: usize| {
        x(i) + if depth == 0 {
            0.
        } else {
            (depth - 1) as f64 * 5. + dir * 5.
        }
    };
    let mut finish = |i: usize, end: f64, stack: &mut Vec<f64>| {
        let start = stack.pop().expect("activation validated in parser");
        bars.push(rect(
            x(i) + stack.len() as f64 * 5. - 5.,
            start - 3.,
            10.,
            end - start + 6.,
            "md-primary",
            2.,
        ));
    };
    y = top + 10.;
    for event in events {
        match event {
            Event::Message {
                from,
                to,
                label,
                number,
                dashed,
                head,
                both,
                change,
            } => {
                let same = from == to;
                let direction = if from > to || (same && last > 0 && from == last) {
                    -1.
                } else {
                    1.
                };
                let start = port(from, direction, running[from].len());
                let target = port(
                    to,
                    if same { direction } else { -direction },
                    running[to].len() + usize::from(change == "+"),
                );
                let edge = if !same {
                    target
                } else if last == 0 {
                    width - inset
                } else {
                    let next = if direction < 0. { from - 1 } else { from + 1 };
                    port(next, -direction, running[next].len())
                };
                let near = if same && direction * (target - start) > 0. {
                    target
                } else {
                    start
                };
                let cx = (near + edge) / 2.;
                let available = 390f64.min((edge - near).abs() - 18.);
                let badge = if !number.is_empty() {
                    measure(&number, 11.) + 12.
                } else {
                    0.
                };
                let stacked = badge > 0. && available - badge < 60.;
                let pad = if stacked || badge == 0. {
                    0.
                } else {
                    badge + 6.
                };
                let rows = wrap(&label, available - pad, 13.);
                let caption = widest(&rows, 13.) + pad;
                let height = rows.len() as f64 * 18.;
                let cy = y + 4. + height / 2. + if stacked { 21. } else { 0. };
                if from.abs_diff(to) > 1 {
                    front += &rect(
                        cx - caption / 2. - 4.,
                        y + 2.,
                        caption + 8.,
                        height + 4.,
                        "md-mask",
                        4.,
                    );
                }
                if badge > 0. {
                    let (bx, by) = if stacked {
                        (cx, y + 12.)
                    } else {
                        (cx - (caption - badge) / 2., cy)
                    };
                    front += &rect(bx - badge / 2., by - 9., badge, 18., "md-primary", 8.);
                    front += &text(bx, by, &number, "md-accent", 11., "middle");
                }
                front += &spans(cx + pad / 2., cy, &rows, "md-text", 13., "middle", 18.);
                let sy = cy + height / 2. + 6.;
                let ty = sy + if same { 21. } else { 0. };
                let style = if dashed {
                    "md-line md-dashed"
                } else {
                    "md-line"
                };
                if same {
                    let turn = near + direction * 48f64.min(available / 2.);
                    front += &path(&format!("M{start} {sy}H{turn}V{ty}H{target}"), style);
                } else {
                    front += &line(start, sy, target, ty, style);
                }
                if both {
                    front += &tip(head, start, sy, if direction > 0. { 180. } else { 0. });
                }
                front += &tip(
                    head,
                    target,
                    ty,
                    if (direction > 0.) != same { 0. } else { 180. },
                );
                if change == "+" {
                    running[to].push(ty);
                }
                if change == "-" {
                    finish(from, ty, &mut running[from]);
                }
                y = ty + 13.;
            }
            Event::Activation { who, on } => {
                if on {
                    running[who].push(y);
                } else {
                    finish(who, y, &mut running[who]);
                }
                y += 5.;
            }
            Event::Note {
                from,
                to,
                side,
                label,
            } => {
                let (a, b) = (from.min(to), from.max(to));
                let from = if side == "right" {
                    port(b, 1., running[b].len()) + 12.
                } else if a == 0 {
                    inset
                } else {
                    port(a - 1, 1., running[a - 1].len()) + 12.
                };
                let until = if side == "left" {
                    port(a, -1., running[a].len()) - 12.
                } else if b == last {
                    width - inset
                } else {
                    port(b + 1, -1., running[b + 1].len()) - 12.
                };
                let span = x(b) - x(a);
                let w = (until - from)
                    .min(span + 218.)
                    .min((span + 64.).max(measure(&label, 13.) + 24.));
                let middle = if side == "over" {
                    (x(a) + x(b)) / 2.
                } else {
                    (from + until) / 2.
                };
                let at = from.max((middle - w / 2.).min(until - w));
                let rows = wrap(&label, w - 22., 13.);
                let h = rows.len() as f64 * 18. + 16.;
                front += &rect(at, y + 3., w, h, "md-note", 6.);
                front += &spans(
                    at + w / 2.,
                    y + 3. + h / 2.,
                    &rows,
                    "md-text",
                    13.,
                    "middle",
                    18.,
                );
                y += h + 13.;
            }
            Event::End => {
                let (start, edge) = groups.pop().expect("fragment validated in parser");
                frames.push(rect(
                    edge,
                    start,
                    width - edge * 2.,
                    y + 2. - start,
                    "md-panel",
                    8.,
                ));
                y += 13.;
            }
            Event::Fragment {
                branch,
                keyword,
                label,
            } => {
                if !branch {
                    groups.push((y, groups.len() as f64 * 7. + 2.));
                }
                let edge = groups.last().expect("fragment validated in parser").1;
                if branch {
                    front += &line(edge, y, width - edge, y, "md-rule md-dashed");
                }
                let tag = measure(&keyword, 12.) + 18.;
                let rows = wrap(&label, width - edge * 2. - tag - 36., 13.);
                let cy = y + 9. + rows.len() as f64 * 9.;
                let start = edge + tag + 20.;
                front += &rect(edge + 9., cy - 10., tag, 20., "md-subtle", 5.);
                front += &text(
                    edge + 9. + tag / 2.,
                    cy,
                    &keyword,
                    "md-accent",
                    12.,
                    "middle",
                );
                if !label.is_empty() {
                    front += &rect(
                        start - 4.,
                        y + 7.,
                        widest(&rows, 13.) + 8.,
                        rows.len() as f64 * 18. + 4.,
                        "md-mask",
                        3.,
                    );
                    front += &spans(start, cy, &rows, "md-bold", 13., "start", 18.);
                }
                y += 18. + rows.len() as f64 * 18.;
            }
        }
        if y > 16000. {
            return Err(TOO_TALL.into());
        }
    }
    y += 6.;
    let repeat = y > 490.;
    for (i, rows) in labels.iter().enumerate() {
        let cx = x(i);
        rails += &line(cx, top + 2., cx, y, "md-rule md-dashed");
        while !running[i].is_empty() {
            finish(i, y - 3., &mut running[i]);
        }
        if repeat {
            front += &spans(
                cx,
                y + 9. + rows.len() as f64 * 9.,
                rows,
                "md-muted",
                13.,
                "middle",
                18.,
            );
        } else {
            rails += &line(cx - 4., y, cx + 4., y, "md-rule");
        }
    }
    let height = y + if repeat {
        13. + labels.iter().map(Vec::len).max().unwrap_or(0) as f64 * 18.
    } else {
        2.
    };
    if height > 16000. {
        return Err(TOO_TALL.into());
    }
    frames.reverse();
    bars.reverse();
    Ok(Drawing::new(
        width,
        height,
        frames.concat() + &rails + &bars.concat() + &front,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn render(s: &str) -> Result<Drawing> {
        sequence(&format!("sequenceDiagram\n{s}"))
    }
    #[test]
    fn actors_and_arrows() {
        let d=render("title 저장 요청\nactor U as \"요청자\"\nparticipant client-app as \"파일 관리 화면\"\nparticipant \"백업 서버\"\nU->>+client-app: 파일 선택\nclient-app->>+\"백업 서버\": 파일 저장\n\"백업 서버\"-->>-client-app: 저장 주소\nclient-app-->>-U: 화면 갱신").unwrap();
        assert!(d.width + 44. <= 640.);
        assert_eq!(d.body.matches("class=\"md-tip\"").count(), 4);
        assert_eq!(d.body.matches("class=\"md-line md-dashed\"").count(), 2);
        for a in [
            "->", "-->", "->>", "-->>", "-)", "--)", "-x", "--x", "<<->>", "<<-->>",
        ] {
            let d = render(&format!("Client{a}Store: payload")).unwrap();
            let tips = if a.starts_with("<<") {
                2
            } else {
                usize::from(!a.ends_with("->"))
            };
            assert_eq!(d.body.matches("<g transform=\"translate").count(), tips);
        }
    }
    #[test]
    fn nested() {
        let d=render("autonumber 1.25 0.1\nloop daily\npar store\nA->>B: put\nand publish\nalt ready\nNote over A,B: bounded<br/>notice\nA->>B: send\nelse broken\ncritical recovery\nB-->>A: retry\noption timeout\nbreak exit\nB--xA: abort\nend\nend\nend\nend\nend").unwrap();
        assert_eq!(d.body.matches("class=\"md-panel\"").count(), 5);
        for n in ["1.25", "1.35", "1.45", "1.55"] {
            assert!(d.body.contains(&format!(">{n}<")));
        }
        let d = render(
            "activate 서비스\n서비스->>+서비스: 재시도\n서비스-->>-서비스: 성공\ndeactivate 서비스",
        )
        .unwrap();
        assert_eq!(re!(r"H[\d.]+V[\d.]+H").find_iter(&d.body).count(), 2);
    }
    #[test]
    fn invalid() {
        for input in [
            "link A: demo",
            "deactivate B",
            "else fallback",
            "end",
            "A=>B: hi",
            "participant A@{ type: queue }",
            "loop test\nA->>B: work",
        ] {
            assert!(render(input).unwrap_err().contains("line 2"), "{input}");
        }
        assert!(render("par start\nelse no\nend")
            .unwrap_err()
            .contains("line 3"));
        assert!(render(&"activate A\n".repeat(7))
            .unwrap_err()
            .contains("nested activations"));
        assert!(render(&"opt x\n".repeat(7))
            .unwrap_err()
            .contains("nested fragments"));
    }
}
