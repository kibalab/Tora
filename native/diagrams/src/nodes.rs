use super::draw::*;
use super::graph::Vertex;

pub fn node(v: &Vertex, horizontal: bool) -> Drawing {
    if let Some(d) = &v.card {
        return d.clone();
    }
    let kind = v.shape;
    if kind == "fork" {
        let (width, height) = if horizontal { (7., 76.) } else { (76., 7.) };
        return Drawing::new(width, height, rect(0., 0., width, height, "md-fill", 3.));
    }
    if matches!(kind, "start" | "stop") {
        let outer = if kind == "stop" {
            r#"<circle class="md-primary" cx="11" cy="11" r="11"/>"#
        } else {
            ""
        };
        let r = if kind == "start" { 11 } else { 7 };
        return Drawing::new(
            22.,
            22.,
            format!(r#"{outer}<circle class="md-fill" cx="11" cy="11" r="{r}"/>"#),
        );
    }
    let circle = matches!(kind, "circle" | "double-circle");
    let limit = if circle {
        92.
    } else if kind == "diamond" {
        116.
    } else if horizontal {
        150.
    } else {
        172.
    };
    let mut rows = wrap(&v.label, limit, 14.);
    if rows.len() == 2 && !v.label.contains('\n') {
        // Balance the final two lines while preserving labels joined by dots.
        while let Some((start, last)) = rows[0].rsplit_once(' ') {
            let second = format!("{last} {}", rows[1]);
            if last == "·" || measure(&second, 14.) >= measure(&rows[0], 14.) {
                break;
            }
            rows[0] = start.into();
            rows[1] = second;
        }
    }
    let (w, h) = (widest(&rows, 14.), rows.len() as f64 * 20.);
    let pad = if matches!(
        kind,
        "hexagon"
            | "parallelogram"
            | "parallelogram-alt"
            | "trapezoid"
            | "trapezoid-alt"
            | "asymmetric"
            | "subroutine"
    ) {
        56.
    } else {
        36.
    };
    let mut width = 98f64.max(w + pad);
    let mut height = h + 26.;
    if circle {
        width = 80f64.max(w.hypot(h).ceil() + 28.);
        height = width;
    }
    if kind == "diamond" {
        width = 130f64.max(w * 1.65 + 48.);
        height = 80f64.max(h * 2. + 42.);
    }
    if matches!(kind, "cylinder" | "cloud") {
        height += 18.;
    }
    if kind == "cloud" {
        width += 20.;
    }
    let (x, y) = ((width / 2.).ceil(), (height / 2.).ceil());
    let (width, height) = (2. * x, 2. * y);
    let mut body=match kind {
        "circle"|"double-circle"=>{
            let mut s=format!(r#"<circle class="md-primary" cx="{x}" cy="{y}" r="{x}"/>"#);
            if kind=="double-circle"{s+=&format!(r#"<circle class="md-ring" cx="{x}" cy="{y}" r="{}"/>"#,x-5.);}
            s
        },
        "diamond"=>path(&format!("M{x} 0L{width} {y} {x} {height} 0 {y}Z"),"md-note"),
        "cylinder"=>path(&format!("M0 9C0 -3 {width} -3 {width} 9V{}c0 12 -{width} 12 -{width} 0Z",height-9.),"md-mint")
            +&path(&format!("M0 9C0 21 {width} 21 {width} 9"),"md-rim"),
        "hexagon"=>path(&format!("M0 {y} 16 0H{a}L{width} {y} {a} {height}H16Z",a=width-16.),"md-node"),
        "asymmetric"=>path(&format!("M0 {y} 16 0H{width}V{height}H16Z"),"md-node"),
        "subroutine"=>rect(0.,0.,width,height,"md-node",5.)+&path(&format!("M9 0V{height}M{} 0V{height}",width-9.),"md-rule"),
        "note"=>path(&format!("M0 0H{}L{width} 13V{height}H0Z",width-13.),"md-note")+&path(&format!("M{} 0v13h13",width-13.),"md-rule"),
        "cloud"=>path(&format!("M0 {y}Q0 11 18 12Q24 -2 {x} 0Q{a} -2 {b} 12Q{width} 11 {width} {y}Q{width} {c} {b} {d}Q{a} {e} {x} {height}Q24 {e} 18 {d}Q0 {c} 0 {y}Z",a=width-25.,b=width-18.,c=height-8.,d=height-12.,e=height+2.),"md-primary"),
        "trapezoid"|"trapezoid-alt"|"parallelogram"|"parallelogram-alt"=>{
            let [a,b,c,e]=match kind {"trapezoid"=>[16.,16.,0.,0.],"trapezoid-alt"=>[0.,0.,16.,16.],"parallelogram"=>[16.,0.,16.,0.],_=>[0.,16.,0.,16.]};
            path(&format!("M{a} 0H{}L{} {height}H{e}Z",width-b,width-c),"md-node")
        },
        _=>rect(0.,0.,width,height,if kind=="pill"{"md-primary"}else{"md-node"},match kind{"pill"=>y,"round"=>12.,_=>5.})
    };
    let cls = if kind == "pill" || circle {
        "md-accent md-bold"
    } else {
        "md-text md-bold"
    };
    body += &lines(
        x,
        y + if kind == "cylinder" { 4. } else { 0. },
        &rows,
        cls,
        14.,
        "middle",
    );
    Drawing::new(width, height, body)
}
