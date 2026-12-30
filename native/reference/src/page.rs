//! Inert Markdown output. Protect inline markup, Tora directives and user
//! supplied code fences before the generated page reaches the compiler.
use super::Result;
use std::collections::HashSet;
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
pub fn compact(value: &str) -> String {
    re!(r"[\x00-\x1f\x7f\s]+")
        .replace_all(value, " ")
        .trim()
        .to_owned()
}
pub fn plain(value: &str) -> String {
    let mut text = String::new();
    for (i, c) in compact(value).chars().enumerate() {
        if "\\`|*_~[]<>!&{}#".contains(c) || i == 0 && ":+=-".contains(c) {
            text.push('\\');
        }
        text.push(c);
    }
    re!(r"^([0-9]{1,9})([.)]) ")
        .replace(&text, r"$1\$2 ")
        .into_owned()
}
pub fn ticks(s: &str, size: usize) -> String {
    let n = re!(r"`+")
        .find_iter(s)
        .map(|m| m.len() + 1)
        .max()
        .unwrap_or(0);
    "`".repeat(n.max(size))
}
pub fn code(value: &str) -> String {
    literal(&compact(value))
}
pub fn cell(value: &str) -> String {
    literal(&compact(value).replace('|', "\\|"))
}
fn literal(label: &str) -> String {
    if label.is_empty() {
        return "—".into();
    }
    if !label.contains('`') {
        return format!("`{label}`");
    }
    let fence = ticks(label, 2);
    format!("{fence} {label} {fence}")
}
pub fn joined(parts: impl IntoIterator<Item = String>) -> String {
    parts
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

pub type Rows = Vec<Vec<String>>;
pub struct Page {
    ko: bool,
    blocks: Vec<String>,
    symbols: Vec<String>,
    anchors: HashSet<String>,
    bytes: usize,
    rows: usize,
}
impl Page {
    pub fn new(locale: &str) -> Self {
        let ko = locale == "und"
            || locale
                .split('-')
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case("ko"));
        Self {
            ko,
            blocks: vec![],
            symbols: vec![],
            anchors: HashSet::new(),
            bytes: 0,
            rows: 0,
        }
    }
    pub fn t(&self, ko: &'static str, en: &'static str) -> &'static str {
        if self.ko {
            ko
        } else {
            en
        }
    }
    pub fn add(&mut self, block: String) -> Result<()> {
        if !block.is_empty() {
            self.bytes += block.len() + 2;
            if self.bytes > MAX_BYTES {
                return Err("Generated API page exceeds 2 MiB".into());
            }
            self.blocks.push(block);
        }
        Ok(())
    }
    pub fn section(&mut self, name: &str, alias: &str, level: usize) -> Result<()> {
        if self.anchors.len() >= 256 {
            return Err("Too many API sections (maximum 256)".into());
        }
        let normalized = compact(if alias.is_empty() { name } else { alias }).to_lowercase();
        let slug = re!(r"[^\p{L}\p{N}_-]+")
            .replace_all(&normalized, "-")
            .trim_matches('-')
            .chars()
            .take(90)
            .collect::<String>();
        let stem = format!("api-{}", if slug.is_empty() { "item" } else { &slug });
        let mut id = stem.clone();
        let mut count = 2;
        while !self.anchors.insert(id.clone()) {
            id = format!("{stem}-{count}");
            count += 1;
        }
        for key in [name, if alias == name { "" } else { alias }] {
            if key.is_empty() {
                continue;
            }
            if key.encode_utf16().count() > 512 {
                return Err("API name exceeds 512 characters".into());
            }
            // Property order and escaping are part of generated-file identity.
            let key = serde_json::to_string(&compact(key)).map_err(|e| e.to_string())?;
            self.symbols.push(format!(
                "  - {{\"kind\":\"api\",\"name\":{key},\"anchor\":\"{id}\"}}"
            ));
        }
        self.add(format!("{} {} {{#{id}}}", "#".repeat(level), plain(name)))
    }
    pub fn snippet(&mut self, language: &str, signature: &str) -> Result<()> {
        if signature.encode_utf16().count() > 8192 {
            return Err("API signature or example exceeds 8192 characters".into());
        }
        let fence = ticks(signature, 3);
        self.add(format!("{fence}{language}\n{signature}\n{fence}"))
    }
    pub fn table(&mut self, heading: &str, headers: &[&str], rows: Rows) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        self.rows += rows.len();
        if self.rows > 4096 {
            return Err("Too many API table entries (maximum 4096)".into());
        }
        if !heading.is_empty() {
            self.add(format!("**{heading}**"))?;
        }
        let mut block = format!(
            "| {} |\n| {} |",
            headers.join(" | "),
            vec!["---"; headers.len()].join(" | ")
        );
        for row in rows {
            block.push('\n');
            block.push_str("| ");
            block.push_str(
                &row.iter()
                    .map(|s| if s.is_empty() { "—" } else { s.as_str() })
                    .collect::<Vec<_>>()
                    .join(" | "),
            );
            block.push_str(" |");
            if block.len() > MAX_BYTES {
                return Err("Generated API page exceeds 2 MiB".into());
            }
        }
        self.add(block)
    }
    pub fn markdown(self) -> Result<String> {
        if self.symbols.is_empty() {
            return Err("No supported public API declarations or operations found".into());
        }
        let body = format!(
            "kind: api\ngroup: API\nsymbols:\n{}\n---\n\n{}\n",
            self.symbols.join("\n"),
            self.blocks.join("\n\n")
        );
        if body.len() > MAX_BYTES {
            return Err("Generated API page exceeds 2 MiB".into());
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escape() {
        assert_eq!(plain(" :::snippet x"), r"\:::snippet x");
        assert_eq!(plain("2) item"), r"2\) item");
        assert_eq!(plain("[link] <img>"), r"\[link\] \<img\>");
        assert_eq!(cell("string | null"), r"`string \| null`");
        assert_eq!(code("``"), "``` `` ```");
    }
}
