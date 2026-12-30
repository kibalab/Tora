use sha2::{Digest, Sha256};
use tora_core::{compile, config, Files, Options, Source};

fn site(args: &str, settings: &str, inputs: &[(&str, &str)]) -> Files {
    let mut docs = Files::from([
        (
            "tora.yml".to_owned(),
            format!("title: excerpts\nlocale: en\n{settings}").into_bytes(),
        ),
        (
            "docs/index.md".to_owned(),
            format!("# Manual\n\n:::snippet {args}\n").into_bytes(),
        ),
    ]);
    for (path, code) in inputs {
        docs.insert(path.to_string(), code.as_bytes().to_vec());
    }
    docs
}
fn html(source: &Files) -> String {
    compile(source, &Options::default())
        .unwrap()
        .files
        .text("index.html")
        .unwrap()
}
fn error(source: &Files) -> String {
    compile(source, &Options::default())
        .err()
        .expect("expected compilation failure")
}
#[test]
fn shader_sources_and_shared_languages_render_offline_without_publishing_source_files() {
    let mut files = site(
        "@shared/snippets/frame.compute method=Main",
        "",
        &[
            (
                "shared/snippets/frame.compute",
                "float4 Main(float4 uv) : SV_Target {\n return saturate(uv);\n}\n",
            ),
            (
                "docs/snippets/pass.shader",
                "Shader \"Example\" { SubShader { Pass {} } }",
            ),
            (
                "docs/snippets/Paint.HLSL",
                "float3 color = float3(0.5,1,0); // sample",
            ),
            ("docs/snippets/uv.cginc", "float2 uv;"),
        ],
    );
    let md = files.get_mut("docs/index.md").unwrap();
    for p in ["pass.shader", "Paint.HLSL", "uv.cginc"] {
        md.extend(format!("\n:::snippet ./snippets/{p}\n").into_bytes());
    }
    for help in [false, true] {
        let out = compile(
            &files,
            &Options {
                help,
                ..Default::default()
            },
        )
        .unwrap();
        let page = out.files.text("index.html").unwrap();
        assert_eq!(page.matches("data-lang=\"hlsl\"").count(), 3);
        for sample in [
            "hljs-keyword\">Shader",
            "hljs-title\">Main",
            "hljs-built_in\">saturate",
            "hljs-number\">0.5",
            "hljs-comment\">// sample",
        ] {
            assert!(page.contains(sample), "{sample}");
        }
        assert!(!out.files.keys().any(|k| k.contains("frame.compute")));
    }
}

#[test]
fn custom_languages_are_inert_and_work_in_markdown_and_snippets() {
    let settings="languages:\n  draw:\n    extensions: [drawing]\n    keywords: [rotate]\n    builtins: [mix]\n    literals: [orange]\n    lineComment: '#'\n";
    let mut source = site(
        "snippets/a.drawing",
        settings,
        &[(
            "docs/snippets/a.drawing",
            "rotate \"mix\" # no rotate <script>\n",
        )],
    );
    source
        .get_mut("docs/index.md")
        .unwrap()
        .extend_from_slice(b"\n```draw\nmix(orange, 2)\n```");
    let page = html(&source);
    assert_eq!(page.matches("data-lang=\"draw\"").count(), 2);
    for token in [
        "hljs-keyword\">rotate",
        "hljs-built_in\">mix",
        "hljs-literal\">orange",
        "hljs-comment\"># no rotate &lt;script&gt;",
        "hljs-string\">&quot;mix&quot;",
    ] {
        assert!(page.contains(token), "{token}");
    }
    for bad in [
        "languages: {mermaid: {keywords: [x]}}",
        "languages: {one: {extensions: [cs]}}",
        "languages: {one: {extensions: [mod]}, two: {extensions: [mod]}}",
        "languages: {one: {keywords: ['<p>']}}",
        "languages: {one: {regex: ['^.*']}}",
    ] {
        assert!(config(bad).is_err(), "{bad}");
    }
}

#[test]
fn methods_ignore_comments_and_strings_and_never_leak_unselected_code() {
    let raw = r#"// class Frame { void Apply() {} }
class Other { int Apply() => 8; }
public class Frame {
    private const string Undisclosed = "int Apply() { }";
    public void Apply(int n) {
        var str = @"{ ""}}";
        /* } */
        if (n > 0) { Update(n); }
    }
    public int Limit() => 16;
}
"#;
    let source = |arg: &str| {
        site(
            &format!("@game/Frame.cs {arg}"),
            "snippetRoots: {game: Assets/Scripts}",
            &[("Assets/Scripts/Frame.cs", raw)],
        )
    };
    let output = compile(&source("method=Frame.Apply"), &Options::default()).unwrap();
    assert!(output.files.text("index.html").unwrap().contains("Update"));
    assert!(!output
        .files
        .values()
        .any(|v| String::from_utf8_lossy(v).contains("Undisclosed")));
    assert!(html(&source("class=Frame")).contains("Undisclosed"));
    assert!(html(&source("class=Frame method=Limit")).contains("16"));
    assert!(error(&source("method=Apply")).contains("ambiguous method"));
    assert!(error(&source("class=Other method=Limit")).contains("missing method"));
}

#[test]
fn named_nested_regions_lines_and_python_suites() {
    let raw="#region UI frame\r\n    value = 1\r\n    #region children\r\n    value = 2\r\n    #endregion\r\n#endregion\r\nnever show me\r\n";
    let source = |arg: &str| {
        site(
            &format!("snippets/frame.txt {arg}"),
            "",
            &[("docs/snippets/frame.txt", raw)],
        )
    };
    let page = html(&source(r#"region="UI frame""#));
    assert!(
        page.contains("value = 1") && page.contains("value = 2") && !page.contains("never show me")
    );
    assert!(html(&source("region=children")).contains(">value = 2</code>"));
    assert!(html(&source("lines=2-3")).contains("value = 1\n    #region children"));
    for arg in [
        "lines=4-1",
        "lines=0",
        "lines=1-8",
        "lines=1 lines=2",
        "region=lost",
        "lines=1 method=Apply",
        "raw=true",
    ] {
        let message = error(&source(arg));
        assert!(message.contains("docs/index.md:3 snippet"), "{message}");
    }
    let python=site("snippets/helper.py method=Palette.draw","",&[("docs/snippets/helper.py","class Palette:\n    def draw(self):\n        draw_color()\n    def ignore(self):\n        hidden_value()\n")]);
    let page = html(&python);
    assert!(page.contains("draw_color") && !page.contains("hidden_value"));
}

#[test]
fn compare_keeps_context_and_digest_only_tracks_the_selected_excerpt() {
    let digest = format!("{:x}", Sha256::digest(b"before\n8\nafter"));
    let source = |value: &str| {
        site(
            &format!("snippets/new.txt lines=1-3 compare=snippets/old.txt sha256={digest}"),
            "",
            &[
                ("docs/snippets/old.txt", "before\n4\nafter\nignored"),
                ("docs/snippets/new.txt", value),
            ],
        )
    };
    let page = html(&source("before\r\n8\r\nafter\r\nunpublished"));
    for token in [
        "data-lang=\"diff\"",
        "old.txt → new.txt",
        "hljs-deletion\">-4",
        "hljs-addition\">+8",
        " before\n",
        " after",
    ] {
        assert!(page.contains(token), "{token}");
    }
    assert!(!page.contains("unpublished"));
    let message = error(&source("before\n9\nafter"));
    assert!(message.contains(&format!("sha256={:x}", Sha256::digest(b"before\n9\nafter"))));
}
#[test]
fn selectors_and_comparisons_never_bypass_input_boundaries() {
    for bad in [
        "../outside",
        "C:/Private",
        "/outside",
        "src/.keys",
        "dist",
        "a/../../b",
    ] {
        assert!(config(&format!("snippetRoots: {{app: '{bad}'}}")).is_err());
    }
    for path in [
        "@game/../private.cs",
        "@game/.secret.cs",
        "@game/a.bin",
        "@shared/private.cs",
        "@shared/snippets/../private.cs",
        "@other/private.cs",
        "snippets/a.txt compare=../outside.cs",
    ] {
        let files = site(
            path,
            "snippetRoots: {game: src}",
            &[
                ("docs/snippets/a.txt", "a"),
                ("src/.secret.cs", "b"),
                ("shared/private.cs", "c"),
                ("src/a.bin", "d"),
                ("outside.cs", "e"),
            ],
        );
        assert!(error(&files).contains("docs/index.md:3"), "{path}");
    }
}
