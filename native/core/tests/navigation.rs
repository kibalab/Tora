use serde_json::{json, Value};
use tora_core::{compile, Files, Options, Source};

fn setup() -> Files {
    [
        (
            "tora.yml",
            "title: Product\nlocale: en\nurl: https://docs.example.org/\n",
        ),
        ("docs/index.md", "# Introduction"),
        (
            "docs/developer/network/vars.md",
            "---\nid: variables\nslug: properties\n---\n# Variables",
        ),
        ("docs/developer/network/rpc.md", "---\nid: rpc\n---\n# RPC"),
        (
            "docs/codec.md",
            "---\ngroup: [developer, codec]\norder: 30\n---\n# Codec",
        ),
        (
            "docs/overview.md",
            "---\ngroup: [developer, network]\norder: 10\n---\n# Network",
        ),
    ]
    .into_iter()
    .map(|(name, text)| (name.into(), text.as_bytes().to_vec()))
    .collect()
}
fn data(html: &str) -> Value {
    serde_json::from_str(
        html.split_once(r#"<script id="kd-data" type="application/json">"#)
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0,
    )
    .unwrap()
}

#[test]
fn inferred_and_explicit_paths_share_a_tree_in_every_output() -> Result<(), String> {
    let files = setup();
    for options in [
        Options::default(),
        Options {
            help: true,
            ..Default::default()
        },
        Options {
            draft: Some((
                "docs/developer/network/rpc.md".into(),
                "---\nid: rpc\n---\n# New".into(),
            )),
            ..Default::default()
        },
    ] {
        let site = compile(&files, &options)?;
        let html = site.files.text("developer/network/rpc/index.html")?;
        let rail = html
            .split_once(r#"<nav class="kd-rail""#)
            .unwrap()
            .1
            .split_once("</nav>")
            .unwrap()
            .0;
        assert_eq!(rail.matches("data-nav-key=").count(), 3);
        assert_eq!(
            rail.matches("<summary").count(),
            rail.matches("</details>").count()
        );
        assert!(rail.contains("Filter pages"));
        assert_eq!(
            data(&html)["page"]["navPath"],
            json!(["developer", "network"])
        );
        assert!(rail.find(">network<").unwrap() < rail.find(">Variables<").unwrap());
        assert!(rail.find(">Variables<").unwrap() < rail.find(">codec<").unwrap());
        assert!(rail.contains(r#"data-page-id="rpc" href="#));
        let vars = data(&html)["pages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "variables")
            .unwrap()
            .clone();
        assert_eq!(vars["group"], "developer / network");
        assert!(html.contains(if options.help {
            r#"href="../../../properties/index.html""#
        } else {
            r#"href="../../../properties/""#
        }));
        assert!(html.contains(r#">network</a>"#));
    }
    Ok(())
}

#[test]
fn recursive_nav_can_mix_leaf_ids_and_children_and_escape_labels() -> Result<(), String> {
    let mut files = setup();
    files.insert(
        "docs/nav.yml".into(),
        br#"
- index
- title: Developer
  pages:
    - overview
    - title: Network
      pages: [variables, rpc]
    - title: "<Codec & Data>"
      pages: [codec]
"#
        .to_vec(),
    );
    let site = compile(&files, &Options::default())?;
    let html = site.files.text("properties/index.html")?;
    assert_eq!(
        data(&html)["page"]["navPath"],
        json!(["Developer", "Network"])
    );
    assert!(html.contains("&lt;Codec &amp; Data&gt;"));
    assert!(!html.contains("<Codec & Data>"));
    let adjacent = html
        .split_once(r#"<nav class="kd-adjacent""#)
        .unwrap()
        .1
        .split_once("</nav>")
        .unwrap()
        .0;
    assert!(adjacent.contains(">Network</span>") && adjacent.contains(">RPC</span>"));
    Ok(())
}

#[test]
fn redirects_do_not_mask_invalid_navigation() {
    for (input, msg) in [
        (
            "- title: Group\n  pages: [{title: More, pages: [unknown]}]",
            "unknown page",
        ),
        (
            "- index\n- title: Group\n  pages: [index]",
            "duplicate page",
        ),
        ("- title: Group\n  pages: [{title: More}]", "expected pages"),
        ("- title: ''\n  pages: [index]", "category title"),
    ] {
        let mut files = setup();
        files.insert("docs/nav.yml".into(), input.as_bytes().to_vec());
        let err = compile(&files, &Options::default()).err().unwrap();
        assert!(err.contains("docs/nav.yml") && err.contains(msg), "{err}");
    }
}

#[test]
fn large_translated_preview_keeps_one_branch_per_parent_and_uses_local_titles() -> Result<(), String>
{
    let mut files = Files::new();
    files.insert(
        "tora.yml".into(),
        b"locale: en\nlocales: {en: {label: English}, ja: {label: Japanese}}\n".to_vec(),
    );
    files.insert("docs/index.md".into(), b"# Home".to_vec());
    files.insert("translations/ja/index.md".into(), b"# Start".to_vec());
    for i in 0..500 {
        let path = format!("api/mod-{}/ref/example-{i}.md", i % 10);
        files.insert(
            format!("docs/{path}"),
            format!("# Example {i}").into_bytes(),
        );
        if i % 3 == 0 {
            files.insert(
                format!("translations/ja/{path}"),
                format!("# Local {i}").into_bytes(),
            );
        }
    }
    let site = compile(
        &files,
        &Options {
            draft: Some(("translations/ja/index.md".into(), "# Start".into())),
            ..Default::default()
        },
    )?;
    let html = site.files.text("ja/index.html")?;
    let rail = html
        .split_once(r#"<nav class="kd-rail""#)
        .unwrap()
        .1
        .split_once("</nav>")
        .unwrap()
        .0;
    assert_eq!(rail.matches("data-nav-key=").count(), 21);
    assert_eq!(rail.matches("data-page-id=").count(), 501);
    assert!(rail.contains(">Local 0<") && !rail.contains(">Example 0 · English<"));
    assert!(rail.contains(">Example 1 · English<"));
    Ok(())
}

#[test]
fn literal_slashes_explicit_root_and_depth_limits() -> Result<(), String> {
    let mut files = setup();
    let doc = "docs/developer/network/vars.md";
    files.insert(doc.into(), b"---\ngroup: []\n---\n# Variables".to_vec());
    files.insert(
        "docs/codec.md".into(),
        b"---\ngroup: 'Input / Output'\n---\n# Codec".to_vec(),
    );
    let site = compile(&files, &Options::default())?;
    let root = data(&site.files.text("developer/network/vars/index.html")?);
    let literal = data(&site.files.text("codec/index.html")?);
    assert_eq!(root["page"]["navPath"], json!([]));
    assert_eq!(literal["page"]["navPath"], json!(["Input / Output"]));
    let groups = ["Deep"; 33].join(", ");
    files.insert(
        doc.into(),
        format!("---\ngroup: [{groups}]\n---\n# Variables").into_bytes(),
    );
    let err = compile(&files, &Options::default()).err().unwrap();
    assert!(
        err.contains(doc) && err.contains("32 navigation levels"),
        "{err}"
    );
    Ok(())
}

#[test]
fn legacy_flat_list_points_to_disabled_mdx_and_honors_the_opt_in() -> Result<(), String> {
    let mut files = setup();
    files.insert(
        "docs/developer/distribution.mdx".into(),
        b"# Distribution".to_vec(),
    );
    files.insert(
        "docs/nav.yml".into(),
        b"- pages: [index]\n- title: Distribution\n  pages: [developer/distribution]\n".to_vec(),
    );
    let err = compile(&files, &Options::default()).err().unwrap();
    assert!(
        err.contains("docs/developer/distribution.mdx") && err.contains("--mdx"),
        "{err}"
    );
    let site = compile(
        &files,
        &Options {
            mdx: true,
            ..Default::default()
        },
    )?;
    let html = site.files.text("developer/distribution/index.html")?;
    assert_eq!(data(&html)["page"]["navPath"], json!(["Distribution"]));
    Ok(())
}
