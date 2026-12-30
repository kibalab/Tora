//! Explicit, trusted build transforms. A document cannot load a plugin.
use crate::{safe_part, Result};
use std::{collections::HashSet, sync::Arc};
pub struct Document<'a> {
    pub file: &'a str,
    pub id: &'a str,
    pub locale: &'a str,
    pub edition: &'a str,
}
type Transform = dyn Fn(&str, &Document<'_>) -> Result<String> + Send + Sync;
#[derive(Clone)]
pub struct BuildPlugin {
    id: String,
    transform: Arc<Transform>,
}
impl BuildPlugin {
    pub fn new(
        id: impl Into<String>,
        transform: impl Fn(&str, &Document<'_>) -> Result<String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            transform: Arc::new(transform),
        }
    }
    pub(crate) fn apply(&self, source: &str, doc: &Document<'_>, offset: usize) -> Result<String> {
        (self.transform)(source, doc)
            .map_err(|err| format!("{}:{} [{}] {err}", doc.file, offset + 1, self.id))
    }
}
pub fn validate(plugins: &[BuildPlugin]) -> Result<()> {
    let mut seen = HashSet::new();
    for p in plugins {
        if !safe_part(&p.id, false) || !seen.insert(&p.id) {
            return Err(format!("Unsupported build plugin or permissions: {}", p.id));
        }
    }
    Ok(())
}
#[test]
fn plugins_have_ordered_effects_and_cannot_be_declared_by_a_page() {
    use crate::{compile, Files, Options};
    let sources = Files::from([(
        "docs/index.md".into(),
        b"---\nid: home\n---\n# [[product]]".to_vec(),
    )]);
    let first = BuildPlugin::new("first", |body, doc| {
        assert_eq!(
            (doc.file, doc.id, doc.locale, doc.edition),
            ("docs/index.md", "home", "und", "current")
        );
        assert!(!body.contains("id:"));
        Ok(body.replace("[[product]]", "Test"))
    });
    let second = BuildPlugin::new("second", |body, _| Ok(body.replace("Test", "Manual")));
    let mut opts = Options {
        plugins: vec![first.clone(), second],
        ..Default::default()
    };
    let result = compile(&sources, &opts).unwrap();
    assert!(String::from_utf8_lossy(&result.files["index.html"]).contains("<h1>Manual</h1>"));
    opts.plugins.push(first);
    assert!(compile(&sources, &opts).is_err());
    opts.plugins = vec![BuildPlugin::new("fail", |_, _| Err("bad title".into()))];
    assert!(compile(&sources, &opts)
        .err()
        .unwrap()
        .contains("docs/index.md:4 [fail] bad title"));
}
