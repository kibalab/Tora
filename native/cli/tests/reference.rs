//! Publish generated API references with the same CLI that authors use.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn run(root: &Path, args: &[&str], success: bool) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tora"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let result = command
        .current_dir(root)
        .args(args)
        .env_remove("TORA_STUDIO")
        .env_remove("TORA_DOWNLOADS")
        .output()
        .unwrap();
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.status.success(), success, "{args:?}\n{message}");
    message
}

fn search_records(dist: &Path) -> Vec<Value> {
    let asset = fs::read_dir(dist.join("assets"))
        .unwrap()
        .flatten()
        .find(|entry| entry.file_name().to_string_lossy().starts_with("search-"))
        .unwrap();
    let payload = fs::read_to_string(asset.path()).unwrap();
    let json = payload
        .strip_prefix("window.__KD_INDEX=")
        .unwrap()
        .strip_suffix(';')
        .unwrap();
    serde_json::from_str(json).unwrap()
}

#[test]
fn api_pages_build_in_both_formats_and_expose_symbols_without_running_examples() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("tora.yml"), "title: Guide\nlocale: en\n").unwrap();
    fs::write(
        root.join("docs/index.md"),
        "# Guide\n\n[Notes](api.md#api-createnote) · [Options](sdk.md#api-config)\n",
    )
    .unwrap();
    fs::write(
        root.join("notes.yaml"),
        r#"openapi: 3.1.0
info: { title: Notes, version: '1.0' }
paths:
  /notes/{id}:
    post:
      operationId: createNote
      summary: 'New <script>bad</script> ![x](https://example.invalid/x)'
      description: |-
        :::snippet ./not-an-input.js
        :::choice os
      responses:
        '201':
          description: 'Saved | queued'
          content:
            application/json:
              schema: { type: [string, 'null'] }
              example: 'do-not-show-response'
"#,
    )
    .unwrap();
    fs::write(
        root.join("plugin.ts"),
        "import './missing-module'\nexport interface Config<T> { value?: T | null }\n",
    )
    .unwrap();
    for (input, out) in [("notes.yaml", "docs/api.md"), ("plugin.ts", "docs/sdk.md")] {
        let mut args = vec!["api", "--from", input, "--out", out];
        run(root, &args, true);
        args.push("--check");
        run(root, &args, true);
    }
    run(root, &["check"], true);
    for target in ["web", "help"] {
        run(root, &["build", "--target", target, "--out", target], true);
        let dist = root.join(target);
        let api = fs::read_to_string(dist.join("api/index.html")).unwrap();
        for text in ["Saved | queued", "string | null", "&lt;script&gt;bad"] {
            assert!(api.contains(text), "{target} missing {text}");
        }
        for text in [
            "<script>bad",
            "src=\"https://example.invalid",
            "do-not-show-response",
        ] {
            assert!(!api.contains(text), "{target} rendered {text}");
        }
        let sdk = fs::read_to_string(dist.join("sdk/index.html")).unwrap();
        assert!(sdk.contains("T | null"));
        let rows = search_records(&dist);
        let operation = rows
            .iter()
            .find(|r| r["section"] == "api-createnote" && r["symbols"][0]["kind"] == "api")
            .unwrap();
        assert_eq!(
            operation["symbols"],
            json!([
                {"kind":"api","name":"POST /notes/{id}"},
                {"kind":"api","name":"createNote"}
            ])
        );
    }
}

#[test]
fn api_check_and_watch_flags_validate_before_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let out = "docs/nested/api.md";
    let mut args = vec!["api", ".", "--from", "plugin.py", "--out", out, "--check"];
    fs::write(root.join("plugin.py"), "def first(): pass").unwrap();
    assert!(run(root, &args, false).contains("out of date"));
    args.push("--watch");
    assert!(run(root, &args, false).contains("--check or --watch"));
    assert!(!root.join("docs").exists());
    args.truncate(6);
    run(root, &args, true);
    let original = fs::read(root.join(out)).unwrap();
    args.push("--check");
    run(root, &args, true);
    fs::write(root.join("plugin.py"), "def second(): pass").unwrap();
    assert!(run(root, &args, false).contains("out of date"));
    assert_eq!(fs::read(root.join(out)).unwrap(), original);
}
