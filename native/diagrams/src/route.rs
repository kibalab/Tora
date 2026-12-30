//! Orthogonal routing, node port selection and obstacle-aware label placement.
use super::{
    draw::*,
    graph::{Edge, Graph, Rect},
    Result,
};
use std::collections::{HashMap, HashSet};

type P = [f64; 2];
type Used<'a> = (P, P, &'a Edge);
fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs()
}
fn overlap(a: f64, b: f64, c: f64, d: f64) -> f64 {
    a.max(b).min(c.max(d)) - a.min(b).max(c.min(d))
}
fn hit(r: Rect, a: P, b: P, pad: f64) -> bool {
    overlap(r.x - pad, r.x + r.w + pad, a[0], b[0]) >= 0.
        && overlap(r.y - pad, r.y + r.h + pad, a[1], b[1]) >= 0.
}
fn simplify(points: impl Iterator<Item = P>) -> Vec<P> {
    let mut out = Vec::with_capacity(5);
    for p in points {
        let n = out.len();
        if n > 0 && out[n - 1] == p {
            continue;
        }
        if n >= 2 {
            let (a, b) = (out[n - 2], out[n - 1]);
            if dist(a, p) == dist(a, b) + dist(b, p) && (a[0] == p[0] || a[1] == p[1]) {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}
fn sign(n: f64) -> f64 {
    if n == 0. {
        0.
    } else {
        n.signum()
    }
}
fn coords(p: P) -> String {
    format!("{},{}", p[0], p[1])
}
fn rounded_path(points: &[P]) -> String {
    let mut d = format!("M{}", coords(points[0]));
    for abc in points.windows(3) {
        let (a, b, c) = (abc[0], abc[1], abc[2]);
        let r = 8f64.min(dist(a, b) / 2.).min(dist(b, c) / 2.);
        let inset = |p: P| [b[0] + sign(p[0] - b[0]) * r, b[1] + sign(p[1] - b[1]) * r];
        d += &format!("L{}Q{} {}", coords(inset(a)), coords(b), coords(inset(c)));
    }
    d + &format!("L{}", coords(points[points.len() - 1]))
}
fn port(r: Rect, side: usize, shape: &str) -> P {
    let offset = if shape == "asymmetric" && side == 0 {
        0.
    } else if shape.starts_with("trapezoid")
        || shape.starts_with("parallelogram")
        || shape == "asymmetric"
    {
        8.
    } else {
        0.
    };
    [
        r.x + [r.w - offset, r.w / 2., offset, r.w / 2.][side],
        r.y + [r.h / 2., r.h, r.h / 2., 0.][side],
    ]
}
fn out(p: P, side: usize, n: f64) -> P {
    [
        p[0] + [1., 0., -1., 0.][side] * n,
        p[1] + [0., 1., 0., -1.][side] * n,
    ]
}
fn elbows(i: usize, a: P, b: P, mid: f64) -> [P; 2] {
    if i % 2 == 1 {
        [[a[0], mid], [b[0], mid]]
    } else {
        [[mid, a[1]], [mid, b[1]]]
    }
}
fn segments(points: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    points.windows(2).map(|p| (p[0], p[1]))
}

struct Best {
    points: Vec<P>,
    score: f64,
    start: usize,
    end: usize,
    lane: Option<usize>,
}
struct Scene<'a> {
    used: Vec<Used<'a>>,
    obstacles: Vec<Rect>,
    joins: HashSet<&'a str>,
    tags: Vec<Rect>,
    bounds: Rect,
}
impl Scene<'_> {
    fn include(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let r = &mut self.bounds;
        let right = (r.x + r.w).max(x + w);
        let bottom = (r.y + r.h).max(y + h);
        r.x = r.x.min(x);
        r.y = r.y.min(y);
        r.w = right - r.x;
        r.h = bottom - r.y;
    }
    fn label(&mut self, value: &str, points: &[P], endpoint: bool) -> String {
        let rows = wrap(value, 126., 12.);
        let w = widest(&rows, 12.) + 12.;
        let h = rows.len() as f64 * 17. + 4.;
        let mut best = Rect { x: 0., y: 0., w, h };
        let mut score = f64::INFINITY;
        for (i, (a, b)) in segments(points).enumerate() {
            let vertical = a[0] == b[0];
            let len = dist(a, b);
            let size = if vertical { h } else { w };
            let guard = if endpoint { 0. } else { 14. };
            let preferred = if endpoint {
                0.45f64.min((8. + size / 2.) / len)
            } else {
                0.5
            };
            for f in [preferred, 0.35, 0.65] {
                for sign in [0., -1., 1.] {
                    if endpoint && sign == 0. {
                        continue;
                    }
                    let x =
                        a[0] + (b[0] - a[0]) * f + if vertical { sign * (w / 2. + 3.) } else { 0. }
                            - w / 2.;
                    let y =
                        a[1] + (b[1] - a[1]) * f + if vertical { 0. } else { sign * (h / 2. + 2.) }
                            - h / 2.;
                    let r = Rect { x, y, w, h };
                    let mut cost = (i as f64 - (points.len() - 2) as f64 / 2.).abs() * 6.
                        + if f == preferred { 0. } else { 8. }
                        + if sign == 0. { 0. } else { 15. };
                    cost += (size + guard - len).max(0.) * if sign != 0. { 0.3 } else { 4. };
                    for &o in self.obstacles.iter().chain(&self.tags) {
                        if hit(o, [x, y], [x + w, y + h], 2.) {
                            cost += 3000.;
                        }
                    }
                    for &(p, q, _) in &self.used {
                        if hit(r, p, q, 0.) {
                            cost += 8.;
                        }
                    }
                    if cost < score {
                        best = r;
                        score = cost;
                    }
                }
            }
        }
        let Rect { x, y, .. } = best;
        self.tags.push(best);
        self.include(x, y, w, h);
        rect(x, y, w, h, "md-mask", 5.)
            + &spans(
                x + w / 2.,
                y + h / 2.,
                &rows,
                "md-muted",
                12.,
                "middle",
                17.,
            )
    }
}
fn flat(shape: &str) -> bool {
    matches!(shape, "" | "rect" | "round" | "subroutine")
}
pub fn route(
    graph: &Graph,
    rects: &HashMap<String, Rect>,
    bounds: Rect,
    headers: &[Rect],
) -> Result<(Rect, String, String)> {
    let shapes: HashMap<_, _> = graph.nodes.iter().map(|n| (&n.id, n.shape)).collect();
    let axis = match graph.direction {
        "LR" => 0,
        "TB" => 1,
        "RL" => 2,
        _ => 3,
    };
    let normal = (axis + 2) % 4;
    let mut routes = Vec::new();
    let mut paths = String::new();
    let mut labels = String::new();
    let mut lanes = [0.; 4];
    let mut targets = HashSet::new();
    let mut scene = Scene {
        used: Vec::new(),
        obstacles: graph
            .nodes
            .iter()
            .map(|n| rects[&n.id])
            .chain(headers.iter().copied())
            .collect(),
        joins: HashSet::new(),
        tags: Vec::new(),
        bounds,
    };
    for e in graph.edges.iter().filter(|e| e.style != "invisible") {
        if !targets.insert(&e.to) {
            scene.joins.insert(e.to.as_str());
        }
    }
    // For equal rank centres, use the outermost port for a common junction.
    let center = |r: Rect| {
        if axis % 2 == 1 {
            r.y + r.h / 2.
        } else {
            r.x + r.w / 2.
        }
    };
    let at_rank = |r: Rect, side: usize| {
        let mid = center(r);
        let margin = rects
            .values()
            .filter(|&&s| center(s) == mid)
            .map(|s| if axis % 2 == 1 { s.h / 2. } else { s.w / 2. })
            .fold(0., f64::max);
        mid + if side < 2 { margin } else { -margin }
    };
    for edge in graph.edges.iter().filter(|e| e.style != "invisible") {
        let (r, s) = (rects[&edge.from], rects[&edge.to]);
        let joins = |e: &Edge| scene.joins.contains(e.to.as_str());
        let separate = graph
            .edges
            .iter()
            .any(|e| e.from == edge.from && e.to != edge.to && (joins(edge) || joins(e)));
        let shape = shapes[&edge.from];
        let split = separate && !joins(edge) && flat(shape);
        let leading = |side: usize| {
            let mut p = port(r, side, shape);
            if split && side == axis {
                let b = port(s, normal, "");
                let k = 1 - axis % 2;
                let shift = 24f64.min((if axis % 2 == 1 { r.w } else { r.h }) / 2. - 14.);
                p[k] += if b[k] < p[k] { -shift } else { shift };
            }
            p
        };
        let forward = dist(port(r, axis, ""), port(s, normal, ""))
            < dist(port(r, normal, ""), port(s, axis, ""));
        let mut best = Best {
            points: vec![],
            score: f64::INFINITY,
            start: 0,
            end: 0,
            lane: None,
        };
        // Score straight runs, centred elbows, shared buses, return lanes and
        // loops against actual glyph bounds and previously routed segments.
        let mut consider = |i: usize,
                            j: usize,
                            via: &[P],
                            mut cost: f64,
                            lane: Option<usize>,
                            ports: Option<(P, P)>| {
            let (src, dst) = ports.unwrap_or_else(|| (leading(i), port(s, j, shapes[&edge.to])));
            let points = simplify(
                std::iter::once(src)
                    .chain(via.iter().copied())
                    .chain(std::iter::once(dst)),
            );
            if points.len() < 2 {
                return;
            }
            cost += points.len() as f64 * 15.;
            let last = points.len() - 2;
            for (k, (a, b)) in segments(&points).enumerate() {
                let length = dist(a, b);
                cost += length;
                if cost >= best.score {
                    return;
                }
                if k == 0 || k == last {
                    if last == 0 && j != (i + 2) % 4 {
                        return;
                    }
                    let (p, q, dir) = if k == 0 { (a, b, i) } else { (b, a, j) };
                    if out(p, dir, length) != q || length < 12. {
                        return;
                    }
                }
                for (n, &o) in scene.obstacles.iter().enumerate() {
                    if let Some(v) = graph.nodes.get(n) {
                        if (v.id == edge.from && k == 0) || (v.id == edge.to && k == last) {
                            continue;
                        }
                    }
                    if hit(o, a, b, 5.) {
                        cost += 20000.;
                    }
                }
                if cost >= best.score {
                    return;
                }
                for &(c, d, prev) in &scene.used {
                    let dx = overlap(a[0], b[0], c[0], d[0]);
                    let dy = overlap(a[1], b[1], c[1], d[1]);
                    if dx < -8. || dy < -8. {
                        continue;
                    }
                    if dx > 0. || dy > 0. {
                        let (sf, st) = (edge.from == prev.from, edge.to == prev.to);
                        if sf == st || (sf && (joins(edge) || joins(prev))) {
                            cost += 400.;
                        } else if dx < 0. || dy < 0. {
                            cost += 80.;
                        }
                    } else if dx == 0. && dy == 0. && a != c && b != d && a != d && b != c {
                        cost += 16.;
                    }
                }
            }
            if cost < best.score {
                best = Best {
                    points,
                    score: cost,
                    start: i,
                    end: j,
                    lane,
                };
            }
        };
        if edge.from == edge.to {
            let side = 1 - axis % 2;
            for k in [side, side + 2] {
                let mid = port(r, k, shape);
                if flat(shape) {
                    let (a, b) = (out(mid, axis, 11.), out(mid, normal, 11.));
                    for off in [42., 24.] {
                        consider(
                            k,
                            k,
                            &[out(a, k, off), out(b, k, off)],
                            if off == 42. { 0. } else { 45. },
                            Some(k),
                            Some((a, b)),
                        );
                    }
                }
                for j in [normal, axis] {
                    let (p, q) = (out(mid, k, 34.), out(port(r, j, shape), j, 34.));
                    consider(
                        k,
                        j,
                        &[
                            p,
                            if k % 2 == 1 {
                                [q[0], p[1]]
                            } else {
                                [p[0], q[1]]
                            },
                            q,
                        ],
                        20.,
                        Some(k),
                        None,
                    );
                }
            }
        } else {
            let i = if forward { axis } else { normal };
            let j = (i + 2) % 4;
            let (a, b) = (leading(i), port(s, j, ""));
            let mid = (at_rank(r, i) + at_rank(s, j)) / 2.;
            consider(
                i,
                j,
                &elbows(i, a, b, mid),
                if forward { -30. } else { 140. },
                None,
                None,
            );
            for ratio in [0.5, 0.32, 0.68] {
                let t = i % 2;
                let mid = a[t] + (b[t] - a[t]) * ratio;
                let score = if forward { 0. } else { 145. } + if ratio == 0.5 { 0. } else { 12. };
                consider(i, j, &elbows(i, a, b, mid), score, None, None);
            }
            for (k, lane) in lanes.iter().enumerate() {
                let m = (k + 2) % 4;
                let a = leading(k);
                consider(k, m, &[], if forward { 52. } else { 110. }, None, None);
                for side in [(k + 1) % 4, (k + 3) % 4] {
                    let c = port(s, side, "");
                    consider(
                        k,
                        side,
                        &[if k % 2 == 1 {
                            [a[0], c[1]]
                        } else {
                            [c[0], a[1]]
                        }],
                        if forward { 90. } else { 60. },
                        None,
                        None,
                    );
                }
                let dest = port(s, k, "");
                let margin = 40. + lane * 22.;
                let v = [bounds.w + margin, bounds.h + margin, -margin, -margin][k];
                consider(
                    k,
                    k,
                    &elbows(k, a, dest, v),
                    if forward { 68. } else { 0. },
                    Some(k),
                    None,
                );
            }
        }
        if best.points.is_empty() {
            return Err("No route".into());
        }
        if let Some(lane) = best.lane {
            lanes[lane] += 1.;
        }
        let points = best.points;
        for &[x, y] in &points {
            scene.include(x, y, 0., 0.);
        }
        let cls = match edge.style {
            "dashed" => "md-line md-dashed",
            "thick" => "md-line md-heavy",
            _ => "md-line",
        };
        // Break the lower line only at crossings, not intentional joins.
        let inside = |v: f64, a: f64, b: f64| v > a.min(b) + 8. && v < a.max(b) - 8.;
        let mut gaps = HashSet::new();
        for (a, b) in segments(&points) {
            for &(c, d, prev) in &scene.used {
                if prev.to == edge.to || (prev.from == edge.from && !separate) {
                    continue;
                }
                let (ha, hb, va, vb) = if a[1] == b[1] {
                    (a, b, c, d)
                } else {
                    (c, d, a, b)
                };
                let (x, y) = (va[0], ha[1]);
                if inside(x, ha[0], hb[0])
                    && inside(y, va[1], vb[1])
                    && gaps.insert((x.to_bits(), y.to_bits()))
                {
                    paths += &format!(r#"<circle class="md-mask" cx="{x}" cy="{y}" r="4"/>"#);
                }
            }
        }
        paths += &path(&rounded_path(&points), cls);
        let first = points[0];
        let last = points[points.len() - 1];
        paths += &tip(
            edge.start,
            first[0],
            first[1],
            best.start as f64 * 90. + 180.,
        );
        paths += &tip(
            if edge.end.is_empty() {
                "arrow"
            } else {
                edge.end
            },
            last[0],
            last[1],
            best.end as f64 * 90. + 180.,
        );
        scene
            .used
            .extend(segments(&points).map(|(a, b)| (a, b, edge)));
        routes.push((edge, points));
    }
    for (e, points) in routes {
        let n = points.len();
        if !e.start_label.is_empty() {
            labels += &scene.label(&e.start_label, &points[..2], true);
        }
        if !e.end_label.is_empty() {
            labels += &scene.label(&e.end_label, &[points[n - 1], points[n - 2]], true);
        }
        if !e.label.is_empty() {
            labels += &scene.label(&e.label, &points, false);
        }
    }
    Ok((scene.bounds, paths, labels))
}
