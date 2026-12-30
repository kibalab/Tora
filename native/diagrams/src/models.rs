//! Class and entity diagrams share named endpoints and card layout.
use super::{
    draw::*,
    graph::{Edge, Graph, Vertex},
    Result,
};
struct Member {
    visibility: String,
    name: String,
    method: bool,
}
struct Attribute {
    ty: String,
    name: String,
    keys: String,
    comment: String,
}
#[derive(Default)]
struct Model {
    id: String,
    label: String,
    annotation: String,
    members: Vec<Member>,
    attributes: Vec<Attribute>,
}

impl Model {
    fn class_card(&self) -> Drawing {
        let indent = if self.members.iter().any(|m| !m.visibility.is_empty()) {
            32.
        } else {
            14.
        };
        let width = self
            .members
            .iter()
            .map(|m| measure(&m.name, 13.) + indent + 16.)
            .fold(138f64, f64::max)
            .max(measure(&self.label, 15.) + 36.)
            .max(measure(&self.annotation, 12.) + 44.)
            .min(350.);
        let title = wrap(&self.label, width - 28., 15.);
        let mut height = 10.;
        let mut body = String::new();
        if !self.annotation.is_empty() {
            let note = wrap(&format!("«{}»", self.annotation), width - 28., 12.);
            body += &lines(
                width / 2.,
                height + note.len() as f64 * 9.,
                &note,
                "md-accent",
                12.,
                "middle",
            );
            height += note.len() as f64 * 18. + 2.;
        }
        body += &lines(
            width / 2.,
            height + title.len() as f64 * 10.5,
            &title,
            "md-bold",
            15.,
            "middle",
        );
        height += title.len() as f64 * 21. + 10.;
        for method in [false, true] {
            let mut set = self
                .members
                .iter()
                .filter(|m| m.method == method)
                .peekable();
            if set.peek().is_none() {
                continue;
            }
            body += &line(0., height, width, height, "md-rule");
            height += 7.;
            for m in set {
                let rows = wrap(&m.name, width - indent - 14., 13.);
                if !m.visibility.is_empty() {
                    body += &text(16., height + 11., &m.visibility, "md-accent", 14., "middle");
                }
                body += &spans(
                    indent,
                    height + 2. + rows.len() as f64 * 9.,
                    &rows,
                    "md-text",
                    13.,
                    "start",
                    18.,
                );
                height += 18. * rows.len() as f64 + 4.;
            }
            height += 7.;
        }
        Drawing::new(
            width,
            height,
            rect(0., 0., width, height, "md-node", 7.) + &body,
        )
    }
    fn entity_card(&self) -> Drawing {
        let attrs = &self.attributes;
        let tw = attrs
            .iter()
            .map(|a| measure(&a.ty, 12.) + 22.)
            .fold(54f64, f64::max)
            .min(128.);
        let kw = attrs
            .iter()
            .filter(|a| !a.keys.is_empty())
            .map(|a| measure(&a.keys, 12.) + 20.)
            .fold(0f64, f64::max);
        let nw = attrs
            .iter()
            .map(|a| 24. + measure(&a.name, 13.).max(measure(&a.comment, 12.)))
            .fold(92f64, f64::max)
            .min(190.)
            .min(390. - tw - kw);
        let width = (measure(&self.label, 15.) + 36.)
            .min(390.)
            .max(if attrs.is_empty() { 138. } else { tw + nw + kw });
        let title = wrap(&self.label, width - 28., 15.);
        let header = 21. * title.len() as f64 + 20.;
        let mut body = lines(width / 2., header / 2., &title, "md-bold", 15., "middle");
        let mut height = header;
        for a in attrs {
            let value_w = width - kw - tw - 22.;
            let types = wrap(&a.ty, tw - 18., 12.);
            let names = wrap(&a.name, value_w, 13.);
            let comments = if !a.comment.is_empty() {
                wrap(&a.comment, value_w, 12.)
            } else {
                Vec::new()
            };
            let rh = (types.len() * 17).max(names.len() * 18 + comments.len() * 17) as f64 + 14.;
            let center = height + rh / 2.;
            body += &line(0., height, width, height, "md-rule");
            body += &spans(10., center, &types, "md-muted", 12., "start", 17.);
            body += &spans(
                tw + 11.,
                center - comments.len() as f64 * 8.5,
                &names,
                "md-text",
                13.,
                "start",
                18.,
            );
            if !comments.is_empty() {
                body += &spans(
                    tw + 11.,
                    center + names.len() as f64 * 9.,
                    &comments,
                    "md-muted",
                    12.,
                    "start",
                    17.,
                );
            }
            if !a.keys.is_empty() {
                body += &text(width - kw / 2., center, &a.keys, "md-accent", 12., "middle");
            }
            height += rh;
        }
        if !attrs.is_empty() {
            body += &line(tw, header, tw, height, "md-rule");
            if kw > 0. {
                body += &line(width - kw, header, width - kw, height, "md-rule");
            }
        }
        Drawing::new(
            width,
            height,
            rect(0., 0., width, height, "md-node", 7.) + &body,
        )
    }
    fn attribute(&mut self, s: &str) -> Result<()> {
        let m=re!(r"^([\p{L}_][\p{L}\p{M}\p{N}_.-]*(?:\([0-9, ]+\))?(?:\[\])*)\s+(\*?)([\p{L}\p{N}_][\p{L}\p{M}\p{N}_.-]*)(.*)$").captures(s).ok_or("expected attribute type and name")?;
        let extra = re!(r#"^((?:PK|FK|UK)(?:\s*,\s*(?:PK|FK|UK))*)?\s*("(?:[^"\\]|\\.)*")?$"#)
            .captures(m[4].trim())
            .ok_or("expected PK, FK, UK or a quoted comment")?;
        let mut keys = Vec::new();
        if !m[2].is_empty() {
            keys.push("PK");
        }
        if let Some(keys_str) = extra.get(1) {
            for key in keys_str.as_str().split(',').map(str::trim) {
                if keys.contains(&key) {
                    return Err("duplicate attribute key".into());
                }
                keys.push(key);
            }
        }
        if self.attributes.iter().any(|a| a.name == m[3]) {
            return Err("duplicate attribute".into());
        }
        self.attributes.push(Attribute {
            ty: bounded(&m[1], 80)?,
            name: bounded(&m[3], 96)?,
            keys: keys.join(", "),
            comment: extra
                .get(2)
                .map(|m| bounded(m.as_str(), 240))
                .transpose()?
                .unwrap_or_default(),
        });
        Ok(())
    }
}
fn bounded(s: &str, limit: usize) -> Result<String> {
    let s = clean(s);
    if s.is_empty() || s.encode_utf16().count() > limit || s.split('\n').count() > 12 {
        return Err("empty or oversized label".into());
    }
    Ok(s)
}
fn marker(v: &str) -> &'static str {
    match v {
        "<|" | "|>" => "triangle",
        "*" => "filled-diamond",
        "o" => "diamond",
        "<" | ">" => "open",
        "||" => "one",
        "|o" | "o|" => "zero-one",
        "}|" | "|{" => "one-many",
        "}o" | "o{" => "zero-many",
        _ => "none",
    }
}

#[derive(Default)]
struct Parser {
    er: bool,
    graph: Graph,
    models: Vec<Model>,
    block: Option<usize>,
    pending: Option<usize>,
    declared: bool,
    rows: usize,
}
impl Parser {
    // Aliases never become SVG attributes or DOM identifiers.
    fn endpoint<'a>(&mut self, input: &'a str) -> Result<(usize, &'a str)> {
        let m=re!(r#"^(?:`[^`]+`|"(?:[^"\\]|\\.)+"|[\p{L}\p{N}_][\p{L}\p{N}\p{M}_]*(?:-[\p{L}\p{N}\p{M}_]+)*)"#).find(input).ok_or("expected model name")?;
        let id = bounded(m.as_str(), 96)?;
        let mut rest = input[m.end()..].trim_start();
        let mut label = String::new();
        if let Some(inner) = rest.strip_prefix('[').map(str::trim_start) {
            let alias = re!(r#"^("(?:[^"\\]|\\.)*"\s*|[^"\[\]]+)\]"#)
                .captures(inner)
                .ok_or("invalid model alias")?;
            label = bounded(&alias[1], 240)?;
            rest = inner[alias[0].len()..].trim_start();
        } else if !self.er && rest.starts_with('~') {
            let generic = re!(r"^~([^~]+)~")
                .captures(rest)
                .ok_or("unclosed generic type")?;
            label = format!("{id}<{}>", bounded(&generic[1], 96)?);
            rest = rest[generic[0].len()..].trim_start();
        }
        let index = if let Some(i) = self.models.iter().position(|m| m.id == id) {
            i
        } else {
            if self.models.len() >= 90 {
                return Err("too many models".into());
            }
            self.models.push(Model {
                id: id.clone(),
                label: id.clone(),
                ..Model::default()
            });
            self.models.len() - 1
        };
        if !label.is_empty() {
            let model = &mut self.models[index];
            if model.label != id && model.label != label {
                return Err("conflicting aliases".into());
            }
            model.label = label;
        }
        Ok((index, rest))
    }
    fn member(&mut self, i: usize, s: &str) -> Result<()> {
        self.rows += 1;
        if self.rows > 320 {
            return Err("too many model rows".into());
        }
        if re!(r"^(?:click|style|link|callback|classDef|cssClass)\s+\S+\s+").is_match(s) {
            return Err("unsupported model directive".into());
        }
        let model = &mut self.models[i];
        if self.er {
            return model.attribute(s);
        }
        if let Some(m) = re!(r"^<<([^<>]+)>>$").captures(s) {
            if !model.annotation.is_empty() {
                return Err("duplicate class annotation".into());
            }
            model.annotation = bounded(&m[1], 64)?;
            return Ok(());
        }
        let visibility = if s.starts_with(['+', '#', '~', '-']) {
            &s[..1]
        } else {
            ""
        };
        let value = bounded(&s[visibility.len()..], 320)?;
        if re!(r"[{}]|--|\.\.|<<|>>").is_match(&value) || !re!(r"[\p{L}\p{N}_]").is_match(&value) {
            return Err("invalid class member".into());
        }
        let method = value.contains('(');
        if (method || value.contains(')')) && !re!(r"^[^()]*\([^()]*\)[^()]*$").is_match(&value) {
            return Err("invalid method signature".into());
        }
        let name = re!(r"~([^~]+)~").replace_all(&value, "<$1>").into_owned();
        model.members.push(Member {
            visibility: visibility.into(),
            name,
            method,
        });
        Ok(())
    }
    fn row(&mut self, i: usize, part: &str) -> Result<()> {
        let content = if let Some(body) = part.strip_suffix('}') {
            self.block = None;
            body.trim()
        } else {
            self.block = Some(i);
            part
        };
        if !content.is_empty() {
            self.member(i, content)?;
        }
        Ok(())
    }
    fn relationship(&mut self, i: usize, input: &str) -> Result<()> {
        let mut edge = Edge {
            from: self.models[i].id.clone(),
            ..Edge::default()
        };
        let rest = if self.er {
            let m = re!(r"^(\|\||\|o|\}\||\}o)(--|\.\.)(\|\||o\||\|\{|o\{)\s*(.*)$")
                .captures(input)
                .ok_or("invalid ER relationship")?;
            edge.start = marker(&m[1]);
            edge.end = marker(&m[3]);
            if &m[2] == ".." {
                edge.style = "dashed";
            }
            m.get(4).unwrap().as_str()
        } else {
            let m = re!(
                r#"^(?:"([^"]+)"\s*)?(<\||[o*<])?(--|\.\.)(\|>|[o*>])?\s*(?:"([^"]+)"\s*)?(.*)$"#
            )
            .captures(input)
            .ok_or("invalid class relationship")?;
            edge.start = marker(m.get(2).map_or("", |m| m.as_str()));
            edge.end = marker(m.get(4).map_or("", |m| m.as_str()));
            if let Some(start) = m.get(1) {
                edge.start_label = bounded(start.as_str(), 32)?;
            }
            if let Some(end) = m.get(5) {
                edge.end_label = bounded(end.as_str(), 32)?;
            }
            if &m[3] == ".." {
                edge.style = "dashed";
            }
            m.get(6).unwrap().as_str()
        };
        let (target, rest) = self.endpoint(rest)?;
        edge.to.clone_from(&self.models[target].id);
        if !rest.is_empty() {
            edge.label = bounded(
                rest.strip_prefix(':')
                    .ok_or("expected relationship label after :")?,
                240,
            )?;
        }
        if self.graph.edges.len() >= 160 {
            return Err("too many relationships".into());
        }
        self.graph.edges.push(edge);
        Ok(())
    }
    fn statement(&mut self, part: &str) -> Result<()> {
        if part.is_empty() {
            return Ok(());
        }
        if !self.declared {
            if part != if self.er { "erDiagram" } else { "classDiagram" } {
                return Err("wrong diagram declaration".into());
            }
            self.declared = true;
            return Ok(());
        }
        if let Some(i) = self.block {
            return self.row(i, part);
        }
        if let Some(i) = self.pending.take() {
            if let Some(body) = part.strip_prefix('{') {
                return self.row(i, body.trim());
            }
        }
        if let Some(d) = re!(r"^direction\s+(TB|TD|BT|LR|RL)$").captures(part) {
            self.graph.direction = match &d[1] {
                "LR" => "LR",
                "RL" => "RL",
                "BT" => "BT",
                _ => "TB",
            };
            return Ok(());
        }
        if !self.er && part.starts_with("<<") {
            let m = re!(r"^(<<[^<>]+>>)\s+(.+)$")
                .captures(part)
                .ok_or("invalid class annotation")?;
            let (i, rest) = self.endpoint(&m[2])?;
            if !rest.is_empty() {
                return Err("unexpected text after class name".into());
            }
            return self.member(i, &m[1]);
        }
        let explicit = !self.er && re!(r"^class\s+").is_match(part);
        let (i, mut rest) = self.endpoint(if explicit {
            part[5..].trim_start()
        } else {
            part
        })?;
        if explicit && rest.starts_with("<<") {
            let m = re!(r"^(<<[^<>]+>>)\s*")
                .captures(rest)
                .ok_or("invalid class annotation")?;
            self.member(i, &m[1])?;
            rest = &rest[m[0].len()..];
        }
        if self.er || explicit {
            if rest.is_empty() {
                self.pending = Some(i);
                return Ok(());
            }
            if let Some(s) = rest.strip_prefix('{') {
                return self.row(i, s.trim());
            }
        }
        if !self.er && rest.starts_with(':') && !rest.starts_with("::") {
            return self.member(i, rest[1..].trim());
        }
        if explicit {
            return Err("unsupported class declaration".into());
        }
        self.relationship(i, rest)
    }
    fn line(&mut self, input: &str) -> Result<()> {
        let mut quote = None;
        let mut start = 0;
        let mut iter = input.char_indices();
        while let Some((i, c)) = iter.next() {
            if let Some(q) = quote {
                if c == '\\' {
                    iter.next();
                } else if c == q {
                    quote = None;
                }
            } else if c == '"' || c == '`' {
                quote = Some(c);
            } else if c == ';' {
                self.statement(input[start..i].trim())?;
                start = i + 1;
            }
        }
        if quote.is_some() {
            return Err("unterminated quote".into());
        }
        self.statement(input[start..].trim())
    }
}
pub fn parse(source: &str, er: bool) -> Result<Graph> {
    let mut parser = Parser {
        er,
        ..Parser::default()
    };
    let mut line = 0;
    for (i, input) in source.split('\n').enumerate() {
        line = i + 1;
        parser
            .line(input)
            .map_err(|e| format!("line {line}: {e}"))?;
    }
    if parser.block.is_some() {
        return Err(format!("line {line}: unclosed model block"));
    }
    if parser.models.is_empty() {
        return Err(format!("line {line}: expected at least one model"));
    }
    for model in parser.models {
        let card = if er {
            model.entity_card()
        } else {
            model.class_card()
        };
        parser.graph.nodes.push(Vertex {
            id: model.id,
            label: model.label,
            card: Some(card),
            ..Vertex::default()
        });
    }
    Ok(parser.graph)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classes() {
        let g=parse(r#"classDiagram
        direction LR
        주문 "1" *-- "0..*" Line : "항목; 포함"
        class 주문["고객 주문"] { <<service>>; +save(id: UUID) Result; -List~Line~ 항목; #Money 합계 }
        Line : +int quantity
        class Line { +getPrice() Money }"#,false).unwrap();
        assert_eq!(g.direction, "LR");
        assert_eq!(g.edges[0].label, "항목; 포함");
        assert_eq!(g.edges[0].start, "filled-diamond");
        let body = &g.nodes[0].card.as_ref().unwrap().body;
        assert!(body.contains("«service»") && body.contains("List&lt;Line&gt; 항목"));
        assert!(body.find("합계") < body.find("save("));
        assert_eq!(body.matches("class=\"md-rule\"").count(), 2);
    }
    #[test]
    fn entities() {
        let g = parse(
            r#"erDiagram
        CUSTOMER [ "고객" ] ||--o{ ORDER-ITEM : "주문 항목"
        CUSTOMER
        { int *id; string[] tags }
        ORDER-ITEM[주문 상세] {
          uuid customer_id PK, FK "고객 식별자\n주문별로 저장"
          varchar(32) reference UK
          decimal(10, 2) price "금액; 세금 포함"
        }"#,
            true,
        )
        .unwrap();
        assert_eq!(g.nodes[1].label, "주문 상세");
        let body = &g.nodes[1].card.as_ref().unwrap().body;
        for label in [
            "고객 식별자",
            "주문별로 저장",
            "PK, FK",
            "reference",
            "UK",
            "decimal(10, 2)",
            "금액; 세금 포함",
        ] {
            assert!(body.contains(label));
        }
        assert_eq!(g.edges[0].end, "zero-many");
    }
    #[test]
    fn invalid() {
        for s in [
            "class A {",
            "class A:::blue",
            "class A\nstyle A color:red",
            "click A \"https://example.org\"",
            "link A \"https://example.org\"",
            "A -->",
            "class A { +run( }",
            "A <|-- B trailing",
            "class A [\"one\"]\nclass A [\"two\"]",
            "class A { click A \"target\" }",
        ] {
            assert!(parse(&format!("classDiagram\n{s}"), false).is_err(), "{s}");
        }
        for s in [
            "A -- B",
            "A }|--|} B",
            "A { uuid }",
            "A { uuid id PK, PK }",
            "A { uuid id XYZ }",
            "A { uuid id; string id }",
            "A { string value \"unclosed }",
        ] {
            assert!(parse(&format!("erDiagram\n{s}"), true).is_err(), "{s}");
        }
    }
}
