use super::{draw::*, nodes::node, route::route, Result};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct Vertex {
    pub id: String,
    pub label: String,
    pub shape: &'static str,
    pub group: String,
    pub card: Option<Drawing>,
}
#[derive(Debug)]
pub struct Group {
    pub id: String,
    pub label: String,
    pub parent: String,
}
#[derive(Debug, Clone, Default)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub start: &'static str,
    pub end: &'static str,
    pub start_label: String,
    pub end_label: String,
    pub style: &'static str,
    pub length: usize,
}
#[derive(Debug)]
pub struct Graph {
    pub direction: &'static str,
    pub nodes: Vec<Vertex>,
    pub groups: Vec<Group>,
    pub edges: Vec<Edge>,
}
impl Default for Graph {
    fn default() -> Self {
        Self {
            direction: "TB",
            nodes: Vec::new(),
            groups: Vec::new(),
            edges: Vec::new(),
        }
    }
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
#[derive(Default)]
struct Item {
    area: Rect,
    members: Vec<String>,
    children: Vec<Item>,
    body: String,
    heading: Option<Rect>,
}
impl Item {
    fn cross(&self, horizontal: bool) -> f64 {
        if horizontal {
            self.area.h
        } else {
            self.area.w
        }
    }
    fn along(&self, horizontal: bool) -> f64 {
        if horizontal {
            self.area.w
        } else {
            self.area.h
        }
    }
}
#[derive(Clone, Copy)]
struct Link<'a> {
    a: usize,
    b: usize,
    edge: &'a Edge,
}
struct Ranks<'a> {
    buckets: Vec<Vec<usize>>,
    gaps: Vec<f64>,
    forward: Vec<Link<'a>>,
}

// Ignore DFS back edges for ranking, but retain their paths when routing.
// Nested groups are first ranked as single items.
fn ranks<'a>(items: &[Item], graph: &'a Graph, horizontal: bool) -> Ranks<'a> {
    let owner: HashMap<_, _> = items
        .iter()
        .enumerate()
        .flat_map(|(i, item)| item.members.iter().map(move |id| (id, i)))
        .collect();
    let links: Vec<_> = graph
        .edges
        .iter()
        .filter_map(|edge| {
            let (a, b) = (*owner.get(&edge.from)?, *owner.get(&edge.to)?);
            (a != b).then_some(Link { a, b, edge })
        })
        .collect();
    let count = items.len();
    let mut visited = vec![0; count];
    let mut ordered = Vec::new();
    let mut forward = Vec::new();
    fn visit<'a>(
        i: usize,
        links: &[Link<'a>],
        visited: &mut [u8],
        ordered: &mut Vec<usize>,
        forward: &mut Vec<Link<'a>>,
    ) {
        if visited[i] != 0 {
            return;
        }
        visited[i] = 1;
        for &link in links {
            if link.a != i || visited[link.b] == 1 {
                continue;
            }
            visit(link.b, links, visited, ordered, forward);
            forward.push(link);
        }
        visited[i] = 2;
        ordered.push(i);
    }
    for i in (0..count)
        .filter(|&i| !links.iter().any(|link| link.b == i))
        .chain(0..count)
    {
        visit(i, &links, &mut visited, &mut ordered, &mut forward);
    }
    let mut rank = vec![0; count];
    for i in ordered.into_iter().rev() {
        for &Link { a, b, edge } in &forward {
            if a == i {
                rank[b] = rank[b].max(rank[a] + edge.length.clamp(1, 4));
            }
        }
    }
    let mut buckets = vec![Vec::new(); rank.iter().max().copied().unwrap_or(0) + 1];
    for (i, &r) in rank.iter().enumerate() {
        buckets[r].push(i);
    }
    // Stable barycentric sweeps keep declaration order on ties.
    for down in [true, false, true] {
        let mut pos = vec![0.; count];
        for row_index in 0..buckets.len() {
            let index = if down {
                row_index
            } else {
                buckets.len() - 1 - row_index
            };
            let row = &mut buckets[index];
            let mut weights = vec![0f64; count];
            for (i, &n) in row.iter().enumerate() {
                let (mut sum, mut samples) = (0., 0);
                for link in &forward {
                    let (a, b) = if down {
                        (link.a, link.b)
                    } else {
                        (link.b, link.a)
                    };
                    if b == n {
                        sum += pos[a];
                        samples += 1;
                    }
                }
                weights[n] = if samples > 0 {
                    sum / samples as f64
                } else {
                    (i as f64 + 0.5) / row.len() as f64
                };
            }
            row.sort_by(|&a, &b| weights[a].total_cmp(&weights[b]));
            for (i, &n) in row.iter().enumerate() {
                pos[n] = (i as f64 + 0.5) / row.len() as f64;
            }
        }
    }
    let mut gaps = vec![if horizontal { 58f64 } else { 48f64 }; buckets.len()];
    for (i, row) in buckets.iter().enumerate() {
        if row.len() > 1
            && buckets.get(i + 1).is_some_and(|r| r.len() > 1)
            && forward.iter().filter(|l| rank[l.a] == i).count() > row.len()
        {
            gaps[i] = 90.;
        }
    }
    for &Link { a, b, edge } in &forward {
        let i = rank[a];
        if rank[b] != i + 1 {
            continue;
        }
        let labels = wrap(&edge.label, 126., 12.);
        let span = if edge.label.is_empty() {
            0.
        } else if horizontal {
            widest(&labels, 12.) + 14.
        } else {
            labels.len() as f64 * 17. + 6.
        };
        let ends = [&edge.start_label, &edge.end_label]
            .iter()
            .filter(|s| !s.is_empty())
            .count() as f64;
        let markers = [edge.start, edge.end]
            .iter()
            .any(|&m| !matches!(m, "" | "none" | "arrow"));
        gaps[i] = gaps[i].max(
            span + if markers { 58. } else { 38. } + ends * if horizontal { 28. } else { 14. },
        );
    }
    Ranks {
        buckets,
        gaps,
        forward,
    }
}

// Reserve a disjoint horizontal interval for each subtree of an uneven tree.
fn tree_centres(
    root: usize,
    items: &[Item],
    forward: &[Link],
    horizontal: bool,
    space: f64,
) -> (f64, Vec<Option<f64>>) {
    let mut children = vec![vec![]; items.len()];
    for link in forward {
        children[link.a].push(link.b);
    }
    let mut spans: Vec<_> = items.iter().map(|n| n.cross(horizontal)).collect();
    fn span(i: usize, children: &[Vec<usize>], space: f64, spans: &mut [f64]) -> f64 {
        let mut combined = -space;
        for &n in &children[i] {
            combined += span(n, children, space, spans) + space;
        }
        spans[i] = spans[i].max(combined);
        spans[i]
    }
    fn centre(
        i: usize,
        mid: f64,
        children: &[Vec<usize>],
        space: f64,
        spans: &[f64],
        out: &mut [Option<f64>],
    ) {
        out[i] = Some(mid);
        let mut cur = mid
            - children[i]
                .iter()
                .fold(-space, |sum, &n| sum + spans[n] + space)
                / 2.;
        for &n in &children[i] {
            centre(n, cur + spans[n] / 2., children, space, spans, out);
            cur += spans[n] + space;
        }
    }
    let extent = span(root, &children, space, &mut spans);
    let mut centres = vec![None; items.len()];
    centre(root, extent / 2., &children, space, &spans, &mut centres);
    (extent, centres)
}
fn layout(graph: &Graph, group: &str, built: &mut HashSet<String>) -> Result<Item> {
    let horizontal = matches!(graph.direction, "LR" | "RL");
    let reverse = matches!(graph.direction, "BT" | "RL");
    let mut children = Vec::new();
    for g in graph.groups.iter().filter(|g| g.parent == group) {
        if !built.insert(g.id.clone()) {
            return Err("Recursive group".into());
        }
        let mut item = layout(graph, &g.id, built)?;
        let rows = wrap(&g.label, 180f64.max(item.area.w), 13.);
        let header = rows.len() as f64 * 19. + 18.;
        let w = widest(&rows, 13.);
        let width = item.area.w.max(w) + 40.;
        for child in &mut item.children {
            child.area.x += (width - item.area.w) / 2.;
            child.area.y += header;
        }
        item.area.w = width;
        item.area.h += header + 20.;
        item.heading = Some(Rect {
            x: 10.,
            y: 5.,
            w: w + 12.,
            h: header - 10.,
        });
        item.body = rect(0., 0., item.area.w, item.area.h, "md-panel", 13.)
            + &spans(
                16.,
                header / 2. - 1.,
                &rows,
                "md-muted md-bold",
                13.,
                "start",
                19.,
            );
        children.push(item);
    }
    for v in graph.nodes.iter().filter(|v| v.group == group) {
        let d = node(v, horizontal);
        children.push(Item {
            area: Rect {
                x: 0.,
                y: 0.,
                w: d.width,
                h: d.height,
            },
            members: vec![v.id.clone()],
            body: d.body,
            ..Item::default()
        });
    }
    if children.is_empty() {
        return Err("Empty group".into());
    }
    let Ranks {
        buckets,
        gaps,
        forward,
    } = ranks(&children, graph, horizontal);
    let space = if horizontal { 32. } else { 34. };
    let widths: Vec<_> = buckets
        .iter()
        .map(|row| {
            row.iter()
                .map(|&n| children[n].cross(horizontal))
                .sum::<f64>()
                + space * (row.len() as f64 - 1.)
        })
        .collect();
    let depths: Vec<_> = buckets
        .iter()
        .map(|row| {
            row.iter()
                .map(|&n| children[n].along(horizontal))
                .fold(0., f64::max)
        })
        .collect();
    let (extent, centres) = if buckets[0].len() == 1 && forward.len() == children.len() - 1 {
        tree_centres(buckets[0][0], &children, &forward, horizontal, space)
    } else {
        (
            widths.iter().copied().fold(0., f64::max),
            vec![None; children.len()],
        )
    };
    let depth = depths.iter().enumerate().fold(0., |d, (i, size)| {
        d + size + if i > 0 { gaps[i - 1] } else { 0. }
    });
    let mut offset = 0.;
    for (i, row) in buckets.iter().enumerate() {
        let mut pos = (extent - widths[i]) / 2.;
        for &n in row {
            let item = &mut children[n];
            let center = offset + depths[i] / 2.;
            let leading =
                if reverse { depth - center } else { center } - item.along(horizontal) / 2.;
            let across = centres[n].map_or(pos, |mid| mid - item.cross(horizontal) / 2.);
            (item.area.x, item.area.y) = if horizontal {
                (leading, across)
            } else {
                (across, leading)
            };
            pos += item.cross(horizontal) + space;
        }
        offset += depths[i] + gaps[i];
    }
    let (w, h) = if horizontal {
        (depth, extent)
    } else {
        (extent, depth)
    };
    Ok(Item {
        area: Rect { x: 0., y: 0., w, h },
        members: children
            .iter()
            .flat_map(|n| n.members.iter().cloned())
            .collect(),
        children,
        ..Item::default()
    })
}
#[derive(Default)]
struct Layers {
    rects: HashMap<String, Rect>,
    headers: Vec<Rect>,
    panels: String,
    cards: String,
}
impl Layers {
    fn draw(&mut self, item: &Item, x: f64, y: f64) {
        let (x, y) = (x + item.area.x, y + item.area.y);
        let body = format!(r#"<g transform="translate({x} {y})">{}</g>"#, item.body);
        if !item.children.is_empty() {
            if let Some(h) = item.heading {
                self.panels += &body;
                self.headers.push(Rect {
                    x: x + h.x,
                    y: y + h.y,
                    ..h
                });
            }
            for child in &item.children {
                self.draw(child, x, y);
            }
        } else {
            self.cards += &body;
            self.rects
                .insert(item.members[0].clone(), Rect { x, y, ..item.area });
        }
    }
}
pub fn draw(graph: Graph) -> Result<Drawing> {
    if graph.nodes.is_empty()
        || graph.nodes.len() > 90
        || graph.edges.len() > 160
        || graph.groups.len() > 24
    {
        return Err("Invalid diagram size".into());
    }
    let ids: HashSet<_> = graph.nodes.iter().map(|n| &n.id).collect();
    if ids.len() != graph.nodes.len()
        || graph
            .edges
            .iter()
            .any(|e| !ids.contains(&e.from) || !ids.contains(&e.to))
    {
        return Err("Invalid endpoints".into());
    }
    let mut built = HashSet::new();
    let root = layout(&graph, "", &mut built)?;
    if root.members.len() != graph.nodes.len() || built.len() != graph.groups.len() {
        return Err("Unknown group".into());
    }
    let mut layers = Layers::default();
    layers.draw(&root, 0., 0.);
    let (r, paths, labels) = route(&graph, &layers.rects, root.area, &layers.headers)?;
    Ok(Drawing::new(
        r.w.ceil(),
        r.h.ceil(),
        format!(
            r#"<g transform="translate({} {})">{}{paths}{}{labels}</g>"#,
            0. - r.x,
            0. - r.y,
            layers.panels,
            layers.cards
        ),
    ))
}
