//! Git history drawings model commits and branch positions in memory. No
//! command, branch or label from the document ever reaches a system shell.
use super::{draw::*, Result};
use std::collections::HashMap;
#[derive(Default)]
struct Branch {
    name: String,
    order: i32,
    lane: usize,
    head: Option<usize>,
}
struct Commit {
    id: String,
    branch: usize,
    kind: String,
    tags: Vec<String>,
    parent: Option<usize>,
    merge: Option<usize>,
    pick: Option<usize>,
}
struct History {
    branches: Vec<Branch>,
    commits: Vec<Commit>,
    current: usize,
}
fn word(input: &mut &str) -> Result<String> {
    let m = re!(r#"^("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|[\p{L}\p{N}\p{M}_./@+#-]+)(?:\s|$)"#)
        .captures(input)
        .ok_or("expected a name or quoted value")?;
    *input = input[m[0].len()..].trim_start();
    let v = &m[1];
    let value = if v.starts_with('\'') {
        v[1..v.len() - 1].replace("\\'", "'").trim().to_owned()
    } else {
        clean(v)
    };
    if value.is_empty() || value.encode_utf16().count() > 120 {
        return Err("names and labels must be 1–120 characters".into());
    }
    Ok(value)
}
impl History {
    fn parse(&mut self, row: &str) -> Result<()> {
        if row.is_empty() {
            return Ok(());
        }
        if row.encode_utf16().count() > 1024 || row.bytes().any(|b| b < 32 && b != 9) {
            return Err("invalid or oversized statement".into());
        }
        let command = row.split_whitespace().next().ok_or("unsupported command")?;
        let mut rest = row[command.len()..].trim_start();
        let name = match command {
            "branch" | "checkout" | "switch" | "merge" => word(&mut rest)?,
            "commit" | "cherry-pick" => String::new(),
            _ => return Err("unsupported command".into()),
        };
        let mut attrs = HashMap::new();
        let mut tags = Vec::new();
        while !rest.is_empty() {
            let invalid = || format!("unsupported {command} attribute");
            let m = re!(r"^(id|tag|type|order|parent)\s*:\s*")
                .captures(rest)
                .ok_or_else(invalid)?;
            let key = m[1].to_owned();
            if !matches!(
                (command, key.as_str()),
                ("branch", "order")
                    | ("cherry-pick", "id" | "parent" | "tag")
                    | ("commit" | "merge", "id" | "type" | "tag")
            ) {
                return Err(invalid());
            }
            rest = &rest[m[0].len()..];
            if key == "tag" {
                if tags.len() >= 4 {
                    return Err("at most 4 tags per commit".into());
                }
                tags.push(word(&mut rest)?);
            } else {
                if attrs.contains_key(&key) {
                    return Err(format!("duplicate {key}"));
                }
                attrs.insert(key, word(&mut rest)?);
            }
        }
        let branch = self.branches.iter().position(|b| b.name == name);
        let parent = self.branches[self.current].head;
        let mut merge = None;
        let mut pick = None;
        match command {
            "branch" => {
                if branch.is_some() {
                    return Err("duplicate branch".into());
                }
                if self.branches.len() >= 16 {
                    return Err("at most 16 branches".into());
                }
                let order = if let Some(s) = attrs.get("order") {
                    if !re!(r"^[0-9]{1,4}$").is_match(s) {
                        return Err("invalid branch order".into());
                    }
                    s.parse().map_err(|_| "invalid branch order")?
                } else {
                    -1
                };
                self.current = self.branches.len();
                self.branches.push(Branch {
                    name,
                    order,
                    head: parent,
                    lane: 0,
                });
                return Ok(());
            }
            "checkout" | "switch" => {
                self.current = branch.ok_or("unknown branch")?;
                return Ok(());
            }
            "merge" => {
                let other = branch.ok_or("unknown merge branch")?;
                if other == self.current {
                    return Err("cannot merge a branch into itself".into());
                }
                merge = self.branches[other].head;
                if merge.is_none() || parent.is_none() || merge == parent {
                    return Err("merge needs two distinct heads".into());
                }
            }
            "cherry-pick" => {
                let i = self
                    .commits
                    .iter()
                    .position(|c| attrs.get("id") == Some(&c.id))
                    .ok_or("unknown cherry-pick commit")?;
                let c = &self.commits[i];
                if parent.is_none() || c.branch == self.current || parent == Some(i) {
                    return Err("cherry-pick needs a different source branch".into());
                }
                if let Some(m) = c.merge {
                    if !attrs.get("parent").is_some_and(|v| {
                        v == &self.commits[m].id
                            || c.parent.is_some_and(|p| &self.commits[p].id == v)
                    }) {
                        return Err(
                            "cherry-picking a merge requires the id of an immediate parent".into(),
                        );
                    }
                } else if attrs.contains_key("parent") {
                    return Err("parent is only valid for a merge commit".into());
                }
                if tags.is_empty() {
                    tags.push(format!("pick {}", c.id));
                }
                pick = Some(i);
            }
            _ => (),
        }
        if self.commits.len() >= 96 {
            return Err("at most 96 commits".into());
        }
        let id = if let Some(id) = attrs.remove("id").filter(|_| pick.is_none()) {
            id
        } else {
            let mut n = self.commits.len() + 1;
            while self.commits.iter().any(|c| c.id == format!("C{n}")) {
                n += 1;
            }
            format!("C{n}")
        };
        if self.commits.iter().any(|c| c.id == id) {
            return Err("duplicate commit id".into());
        }
        let kind = attrs.remove("type").unwrap_or_else(|| "NORMAL".into());
        if !matches!(kind.as_str(), "NORMAL" | "HIGHLIGHT" | "REVERSE") {
            return Err("invalid commit type".into());
        }
        self.branches[self.current].head = Some(self.commits.len());
        self.commits.push(Commit {
            id,
            branch: self.current,
            parent,
            merge,
            pick,
            kind,
            tags,
        });
        Ok(())
    }
}

struct Label {
    rows: Vec<String>,
    w: f64,
    h: f64,
}
fn label(s: &str, width: f64, size: f64) -> Label {
    let rows = wrap(s, width, size);
    Label {
        w: widest(&rows, size),
        h: rows.len() as f64 * (size + 4.),
        rows,
    }
}
#[derive(Clone, Copy)]
struct Position {
    time: f64,
    half: f64,
    lane: usize,
}
struct Node {
    name: Label,
    tags: Vec<Label>,
    tag_h: f64,
    pos: Position,
}
fn marker(c: &Commit, lane: usize, x: f64, y: f64) -> String {
    let series = lane % 8 + 1;
    let color = format!("md-series-{series}");
    let mut body = String::new();
    if c.merge.is_some() {
        body += &rect(
            x - 10.,
            y - 10.,
            20.,
            20.,
            &format!("md-node md-track-{series}"),
            10.,
        );
    }
    if c.pick.is_some() {
        body += &path(&format!("M{x} {}l8 8 -8 8 -8 -8Z", y - 8.), &color);
    } else {
        body += &rect(
            x - 7.,
            y - 7.,
            14.,
            14.,
            &color,
            if c.kind == "HIGHLIGHT" { 2. } else { 7. },
        );
    }
    if c.kind == "REVERSE" {
        body += &text(x, y, "×", "md-mask", 16., "middle");
    }
    body
}
pub fn git_graph(source: &str) -> Result<Drawing> {
    let mut rows = source.lines();
    let m = re!(r"^gitGraph(?:\s+(LR|TB|BT))?\s*:?$")
        .captures(rows.next().unwrap_or("").trim())
        .ok_or("Expected gitGraph with optional LR, TB or BT on line 1")?;
    let direction = m.get(1).map_or("LR", |m| m.as_str());
    let vertical = direction != "LR";
    let mut history = History {
        branches: vec![Branch {
            name: "main".into(),
            order: -1,
            ..Branch::default()
        }],
        current: 0,
        commits: vec![],
    };
    for (i, row) in rows.enumerate() {
        history
            .parse(row.trim())
            .map_err(|e| format!("gitGraph line {}: {e}", i + 2))?;
    }
    let History {
        mut branches,
        commits,
        ..
    } = history;
    if commits.is_empty() {
        return Err("gitGraph needs at least one commit".into());
    }
    let mut order: Vec<_> = (0..branches.len()).collect();
    order.sort_by_key(|&i| branches[i].order);
    for (lane, &i) in order.iter().enumerate() {
        branches[i].lane = lane;
    }
    let titles: Vec<_> = order
        .iter()
        .map(|&i| label(&branches[i].name, 116., 13.))
        .collect();
    let tw = titles.iter().map(|t| t.w + 34.).fold(80., f64::max);
    let th = titles.iter().map(|t| t.h).fold(0., f64::max) + 14.;
    let mut time = if vertical { th } else { tw } + 11.;
    let mut nodes = Vec::new();
    for c in &commits {
        let name = label(&c.id, if vertical { 108. } else { 86. }, 12.);
        let tags: Vec<_> = c
            .tags
            .iter()
            .map(|tag| label(tag, if vertical { 98. } else { 78. }, 12.))
            .collect();
        let tag_h = tags.iter().map(|t| t.h + 11.).sum::<f64>();
        let caption = tags.iter().map(|t| t.w + 16.).fold(name.w, f64::max);
        let half = ((if vertical {
            name.h + tag_h + 28.
        } else {
            48f64.max(caption + 28.)
        }) / 2.)
            .ceil();
        let pos = Position {
            time: time + half,
            half,
            lane: branches[c.branch].lane,
        };
        time += half * 2.;
        nodes.push(Node {
            name,
            tags,
            tag_h,
            pos,
        });
    }
    let lane_width = 154f64.max(tw + 10.);
    let mut breadth = 0.;
    let mut centers = Vec::new();
    for (i, t) in titles.iter().enumerate() {
        let half = (t.h / 2.).ceil() + 10.;
        let mut above = half.max(18.);
        let mut below = half.max(32.);
        for n in nodes.iter().filter(|n| n.pos.lane == i) {
            above = above.max(17. + n.tag_h);
            below = below.max(21. + n.name.h);
        }
        centers.push(breadth + if vertical { 18. } else { above });
        breadth += if vertical {
            lane_width
        } else {
            above + below + 12.
        };
    }
    if !vertical {
        breadth -= 10.;
    }
    if time > 16000. || breadth > 16000. {
        return Err("gitGraph too large, split the history".into());
    }
    let (width, height) = if vertical {
        (breadth, time)
    } else {
        (time, breadth)
    };
    let point = |t: f64, lane: usize| {
        if vertical {
            [centers[lane], if direction == "BT" { time - t } else { t }]
        } else {
            [t, centers[lane]]
        }
    };
    let mut guides = String::new();
    let mut edges = String::new();
    let mut contents = String::new();
    for (i, t) in titles.iter().enumerate() {
        let (bx, by, w, h) = if vertical {
            (
                lane_width * i as f64 + 4.,
                if direction == "BT" {
                    height - th - 1.
                } else {
                    1.
                },
                lane_width - 10.,
                th,
            )
        } else {
            (1., centers[i] - t.h / 2. - 7., tw, t.h + 14.)
        };
        contents += &rect(bx, by, w, h, "md-subtle", 7.);
        contents += &rect(
            bx + 10.,
            by + h / 2. - 4.,
            8.,
            8.,
            &format!("md-series-{}", i % 8 + 1),
            4.,
        );
        contents += &spans(bx + 24., by + h / 2., &t.rows, "md-bold", 13., "start", 17.);
        let [x, y] = point(if vertical { th } else { tw } + 3., i);
        let [u, v] = point(time - 5., i);
        guides += &line(x, y, u, v, "md-rule md-dashed");
    }
    let mut connect = |from: usize, to: Position, relation: &str| {
        let prev = nodes[from].pos;
        let lane = if relation == "parent" {
            to.lane
        } else {
            prev.lane
        };
        let cls = if relation == "pick" {
            "md-line md-dashed".into()
        } else {
            format!("md-line md-track-{}", lane % 8 + 1)
        };
        let start = point(prev.time, prev.lane);
        let end = point(to.time, to.lane);
        if prev.lane == to.lane {
            edges += &line(start[0], start[1], end[0], end[1], &cls);
            return;
        }
        let bend = if relation == "parent" {
            prev.time + prev.half
        } else {
            to.time - to.half
        };
        let before = point(bend - 10., prev.lane);
        let enter = point(bend, prev.lane);
        let exit = point(bend, to.lane);
        let after = point(bend + 10., to.lane);
        let across = if to.lane > prev.lane { 10. } else { -10. };
        let (mut a, mut b) = (enter, exit);
        a[usize::from(!vertical)] += across;
        b[usize::from(!vertical)] -= across;
        let p = |[x, y]: [f64; 2]| format!("{x},{y}");
        edges += &path(
            &format!(
                "M{}L{}Q{} {}L{}Q{} {}L{}",
                p(start),
                p(before),
                p(enter),
                p(a),
                p(b),
                p(exit),
                p(after),
                p(end)
            ),
            &cls,
        );
    };
    for (c, n) in commits.iter().zip(&nodes) {
        let [cx, cy] = point(n.pos.time, n.pos.lane);
        for (from, relation) in [(c.parent, "parent"), (c.merge, "merge"), (c.pick, "pick")] {
            if let Some(i) = from {
                connect(i, n.pos, relation);
            }
        }
        let title_y = if vertical {
            cy - n.tag_h / 2.
        } else {
            cy + 14. + n.name.h / 2.
        };
        contents += &marker(c, n.pos.lane, cx, cy);
        contents += &spans(
            if vertical { cx + 17. } else { cx },
            title_y,
            &n.name.rows,
            "md-text",
            12.,
            if vertical { "start" } else { "middle" },
            16.,
        );
        let mut top = if vertical {
            title_y + n.name.h / 2. + 5.
        } else {
            cy - n.tag_h - 9.
        };
        for tag in &n.tags {
            let x = if vertical {
                cx + 15.
            } else {
                cx - tag.w / 2. - 7.
            };
            let h = tag.h + 6.;
            contents += &rect(x, top, tag.w + 14., h, "md-note", 5.);
            contents += &spans(
                x + tag.w / 2. + 7.,
                top + h / 2.,
                &tag.rows,
                "md-text",
                12.,
                "middle",
                16.,
            );
            top += h + 5.;
        }
    }
    Ok(Drawing::new(width, height, guides + &edges + &contents))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_and_orientation() {
        for dir in ["LR", "BT", "TB"] {
            let source=format!("gitGraph {dir}:\ncommit id:\"시작\"\nbranch develop\ncommit id:\"설정\"\nbranch fix/경고\ncommit id:\"알림 추가\" type:HIGHLIGHT\ncheckout develop\nmerge fix/경고 id:\"통합\"\ncommit id:\"배포 확인\"\nswitch main\ncommit id:\"이전 배포\" type:REVERSE\nmerge develop id:\"출시\" tag:\"v1.0\"");
            let d = git_graph(&source).unwrap();
            let b = &d.body;
            assert!(b.contains(">×<") && b.contains(">v1.0<"));
            assert_eq!(b.matches("class=\"md-node md-track-").count(), 2);
            assert_eq!(
                re!(r#"class="md-line md-track-\d+" d="[^"]*Q"#)
                    .find_iter(b)
                    .count(),
                4
            );
            if dir == "LR" {
                assert!(d.width + 44. <= 640.);
            }
        }
    }
    #[test]
    fn cherry_pick() {
        let d=git_graph("gitGraph\ncommit\nbranch \"build cache\" order: 3\ncommit id:\"stable\"\ncheckout main\nbranch clean order: 1\ncommit id:\"clean\"\ncheckout \"build cache\"\nmerge clean id:\"combine\"\ncheckout main\ncommit id:\"<fix>\"\ncherry-pick id:\"combine\" parent:\"stable\"\ncommit tag:\"v1\" tag:\"RC1\"").unwrap();
        let b = d.body;
        assert!(b.find(">clean<") < b.find(">build cache<"));
        assert!(b.contains(">C1<") && b.contains("&lt;fix&gt;") && b.contains("md-line md-dashed"));
        assert!(b.find(">v1<") < b.find(">RC1<"));
    }
    #[test]
    fn invalid() {
        for bad in [
            "checkout missing",
            "branch main",
            "merge main",
            "merge missing",
            "cherry-pick id:\"start\"",
            "commit id:\"start\"",
            "commit type:UNKNOWN",
            "commit tag:\"a\" onclick:\"demo\"",
            "commit id:\"unclosed",
            "branch bad order: -2",
            "reset hard",
            "%%{init: {}}%%",
        ] {
            assert!(git_graph(&format!("gitGraph\ncommit id:\"start\"\n{bad}"))
                .unwrap_err()
                .contains("line 3"));
        }
        assert!(git_graph(&format!("gitGraph\n{}", "commit\n".repeat(97)))
            .unwrap_err()
            .contains("96 commits"));
        let prefix="gitGraph\ncommit id:\"a\"\nbranch fix\ncommit id:\"b\"\ncheckout main\nmerge fix id:\"m\"\ncheckout fix\n";
        for pick in [
            "cherry-pick id:\"m\"",
            "cherry-pick id:\"m\" parent:\"other\"",
        ] {
            assert!(git_graph(&format!("{prefix}{pick}"))
                .unwrap_err()
                .contains("immediate parent"));
        }
    }
}
