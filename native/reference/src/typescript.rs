//! Parse one local source with Oxc's JavaScript/TypeScript grammar. The
//! extractor never resolves imports, loads tsconfig, or evaluates code.
//! Walk a common ESTree representation for JS, JSX, TS and TSX nodes.
use super::{
    page::{cell, code, compact, joined, plain, Page, Rows},
    Result,
};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use serde_json::Value as Node;
use std::collections::HashMap;

fn prop<'a>(node: &'a Node, key: &str) -> &'a str {
    node[key].as_str().unwrap_or("")
}
fn kind(n: &Node) -> &str {
    prop(n, "type")
}
fn children<'a>(n: &'a Node, key: &str) -> &'a [Node] {
    n[key].as_array().map_or(&[], Vec::as_slice)
}
fn name(n: &Node) -> String {
    match kind(n) {
        "Identifier" => prop(n, "name").to_string(),
        "Literal" => match &n["value"] {
            Node::String(s) => s.clone(),
            Node::Number(num) => num.to_string(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}
fn span(n: &Node) -> (usize, usize) {
    (
        n["start"].as_u64().unwrap_or(0) as usize,
        n["end"].as_u64().unwrap_or(0) as usize,
    )
}
fn function(n: &Node) -> bool {
    matches!(
        kind(n),
        "FunctionExpression"
            | "FunctionDeclaration"
            | "ArrowFunctionExpression"
            | "TSDeclareFunction"
            | "TSEmptyBodyFunctionExpression"
            | "TSMethodSignature"
            | "TSDeclareMethod"
    )
}
fn callable_of(member: &Node) -> Option<&Node> {
    if function(member) {
        Some(member)
    } else if function(&member["value"]) {
        Some(&member["value"])
    } else {
        None
    }
}
#[derive(Default, Debug)]
struct Tag {
    kind: String,
    name: String,
    ty: String,
    text: String,
    optional: bool,
}
impl Tag {
    fn parse(kind: String, s: &str) -> Self {
        let mut tag = Self {
            kind,
            ..Self::default()
        };
        let mut rest = s.trim();
        if matches!(
            tag.kind.as_str(),
            "param" | "return" | "returns" | "throws" | "exception" | "type" | "arg" | "argument"
        ) {
            if rest.starts_with('{') {
                let mut depth = 0;
                for (i, c) in rest.char_indices() {
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                tag.ty = compact(&rest[1..i]);
                                rest = rest[i + 1..].trim();
                                break;
                            }
                        }
                        _ => (),
                    }
                }
            }
            if matches!(tag.kind.as_str(), "param" | "arg" | "argument") {
                tag.kind = "param".into();
                if let Some(m) = re!(r"^(\[[^]]+\]|\S+)").find(rest) {
                    tag.optional = m.as_str().starts_with('[');
                    let name = m.as_str().trim_matches(['[', ']']);
                    tag.name = name.split('=').next().unwrap_or("").trim().to_owned();
                    rest = rest[m.end()..].trim_start();
                }
            }
        }
        tag.text = if tag.kind == "example" {
            rest.to_string()
        } else {
            plain(rest.strip_prefix('-').unwrap_or(rest).trim_start())
        };
        tag
    }
}

#[derive(Default, Debug)]
struct Doc {
    summary: String,
    tags: Vec<Tag>,
}
impl Doc {
    fn parse(raw: &str) -> Self {
        let body = raw
            .trim_start_matches("/**")
            .trim_end_matches("*/")
            .lines()
            .map(|line| {
                let s = line.trim_start().strip_prefix('*').unwrap_or(line);
                s.strip_prefix(' ').unwrap_or(s)
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut doc = Self::default();
        let mut cur = None::<String>;
        let mut start = 0;
        for m in re!(r"(?:^|\s)@([A-Za-z]+)\b").captures_iter(&body) {
            let label = m.get(0).unwrap();
            if let Some(kind) = cur.take() {
                doc.tags.push(Tag::parse(kind, &body[start..label.start()]));
            } else {
                doc.summary = plain(&body[..label.start()]);
            }
            cur = Some(m[1].to_owned());
            start = label.end();
        }
        if let Some(kind) = cur {
            doc.tags.push(Tag::parse(kind, &body[start..]));
        } else {
            doc.summary = plain(&body);
        }
        doc
    }
    fn visible(&self) -> bool {
        !self.tags.iter().any(|t| {
            matches!(
                t.kind.as_str(),
                "private" | "protected" | "internal" | "ignore"
            )
        })
    }
    fn details(&self, page: &mut Page) -> Result<()> {
        page.add(self.summary.clone())?;
        if let Some(deprecated) = self.tags.iter().find(|t| t.kind == "deprecated") {
            page.add(format!(
                "**{}** {}",
                page.t("지원 중단 예정", "Deprecated"),
                deprecated.text
            ))?;
        }
        Ok(())
    }
    fn examples(&self, page: &mut Page, lang: &str) -> Result<()> {
        for tag in self
            .tags
            .iter()
            .filter(|t| t.kind == "example" && !t.text.is_empty())
        {
            page.add(format!("**{}**", page.t("예제", "Example")))?;
            page.snippet(lang, &tag.text)?;
        }
        Ok(())
    }
    fn ty(&self) -> String {
        self.tags
            .iter()
            .find(|t| t.kind == "type")
            .map(|t| t.ty.clone())
            .unwrap_or_default()
    }
}

struct Context<'a> {
    source: &'a str,
    language: &'static str,
    comments: Vec<(usize, usize)>,
}
impl Context<'_> {
    fn doc(&self, n: &Node) -> Doc {
        let (start, _) = span(n);
        let pos = self.comments.partition_point(|&(_, end)| end <= start);
        if pos == 0 {
            return Doc::default();
        }
        let (begin, end) = self.comments[pos - 1];
        let comment = &self.source[begin..end];
        if comment.starts_with("/**") && self.source[end..start].trim().is_empty() {
            Doc::parse(comment)
        } else {
            Doc::default()
        }
    }
    fn visible(&self, n: &Node) -> bool {
        !matches!(prop(n, "accessibility"), "private" | "protected")
            && kind(&n["key"]) != "PrivateIdentifier"
            && self.doc(n).visible()
    }
    fn print(&self, n: &Node) -> String {
        if n.is_null() {
            return String::new();
        }
        let (mut start, end) = span(n);
        let mut raw = String::new();
        for &(s, e) in &self.comments[self.comments.partition_point(|&(_, end)| end <= start)..] {
            if s >= end {
                break;
            }
            if start <= s && e <= end {
                raw += &self.source[start..s];
                raw.push(' ');
                start = e;
            }
        }
        raw += self.source.get(start..end).unwrap_or("");
        compact(&raw)
    }
    fn ty(&self, n: &Node) -> String {
        let t = &n["typeAnnotation"];
        if kind(t) == "TSTypeAnnotation" {
            self.print(&t["typeAnnotation"])
        } else {
            self.print(t)
        }
    }
    fn generics(&self, n: &Node) -> String {
        let params = children(&n["typeParameters"], "params");
        if params.is_empty() {
            return String::new();
        }
        format!(
            "<{}>",
            params
                .iter()
                .map(|v| self.print(v))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
    fn callable(
        &self,
        page: &mut Page,
        label: &str,
        n: &Node,
        doc: &Doc,
        member: Option<&Node>,
    ) -> Result<()> {
        page.section(label, "", if member.is_some() { 3 } else { 2 })?;
        doc.details(page)?;
        let params: Vec<_> = doc.tags.iter().filter(|t| t.kind == "param").collect();
        let returns = doc
            .tags
            .iter()
            .find(|t| matches!(t.kind.as_str(), "returns" | "return"));
        let mut result = self.print(&n["returnType"]["typeAnnotation"]);
        if result.is_empty() {
            if let Some(tag) = returns {
                result.clone_from(&tag.ty);
            }
        }
        let mut rows = Rows::new();
        let mut args = Vec::new();
        for (i, p) in children(n, "params").iter().enumerate() {
            let orig = p;
            let p = if kind(p) == "TSParameterProperty" {
                &p["parameter"]
            } else {
                p
            };
            let rest = kind(p) == "RestElement";
            let init = kind(p) == "AssignmentPattern";
            let id = if rest {
                &p["argument"]
            } else if init {
                &p["left"]
            } else {
                p
            };
            let mut key = name(id);
            if key.is_empty() {
                key = params
                    .get(i)
                    .map(|tag| tag.name.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("arg{}", i + 1));
            }
            let tag = params.iter().find(|tag| tag.name == key);
            let mut ty = self.ty(id);
            if ty.is_empty() {
                ty = self.ty(p);
            }
            if ty.is_empty() {
                if let Some(tag) = tag {
                    ty.clone_from(&tag.ty);
                }
            }
            let optional = id["optional"] == true || init || tag.is_some_and(|tag| tag.optional);
            let param = format!(
                "{}{key}{}",
                if rest { "..." } else { "" },
                if optional { "?" } else { "" }
            );
            let description = tag
                .filter(|tag| !tag.text.is_empty())
                .map(|tag| tag.text.clone())
                .unwrap_or_else(|| self.doc(orig).summary);
            rows.push(vec![cell(&param), cell(&ty), description]);
            args.push(if ty.is_empty() {
                param
            } else {
                format!("{param}: {ty}")
            });
        }
        let mut prefix = String::new();
        if member.is_some_and(|m| m["static"] == true && kind(m) != "PropertyDefinition") {
            prefix += "static ";
        }
        if n["async"] == true {
            prefix += "async ";
        }
        let accessor = member.map_or("", |m| prop(m, "kind"));
        if matches!(accessor, "get" | "set") {
            prefix += accessor;
            prefix.push(' ');
        }
        let mut signature = format!("{prefix}{label}{}({})", self.generics(n), args.join(", "));
        if !result.is_empty() {
            signature += &format!(": {result}");
        }
        page.snippet(self.language, &signature)?;
        page.table(page.t("매개변수", "Parameters"), &columns(page), rows)?;
        if !result.is_empty() || returns.is_some() {
            page.add(joined([
                format!("**{}**", page.t("반환", "Returns")),
                if result.is_empty() {
                    String::new()
                } else {
                    code(&result)
                },
                returns.map(|tag| tag.text.clone()).unwrap_or_default(),
            ]))?;
        }
        for t in doc
            .tags
            .iter()
            .filter(|tag| matches!(tag.kind.as_str(), "throws" | "exception"))
        {
            page.add(joined([
                format!("**{}**", page.t("예외", "Throws")),
                if t.ty.is_empty() {
                    String::new()
                } else {
                    code(&t.ty)
                },
                t.text.clone(),
            ]))?;
        }
        doc.examples(page, self.language)
    }
    fn class(&self, page: &mut Page, label: &str, n: &Node, doc: &Doc) -> Result<()> {
        let class = matches!(kind(n), "ClassDeclaration" | "ClassExpression");
        let interface = kind(n) == "TSInterfaceDeclaration";
        let kind_name = if class {
            "class"
        } else if interface {
            "interface"
        } else {
            "enum"
        };
        let mut heading = format!("{kind_name} {label}{}", self.generics(n));
        if class && !n["superClass"].is_null() {
            heading += &format!(
                " extends {}{}",
                self.print(&n["superClass"]),
                self.print(&n["superTypeArguments"])
            );
        }
        for key in ["extends", "implements"] {
            let parents = children(n, key);
            if !parents.is_empty() {
                heading += &format!(
                    " {key} {}",
                    parents
                        .iter()
                        .map(|p| self.print(p))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
        }
        page.snippet(self.language, &heading)?;
        let members = if class || interface {
            children(&n["body"], "body")
        } else {
            children(&n["body"], "members")
        };
        let mut fields = Rows::new();
        let mut methods = Vec::new();
        for member in members {
            if !self.visible(member) || member["computed"] == true {
                continue;
            }
            let key = if kind(member) == "TSEnumMember" {
                name(&member["id"])
            } else if prop(member, "kind") == "constructor" {
                "constructor".into()
            } else {
                name(&member["key"])
            };
            if key.is_empty() {
                continue;
            }
            if let Some(f) = callable_of(member) {
                methods.push((member, key, f));
                continue;
            }
            let docs = self.doc(member);
            let mut ty = self.ty(member);
            if ty.is_empty() {
                ty = docs.ty();
            }
            let mut value = String::new();
            if member["static"] == true {
                value += "static ";
            }
            if member["readonly"] == true {
                value += "readonly ";
            }
            value += &key;
            if member["optional"] == true {
                value.push('?');
            }
            fields.push(vec![cell(&value), cell(&ty), docs.summary]);
        }
        page.table(page.t("멤버", "Members"), &columns(page), fields)?;
        doc.examples(page, self.language)?;
        for (member, key, f) in methods {
            self.callable(
                page,
                &format!("{label}.{key}"),
                f,
                &self.doc(member),
                Some(member),
            )?;
        }
        Ok(())
    }
    fn declare(
        &self,
        page: &mut Page,
        label: &str,
        n: &Node,
        owner: &Node,
        var_kind: &str,
    ) -> Result<()> {
        if label.is_empty() || !self.visible(n) || !self.visible(owner) {
            return Ok(());
        }
        let doc = self.doc(owner);
        if function(n) {
            return self.callable(page, label, n, &doc, None);
        }
        if kind(n) == "VariableDeclarator" && function(&n["init"]) {
            return self.callable(page, label, &n["init"], &doc, None);
        }
        page.section(label, "", 2)?;
        doc.details(page)?;
        match kind(n) {
            "ClassDeclaration"
            | "ClassExpression"
            | "TSInterfaceDeclaration"
            | "TSEnumDeclaration" => return self.class(page, label, n, &doc),
            "TSTypeAliasDeclaration" => page.snippet(
                self.language,
                &format!(
                    "type {label}{} = {}",
                    self.generics(n),
                    self.print(&n["typeAnnotation"])
                ),
            )?,
            _ => {
                let mut ty = if kind(n) == "VariableDeclarator" {
                    self.ty(&n["id"])
                } else {
                    String::new()
                };
                if ty.is_empty() {
                    ty = doc.ty();
                }
                let mut signature = if var_kind.is_empty() {
                    label.to_owned()
                } else {
                    format!("{var_kind} {label}")
                };
                if !ty.is_empty() {
                    signature += &format!(": {ty}");
                }
                page.snippet(self.language, &signature)?;
            }
        }
        doc.examples(page, self.language)
    }
    fn module(&self, page: &mut Page, body: &[Node]) -> Result<()> {
        let mut aliases = HashMap::<String, Vec<String>>::new();
        let mut alias = |id: String, exported: String| {
            if id.is_empty() || exported.is_empty() {
                return;
            }
            let names = aliases.entry(id).or_default();
            if !names.contains(&exported) {
                names.push(exported);
            }
        };
        // Only local exports are followed. Never open a referenced module.
        for statement in body {
            if !self.visible(statement) {
                continue;
            }
            match kind(statement) {
                "ExportNamedDeclaration" if statement["source"].is_null() => {
                    for spec in children(statement, "specifiers") {
                        alias(name(&spec["local"]), name(&spec["exported"]));
                    }
                }
                "ExportDefaultDeclaration" if kind(&statement["declaration"]) == "Identifier" => {
                    alias(name(&statement["declaration"]), "default".into())
                }
                "TSExportAssignment" if kind(&statement["expression"]) == "Identifier" => {
                    alias(name(&statement["expression"]), "default".into())
                }
                "ExpressionStatement" => {
                    let expr = &statement["expression"];
                    if kind(expr) != "AssignmentExpression" || expr["operator"] != "=" {
                        continue;
                    }
                    let left = self.print(&expr["left"]);
                    let right = &expr["right"];
                    let Some(m) =
                        re!(r"^(?:module\.exports|exports)(?:\.([\p{L}_$][\p{L}\p{N}_$]*))?$")
                            .captures(&left)
                    else {
                        continue;
                    };
                    if m.get(1).is_none() && left != "module.exports" {
                        continue;
                    }
                    if kind(right) == "ObjectExpression" && m.get(1).is_none() {
                        for p in children(right, "properties") {
                            if p["computed"] == true {
                                continue;
                            }
                            let key = name(&p["key"]);
                            if key.is_empty() {
                                continue;
                            }
                            if p["shorthand"] == true {
                                alias(key.clone(), key);
                            } else if kind(&p["value"]) == "Identifier" {
                                alias(name(&p["value"]), key);
                            } else {
                                self.declare(page, &key, &p["value"], p, "")?;
                            }
                        }
                    } else {
                        let exported = m.get(1).map_or("default", |m| m.as_str());
                        if kind(right) == "Identifier" {
                            alias(name(right), exported.into());
                        } else {
                            self.declare(page, exported, right, statement, "")?;
                        }
                    }
                }
                _ => (),
            }
        }
        for statement in body {
            let exported = matches!(
                kind(statement),
                "ExportNamedDeclaration" | "ExportDefaultDeclaration"
            );
            let n = if exported {
                &statement["declaration"]
            } else {
                statement
            };
            let mut emit = |id: String, decl: &Node, var_kind: &str| -> Result<()> {
                let mut names = aliases.get(&id).cloned().unwrap_or_default();
                let direct = if id.is_empty() { "default".into() } else { id };
                if exported && !names.contains(&direct) {
                    names.push(direct);
                }
                for label in names {
                    self.declare(page, &label, decl, statement, var_kind)?;
                }
                Ok(())
            };
            match kind(n) {
                "FunctionDeclaration"
                | "TSDeclareFunction"
                | "ClassDeclaration"
                | "TSTypeAliasDeclaration"
                | "TSInterfaceDeclaration"
                | "TSEnumDeclaration" => emit(name(&n["id"]), n, "")?,
                "VariableDeclaration" => {
                    for d in children(n, "declarations") {
                        if kind(&d["id"]) == "Identifier" {
                            emit(name(&d["id"]), d, prop(n, "kind"))?;
                        }
                    }
                }
                "Identifier" => (),
                _ if kind(statement) == "ExportDefaultDeclaration" => {
                    self.declare(page, "default", n, statement, "")?
                }
                _ if kind(n) == "TSExportAssignment" && kind(&n["expression"]) != "Identifier" => {
                    self.declare(page, "default", &n["expression"], statement, "")?
                }
                _ => (),
            }
        }
        Ok(())
    }
}
fn columns(page: &Page) -> [&'static str; 3] {
    [
        page.t("이름", "Name"),
        page.t("유형", "Type"),
        page.t("설명", "Description"),
    ]
}
pub fn parse(page: &mut Page, source: &str, file: &str) -> Result<()> {
    let allocator = Allocator::default();
    let source_type =
        SourceType::from_path(file.to_ascii_lowercase()).map_err(|e| e.to_string())?;
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if let Some(error) = parsed.diagnostics.first() {
        let offset = error
            .labels
            .first()
            .map_or(0, |s| s.offset() as usize)
            .min(source.len());
        let line = 1 + source.as_bytes()[..offset]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        return Err(format!("line {line}: {error}"));
    }
    let language = if source_type.is_typescript() {
        "ts"
    } else {
        "js"
    };
    let comments = parsed
        .program
        .comments
        .iter()
        .map(|c| (c.span.start as usize, c.span.end as usize))
        .collect();
    let context = Context {
        source,
        language,
        comments,
    };
    // Oxc offsets are UTF-8 byte positions. Keep them unchanged to read the
    // exact type text from the source, including Unicode names and literals.
    let program: &oxc_ast::ast::Program<'_> = &parsed.program;
    let tree: Node = serde_json::from_str(&program.to_estree_json(true, false))
        .map_err(|e| format!("syntax tree: {e}"))?;
    page.add(format!("# {} API", plain(file)))?;
    context.module(page, children(&tree, "body"))
}
