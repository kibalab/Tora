use super::{
    draw::clean,
    graph::{Edge, Graph, Group, Vertex},
    Result,
};
use std::collections::{HashMap, HashSet};

fn label(s: &str) -> Result<String> {
    let text = clean(s);
    if text.is_empty() {
        Err("expected a label".into())
    } else {
        Ok(text)
    }
}
fn quoted_end(text: &str, start: usize) -> Result<usize> {
    let bytes = text.as_bytes();
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            c if c == bytes[start] => return Ok(i),
            _ => i += 1,
        }
    }
    Err("unterminated quoted label".into())
}

// Split only outside quotes, balanced shapes and link labels.
fn statements(source: &str, flow: bool) -> Result<Vec<(usize, &str)>> {
    let mut rows = Vec::new();
    let (mut start, mut line, mut initial, mut pipe) = (0, 1, 1, false);
    let mut stack = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0;
    while i <= bytes.len() {
        let c = bytes.get(i).copied().unwrap_or(b'\n');
        if matches!(c, b'"' | b'`') {
            let end = quoted_end(source, i)?;
            line += source[i..end].matches('\n').count();
            i = end + 1;
            continue;
        }
        if flow {
            if stack.is_empty() && c == b'|' {
                pipe = !pipe;
            }
            if !pipe {
                match c {
                    b'[' => stack.push(b']'),
                    b'(' => stack.push(b')'),
                    b'{' => stack.push(b'}'),
                    c if stack.last() == Some(&c) => {
                        stack.pop();
                    }
                    _ => (),
                }
            }
        }
        if c == b';'
            && (pipe
                || !stack.is_empty()
                || re!(r"#(?:[0-9]+|[A-Za-z]+)$").is_match(&source[start..i]))
        {
            i += 1;
            continue;
        }
        if c == b';' || c == b'\n' {
            let text = source[start..i].trim();
            if !text.is_empty() {
                rows.push((initial, text));
            }
            if c == b'\n' {
                line += 1;
            }
            initial = line;
            start = i + 1;
            stack.clear();
            pipe = false;
        }
        i += 1;
    }
    Ok(rows)
}
fn identifier(s: &str) -> &str {
    re!(r"^[\p{L}\p{N}_](?:[\p{L}\p{N}\p{M}_]|[.-][\p{L}\p{N}_])*")
        .find(s)
        .map_or("", |m| m.as_str())
}
fn unsupported(s: &str) -> bool {
    re!(r"(?i)^(?:click|linkStyle|classDef|class|style|cssClass|callback|href|accTitle|accDescr)(?:\s|:|$)").is_match(s)
}
struct Cursor<'a>(&'a str);
impl<'a> Cursor<'a> {
    fn new(s: &'a str) -> Self {
        Self(s.trim_start())
    }
    fn take(&mut self, n: usize) -> &'a str {
        let (a, b) = self.0.split_at(n);
        self.0 = b.trim_start();
        a
    }
    fn eat(&mut self, s: &str) -> bool {
        if !self.0.starts_with(s) {
            return false;
        }
        self.take(s.len());
        true
    }
    fn id(&mut self) -> Result<&'a str> {
        let name = identifier(self.0);
        if name.is_empty() {
            return Err("expected a node ID".into());
        }
        Ok(self.take(name.len()))
    }
    fn through(&mut self, ends: &[&str]) -> Result<(String, usize)> {
        let mut i = 0;
        while i < self.0.len() {
            let c = self.0.as_bytes()[i];
            if matches!(c, b'"' | b'`') {
                i = quoted_end(self.0, i)? + 1;
                continue;
            }
            for (index, end) in ends.iter().enumerate() {
                if self.0.as_bytes()[i..].starts_with(end.as_bytes()) {
                    let value = label(&self.0[..i])?;
                    self.take(i + end.len());
                    return Ok((value, index));
                }
            }
            i += 1;
        }
        Err(format!("expected {} after label", ends.join(" or ")))
    }
    fn shape(&mut self, mind: bool) -> Result<Option<Definition>> {
        if mind && self.eat(")") {
            if self.0.starts_with(')') {
                return Err("unsupported mindmap bang shape".into());
            }
            return Ok(Some((self.through(&["("])?.0, "cloud")));
        }
        if self.0.starts_with("[/") || self.0.starts_with("[\\") {
            let slash = self.take(2) == "[/";
            let (text, closer) = self.through(&["/]", "\\]"])?;
            let shape = match (slash, closer == 0) {
                (true, true) => "parallelogram",
                (false, false) => "parallelogram-alt",
                (true, false) => "trapezoid",
                _ => "trapezoid-alt",
            };
            return Ok(Some((text, shape)));
        }
        for (start, end, kind) in [
            ("[[", "]]", "subroutine"),
            ("[(", ")]", "cylinder"),
            ("(((", ")))", "double-circle"),
            ("((", "))", "circle"),
            ("([", "])", "pill"),
            ("{{", "}}", "hexagon"),
            ("[", "]", "rect"),
            ("(", ")", "round"),
            ("{", "}", "diamond"),
            (">", "]", "asymmetric"),
        ] {
            if self.eat(start) {
                return Ok(Some((self.through(&[end])?.0, kind)));
            }
        }
        Ok(None)
    }
}

type Definition = (String, &'static str);
// Explicit definitions supersede earlier implicit forward references while
// retaining source order for layout and group endpoints.
#[derive(Default)]
struct Model {
    graph: Graph,
    stack: Vec<String>,
    explicit: HashSet<String>,
}
impl Model {
    fn current(&self) -> &str {
        self.stack.last().map_or("", String::as_str)
    }
    fn vertex(
        &mut self,
        id: &str,
        def: Option<Definition>,
        fallback: &'static str,
    ) -> Result<usize> {
        let current = self.current().to_owned();
        let nodes = &mut self.graph.nodes;
        let n = if let Some(i) = nodes.iter().position(|node| node.id == id) {
            i
        } else {
            if nodes.len() >= 114 {
                return Err("too many node references".into());
            }
            nodes.push(Vertex {
                id: id.into(),
                label: id.into(),
                shape: fallback,
                group: current.clone(),
                card: None,
            });
            nodes.len() - 1
        };
        let node = &mut nodes[n];
        if !current.is_empty()
            && !self.explicit.contains(id)
            && (node.group.is_empty() || def.is_some())
        {
            node.group = current;
        }
        if let Some((label, shape)) = def {
            node.label = label;
            node.shape = shape;
            self.explicit.insert(id.into());
        }
        Ok(n)
    }
    fn begin(&mut self, id: &str, label: String) -> Result<()> {
        if self.graph.groups.iter().any(|g| g.id == id) {
            return Err(format!("duplicate group {id}"));
        }
        if self.graph.groups.len() >= 24 || self.stack.len() >= 16 {
            return Err("too many groups or nesting levels".into());
        }
        self.graph.groups.push(Group {
            id: id.into(),
            label,
            parent: self.current().into(),
        });
        self.stack.push(id.into());
        Ok(())
    }
    fn close(&mut self) -> Result<()> {
        self.stack
            .pop()
            .map(|_| ())
            .ok_or("unexpected end of group".into())
    }
    fn connect(&mut self, e: Edge) -> Result<()> {
        if self.graph.edges.len() >= 160 {
            return Err("too many edges".into());
        }
        self.graph.edges.push(e);
        Ok(())
    }
    fn direction(&mut self, text: &str) -> Result<()> {
        let dir = match text.trim().to_ascii_uppercase().as_str() {
            "TD" | "TB" => "TB",
            "BT" => "BT",
            "RL" => "RL",
            "LR" => "LR",
            _ => return Err("expected diagram direction TD, TB, BT, LR or RL".into()),
        };
        if !self.stack.is_empty() && self.graph.direction != dir {
            return Err("independent group direction is unsupported".into());
        }
        self.graph.direction = dir;
        Ok(())
    }
    fn finish(mut self) -> Result<Graph> {
        if !self.stack.is_empty() {
            return Err(format!("unclosed group {}", self.current()));
        }
        let groups: HashMap<_, _> = self
            .graph
            .groups
            .iter()
            .map(|g| (g.id.as_str(), g.parent.as_str()))
            .collect();
        let mut endpoints: HashMap<&str, (String, String)> = HashMap::new();
        let mut nodes = Vec::new();
        for node in self.graph.nodes {
            if groups.contains_key(node.id.as_str()) {
                if self.explicit.contains(&node.id) {
                    return Err(format!("node and group share ID {}", node.id));
                }
                continue;
            }
            if node.shape != "note" {
                let mut parent = node.group.as_str();
                while let Some((&id, &next)) = groups.get_key_value(parent) {
                    endpoints
                        .entry(id)
                        .or_insert_with(|| (node.id.clone(), String::new()))
                        .1 = node.id.clone();
                    parent = next;
                }
            }
            nodes.push(node);
        }
        for group in &self.graph.groups {
            if !endpoints.contains_key(group.id.as_str()) {
                return Err(format!("empty group {}", group.id));
            }
        }
        for e in &mut self.graph.edges {
            if let Some((_, last)) = endpoints.get(e.from.as_str()) {
                e.from.clone_from(last);
            }
            if let Some((first, _)) = endpoints.get(e.to.as_str()) {
                e.to.clone_from(first);
            }
        }
        if nodes.is_empty() {
            return Err("diagram has no nodes".into());
        }
        if nodes.len() > 90 {
            return Err("too many nodes".into());
        }
        self.graph.nodes = nodes;
        Ok(self.graph)
    }
}
fn tip(c: &str) -> &'static str {
    match c {
        "x" => "cross",
        "o" => "circle",
        "" => "none",
        _ => "arrow",
    }
}
fn arrow(cursor: &mut Cursor) -> Result<Edge> {
    if let Some(m) = re!(r"^~{3,}").find(cursor.0) {
        cursor.take(m.len());
        return Ok(Edge {
            style: "invisible",
            end: "none",
            ..Edge::default()
        });
    }
    let mut label = String::new();
    let (left, body, right) = if let Some(m) = re!(r"^([<ox]?)(-\.+-|--+|==+)([>ox]?)")
        .captures(cursor.0)
        .filter(|m| !m[1].is_empty() || !m[3].is_empty() || m[2].len() >= 3)
    {
        cursor.take(m[0].len());
        (tip(&m[1]), m[2].to_owned(), tip(&m[3]))
    } else {
        let m = re!(r"^([<ox]?)(--|==|-\.)")
            .captures(cursor.0)
            .ok_or("expected a link, e.g. -->")?;
        cursor.take(m[0].len());
        let end = if &m[2] == "-." { ".-" } else { &m[2] };
        label = cursor.through(&[end])?.0;
        let mut body = if end == ".-" {
            "-.-".to_owned()
        } else {
            end.to_owned()
        };
        if end != ".-" {
            let extra = cursor
                .0
                .bytes()
                .take_while(|&c| c == end.as_bytes()[0])
                .count();
            body += cursor.take(extra);
        }
        let right = if cursor.eat(">") {
            "arrow"
        } else if body.len() >= 3 {
            "none"
        } else {
            return Err("expected a closing arrow".into());
        };
        (tip(&m[1]), body, right)
    };
    if cursor.eat("|") {
        if !label.is_empty() {
            return Err("duplicate link label".into());
        }
        label = cursor.through(&["|"])?.0;
    }
    let style = if body.starts_with('=') {
        "thick"
    } else if body.starts_with("-.") {
        "dashed"
    } else {
        ""
    };
    let length = body.len()
        - if style == "dashed" || (left == "none" && right == "none") {
            2
        } else {
            1
        };
    if length > 12 {
        return Err("link length exceeds 12".into());
    }
    Ok(Edge {
        start: left,
        end: right,
        label,
        style,
        length,
        ..Edge::default()
    })
}
fn flow_nodes(cursor: &mut Cursor, model: &mut Model) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    loop {
        let id = cursor.id()?;
        if id == "end" {
            return Err("reserved node ID end".into());
        }
        model.vertex(id, cursor.shape(false)?, "rect")?;
        ids.push(id.into());
        if ids.len() > 90 {
            return Err("too many branches".into());
        }
        if !cursor.eat("&") {
            return Ok(ids);
        }
    }
}
fn flow_line(text: &str, model: &mut Model) -> Result<()> {
    if text == "end" {
        return model.close();
    }
    if let Some(m) = re!(r"(?i)^direction\s+").find(text) {
        return model.direction(&text[m.end()..]);
    }
    if let Some(m) = re!(r"(?i)^subgraph\b").find(text) {
        let name = text[m.end()..].trim();
        let id = identifier(name);
        let mut cursor = Cursor::new(&name[id.len()..]);
        if !id.is_empty() && cursor.eat("[") {
            let title = cursor.through(&["]"])?.0;
            if !cursor.0.is_empty() {
                return Err("unexpected text after group label".into());
            }
            return model.begin(id, title);
        }
        if re!(r"[{}\[\]]|-->|:::").is_match(name) {
            return Err("invalid group name".into());
        }
        let title = label(name)?;
        return model.begin(&title, title.clone());
    }
    let mut cursor = Cursor::new(text);
    let mut from = flow_nodes(&mut cursor, model)?;
    if cursor.0.is_empty() && !model.stack.is_empty() {
        let current = model.current().to_owned();
        for node in &mut model.graph.nodes {
            if node.group.is_empty() && from.contains(&node.id) {
                node.group.clone_from(&current);
            }
        }
    }
    while !cursor.0.is_empty() {
        let edge = arrow(&mut cursor)?;
        let to = flow_nodes(&mut cursor, model)?;
        if from.len() * to.len() + model.graph.edges.len() > 160 {
            return Err("too many edges".into());
        }
        for a in &from {
            for b in &to {
                model.connect(Edge {
                    from: a.clone(),
                    to: b.clone(),
                    ..edge.clone()
                })?;
            }
        }
        from = to;
    }
    Ok(())
}
fn parse_lines(rows: &[(usize, &str)], mut parse: impl FnMut(&str) -> Result<()>) -> Result<()> {
    for &(n, text) in rows {
        if unsupported(text) {
            return Err(format!("line {n}: unsupported directive"));
        }
        parse(text).map_err(|e| format!("line {n}: {e}"))?;
    }
    Ok(())
}
pub fn flow(source: &str) -> Result<Graph> {
    let rows = statements(source, true)?;
    let header = re!(r"(?i)^(?:flowchart|graph)(?:\s+(\w+))?$")
        .captures(rows.first().map_or("", |r| r.1))
        .ok_or("expected flowchart or graph declaration")?;
    let mut model = Model::default();
    model.direction(header.get(1).map_or("TB", |m| m.as_str()))?;
    parse_lines(&rows[1..], |text| flow_line(text, &mut model))?;
    model.finish()
}

fn state_node(cursor: &mut Cursor, model: &mut Model, source: bool) -> Result<usize> {
    if cursor.eat("[*]") {
        let shape = if source { "start" } else { "stop" };
        let id = format!("@{shape}:{}", model.current());
        return model.vertex(&id, Some((String::new(), shape)), shape);
    }
    model.vertex(cursor.id()?, None, "round")
}
fn declaration(text: &str, model: &mut Model) -> Result<()> {
    let mut cursor = Cursor::new(text);
    let mut title = String::new();
    if cursor.0.starts_with('"') {
        title = label(cursor.take(quoted_end(cursor.0, 0)? + 1))?;
        if !re!(r"^as\s+").is_match(cursor.0) {
            return Err("expected state alias".into());
        }
        cursor.take(2);
    }
    let id = cursor.id()?;
    if cursor.0 == "{" {
        if let Some(existing) = model.graph.nodes.iter().find(|v| v.id == id) {
            if existing.shape != "round" {
                return Err("invalid composite state".into());
            }
            if title.is_empty() {
                title.clone_from(&existing.label);
            }
        }
        model.explicit.remove(id);
        return model.begin(id, if title.is_empty() { id.into() } else { title });
    }
    if let Some(group) = model.graph.groups.iter_mut().find(|g| g.id == id) {
        if !cursor.0.is_empty() {
            return Err("unsupported composite state declaration".into());
        }
        if !title.is_empty() {
            group.label = title;
        }
        return Ok(());
    }
    let shape = match cursor.0.to_ascii_lowercase().as_str() {
        "<<choice>>" => "diamond",
        "<<fork>>" | "<<join>>" => "fork",
        "" => "round",
        _ => return Err("unsupported state declaration".into()),
    };
    if title.is_empty() && shape == "round" {
        title = id.into();
    }
    model.vertex(id, Some((title, shape)), shape)?;
    Ok(())
}
struct Note {
    owner: String,
    left: bool,
    rows: Vec<String>,
}
impl Note {
    fn emit(self, model: &mut Model, n: usize) -> Result<()> {
        let id = format!("@note:{n}");
        model.vertex(&id, Some((label(&self.rows.join("\n"))?, "note")), "note")?;
        let (from, to) = if self.left {
            (id, self.owner)
        } else {
            (self.owner, id)
        };
        model.connect(Edge {
            from,
            to,
            style: "dashed",
            end: "none",
            ..Edge::default()
        })
    }
}
pub fn state(source: &str) -> Result<Graph> {
    let rows = statements(source, false)?;
    if !re!(r"(?i)^stateDiagram(?:-v2)?$").is_match(rows.first().map_or("", |r| r.1)) {
        return Err("expected stateDiagram declaration".into());
    }
    let mut model = Model::default();
    let mut note: Option<Note> = None;
    let mut n = 0;
    parse_lines(&rows[1..], |text| {
        if let Some(mut item) = note.take() {
            if re!(r"(?i)^end\s+note$").is_match(text) {
                return item.emit(&mut model, n);
            }
            item.rows.push(text.into());
            note = Some(item);
            return Ok(());
        }
        if text == "}" {
            return model.close();
        }
        if let Some(m) = re!(r"(?i)^direction\s+").find(text) {
            return model.direction(&text[m.end()..]);
        }
        if let Some(m) = re!(r"(?i)^state\s+").find(text) {
            return declaration(&text[m.end()..], &mut model);
        }
        if let Some(m) = re!(r"(?i)^note\s+(left|right)\s+of\s+").captures(text) {
            let mut cursor = Cursor::new(&text[m[0].len()..]);
            let id = cursor.id()?;
            model.vertex(id, None, "round")?;
            n += 1;
            let mut item = Note {
                owner: id.into(),
                left: m[1].eq_ignore_ascii_case("left"),
                rows: Vec::new(),
            };
            if cursor.eat(":") {
                item.rows.push(cursor.0.into());
                return item.emit(&mut model, n);
            }
            if !cursor.0.is_empty() {
                return Err("expected : or a multiline note".into());
            }
            note = Some(item);
            return Ok(());
        }
        let mut cursor = Cursor::new(text);
        let mut from = state_node(&mut cursor, &mut model, true)?;
        if cursor.0.starts_with("::") {
            return Err("unsupported state styling".into());
        }
        if cursor.eat(":") {
            let description = label(cursor.0)?;
            let v = &mut model.graph.nodes[from];
            if let Some(g) = model.graph.groups.iter_mut().find(|g| g.id == v.id) {
                g.label = description;
                return Ok(());
            }
            if model.explicit.insert(v.id.clone()) {
                v.label = description;
            } else {
                v.label.push('\n');
                v.label += &description;
            }
            return Ok(());
        }
        while !cursor.0.is_empty() {
            if !cursor.eat("-->") {
                return Err("expected a state transition -->".into());
            }
            let to = state_node(&mut cursor, &mut model, false)?;
            let mut edge = Edge {
                from: model.graph.nodes[from].id.clone(),
                to: model.graph.nodes[to].id.clone(),
                ..Edge::default()
            };
            if cursor.0.starts_with("::") {
                return Err("unsupported state styling".into());
            }
            if cursor.eat(":") {
                edge.label = label(cursor.0)?;
                cursor.0 = "";
            }
            model.connect(edge)?;
            from = to;
        }
        Ok(())
    })?;
    if note.is_some() {
        return Err("unclosed state note".into());
    }
    model.finish()
}
pub fn mindmap(source: &str) -> Result<Graph> {
    let mut lines = source.split('\n');
    if !lines
        .next()
        .unwrap_or("")
        .trim()
        .eq_ignore_ascii_case("mindmap")
    {
        return Err("expected mindmap declaration".into());
    }
    let mut model = Model::default();
    model.direction("LR")?;
    let mut path: Vec<(String, usize)> = Vec::new();
    for (i, raw) in lines.enumerate() {
        let text = raw.trim();
        if text.is_empty() {
            continue;
        }
        let indent = raw
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum::<usize>();
        while path.last().is_some_and(|x| x.1 >= indent) {
            path.pop();
        }
        if path.is_empty() && !model.graph.nodes.is_empty() {
            return Err(format!("line {}: expected a single mindmap root", i + 2));
        }
        if unsupported(text) || text.contains("::") {
            return Err("unsupported mindmap directive".into());
        }
        let mut id = format!("@topic:{i}");
        let mut item = (label(text)?, if path.is_empty() { "pill" } else { "round" });
        let prefix = identifier(text);
        let mut cursor = Cursor::new(&text[prefix.len()..]);
        if cursor.0.starts_with(['(', '[', ')', '{']) && text[prefix.len()..] == *cursor.0 {
            item = cursor
                .shape(true)?
                .filter(|_| cursor.0.is_empty())
                .ok_or("invalid mindmap shape")?;
            if !prefix.is_empty() {
                id = prefix.into();
            }
        }
        if model.graph.nodes.iter().any(|v| v.id == id) {
            return Err(format!("duplicate mindmap ID {id}"));
        }
        model.vertex(&id, Some(item), "round")?;
        if let Some((from, _)) = path.last() {
            model.connect(Edge {
                from: from.clone(),
                to: id.clone(),
                end: "none",
                ..Edge::default()
            })?;
        }
        path.push((id, indent));
    }
    model.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_and_links() {
        let g = flow(
            r"flowchart TB
            a[Box] --> b(Round) --> c([Start]) --> d[[Process]] --> e[(Data)]
            f((Point)) --> g(((Double))) --> h>Send] --> i{Choose} --> j{{Prepare}}
            k[/L/] --> l[\R\] --> m[/A\] --> n[\B/]",
        )
        .unwrap();
        assert_eq!(
            g.nodes.iter().map(|v| v.shape).collect::<Vec<_>>(),
            [
                "rect",
                "round",
                "pill",
                "subroutine",
                "cylinder",
                "circle",
                "double-circle",
                "asymmetric",
                "diamond",
                "hexagon",
                "parallelogram",
                "parallelogram-alt",
                "trapezoid",
                "trapezoid-alt"
            ]
        );
        let g =
            flow("graph LR;A---B;B<--C;C<-->D;D o--o E;E x--x F;F-..->G;G====>H;H~~~A").unwrap();
        assert_eq!(
            g.edges
                .iter()
                .take(5)
                .map(|e| (e.start, e.end))
                .collect::<Vec<_>>(),
            [
                ("none", "none"),
                ("arrow", "none"),
                ("arrow", "arrow"),
                ("circle", "circle"),
                ("cross", "cross")
            ]
        );
        assert_eq!(g.edges[5].length, 2);
        assert_eq!(g.edges[6].length, 3);
        assert_eq!(g.edges[7].style, "invisible");
    }
    #[test]
    fn groups_and_references() {
        let g=flow("flowchart LR; X --> batch;subgraph batch [묶음];direction LR;A[시작] --> B;subgraph internal;B --> C;end;end;batch --> Z").unwrap();
        assert_eq!(g.groups[1].parent, "batch");
        assert_eq!(g.edges[0].to, "A");
        assert_eq!(g.edges[3].from, "C");
        let g=state("stateDiagram-v2\nstate \"My group\" as Batch\n[*] --> Batch\nstate Batch {\nA-->B\n}\nBatch --> [*]").unwrap();
        assert_eq!(g.groups[0].label, "My group");
        assert_eq!(g.edges[0].to, "A");
        assert_eq!(g.edges.last().unwrap().from, "B");
        let g=mindmap("mindmap\n root((문서))\n   Manual\n     examples\n   app)App(\n     examples\n   sdk{{SDK}}").unwrap();
        assert_eq!(g.nodes.len(), 6);
        assert_eq!(g.nodes[3].shape, "cloud");
        assert_eq!(g.edges[4].from, "root");
    }
    #[test]
    fn quotes_and_fanout() {
        let g = flow(
            r#"flowchart LR
            desk["파일 ] & ; 열기<br/>보기"] -->|"성공 | 실패"| local
            local -- "화살표 --> 문자" --> 결과[성공; 완료]
            결과 -. 데이터 .-> cache[(저장\n내역)]
            cache == 응답 ==> desk"#,
        )
        .unwrap();
        assert_eq!(g.nodes[0].label, "파일 ] & ; 열기\n보기");
        assert_eq!(
            g.edges.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(),
            ["성공 | 실패", "화살표 --> 문자", "데이터", "응답"]
        );
        assert_eq!(
            flow("graph TD; A & B -->|all| C & D --> E")
                .unwrap()
                .edges
                .len(),
            6
        );
        let ids = (0..13)
            .map(|n| format!("s{n}"))
            .collect::<Vec<_>>()
            .join("&");
        assert!(flow(&format!("graph TD; {ids}-->{ids}")).is_err());
    }
}
