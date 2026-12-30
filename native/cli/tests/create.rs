//! Exercise the packaged executable via stdin and argv, without a terminal.
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn run(dir: &Path, args: &[&str], input: &str, success: bool) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tora"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .args(args)
        .current_dir(dir)
        .env_remove("TORA_STUDIO")
        .env_remove("TORA_DOWNLOADS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(i32::from(!success)),
        "{args:?}\n{stdout}\n{stderr}"
    );
    stdout
}
fn read(root: &Path, file: &str) -> String {
    fs::read_to_string(root.join(file)).unwrap()
}
fn settings(path: &Path) -> serde_json::Value {
    tora_core::config(&read(path, "tora.yml")).unwrap()
}
#[test]
fn init_creates_only_the_first_page_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run(root, &["init"], "", true);
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
    assert!(read(root, "docs/index.md").starts_with("# "));
    fs::write(root.join("docs/index.md"), "# Edited").unwrap();
    run(root, &["init"], "", false);
    assert_eq!(read(root, "docs/index.md"), "# Edited");
}
#[test]
fn create_flags_do_not_prompt_or_replace_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("keep.txt"), "untouched").unwrap();
    run(
        root,
        &[
            "create",
            ".",
            "--template",
            "desktop",
            "--locale=en-US",
            "--title",
            "Ink (Desktop)",
        ],
        "",
        true,
    );
    let cfg = settings(root);
    assert_eq!(cfg["locale"], "en-US");
    assert_eq!(cfg["title"], "Ink (Desktop)");
    assert!(read(root, "docs/index.md").contains("Choose an installer"));
    run(root, &["create", ".", "--yes"], "", false);
    assert_eq!(settings(root), cfg);
    assert_eq!(read(root, "keep.txt"), "untouched");
}
#[test]
fn wizard_retries_invalid_choices_and_never_publishes_cancelled_work() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run(
        root,
        &["create", "--wizard"],
        "web\ncancelled\nGuide\nko\nn\n",
        true,
    );
    run(root, &["create", "--wizard"], "web\nunfinished\n", false);
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
    let text = run(
        root,
        &["init", "--wizard"],
        "invalid\n4\nmanual\n별빛\nbad_code\nko\ny\n",
        true,
    );
    for word in ["템플릿을 선택", "언어 코드", "tora edit", "tora dev"] {
        assert!(text.contains(word), "{text}");
    }
    let cfg = settings(&root.join("manual"));
    assert_eq!(cfg["title"], "별빛");
    assert!(cfg["axes"]["audience"]["options"]["player"].is_object());
}
#[test]
fn import_works_from_argv_and_wizard_and_checks_links_before_publication() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("src")).unwrap();
    let original = "# 안내서\n\n[시작](start.md)";
    fs::write(root.join("src/README.md"), original).unwrap();
    let args = ["create", "manual", "--from", "src", "--title", "도움말"];
    run(root, &args, "", false);
    assert!(!root.join("manual").exists());
    fs::write(root.join("src/start.md"), "# 시작\n\n[Home](README.md)").unwrap();
    run(root, &args, "", true);
    let result = run(
        root,
        &["create", "--wizard"],
        "import\nsrc/README.md\ncopy\n도움말\nko\n예\n",
        true,
    );
    assert!(result.contains("가져온 문서 2개"));
    assert_eq!(read(root, "src/README.md"), original);
    assert_eq!(
        read(root, "manual/docs/index.md"),
        read(root, "copy/docs/index.md")
    );
    assert!(read(root, "copy/docs/start.md").contains("[Home](index.md)"));
}
#[test]
fn every_starter_builds_offline_with_only_its_own_controls() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (name, axes) in [
        ("plain", &[][..]),
        ("desktop", &["os", "cpu"]),
        ("web", &["audience"]),
        ("game", &["audience"]),
        ("sdk", &["example"]),
        ("interactive", &[]),
    ] {
        let title = format!("작업 공간: {name} #1");
        run(
            root,
            &[
                "create",
                name,
                "--template",
                name,
                "--title",
                &title,
                "--locale",
                "ko",
            ],
            "",
            true,
        );
        let path = root.join(name);
        assert_eq!(
            fs::read_dir(&path).unwrap().count(),
            if name == "interactive" { 4 } else { 3 }
        );
        assert_eq!(read(&path, ".gitignore"), "/dist/\n");
        let cfg = settings(&path);
        assert_eq!(cfg["title"], title);
        assert_eq!(cfg["axes"].as_object().map_or(0, |a| a.len()), axes.len());
        run(root, &["check", name], "", true);
        run(
            root,
            &["build", name, "--out", "help", "--target", "help"],
            "",
            true,
        );
        let html = read(&path, "help/index.html");
        assert!(!html.contains("class=\"kd-pop kd-switch\""));
        for axis in axes {
            assert!(
                html.contains(&format!("data-control=\"{axis}\"")),
                "{name} {axis}"
            );
        }
        if name == "web" {
            assert!(html.contains("href=\"roles/index.html\""))
        }
        if name == "sdk" {
            assert!(html.contains("tasks.py"))
        }
        if name == "interactive" {
            assert!(path.join("components/frame-inspector.yml").is_file());
            assert!(html.contains("data-tora-panel="));
            assert_eq!(html.matches("data-check=\"component\"").count(), 2);
        }
    }
}

#[test]
fn project_files_alone_are_enough_to_check_and_rebuild_a_site() {
    let original = tempfile::tempdir().unwrap();
    let clean = tempfile::tempdir().unwrap();
    let root = clean.path();
    let dir = "manual/우리 위키";
    let project = root.join(dir);
    run(original.path(), &["create", ".", "--yes"], "", true);
    fs::create_dir_all(project.join("docs")).unwrap();
    for file in ["tora.yml", "docs/index.md"] {
        fs::copy(original.path().join(file), project.join(file)).unwrap();
    }
    let config = read(&project, "tora.yml");
    let source = "# Manual\n\n[Details](details.md)";
    fs::write(project.join("docs/index.md"), source).unwrap();
    fs::write(project.join("docs/details.md"), "# Details").unwrap();
    let url = "https://docs.example.org/wiki";
    run(root, &["check", dir, "--url", url], "", true);
    assert_eq!(fs::read_dir(&project).unwrap().count(), 2);

    let build = ["build", dir, "--url", url, "--out", "public"];
    run(root, &build, "", true);
    let home = read(&project, "public/index.html");
    assert!(home.contains("https://docs.example.org/wiki/"));
    assert!(read(&project, "public/sitemap.xml").contains("https://docs.example.org/wiki/details/"));
    assert!(project.join("public/details/index.html").is_file());
    assert_eq!(read(&project, "docs/index.md"), source);

    fs::remove_file(project.join("docs/details.md")).unwrap();
    run(root, &["check", dir], "", false);
    run(root, &build, "", false);
    assert_eq!(read(&project, "public/index.html"), home);
    assert!(project.join("public/details/index.html").is_file());
    fs::write(project.join("docs/index.md"), "# Revised").unwrap();
    run(root, &build, "", true);
    assert!(read(&project, "public/index.html").contains("Revised"));
    assert!(!project.join("public/details").exists());
    assert!(!project.join("dist").exists());
    assert_eq!(read(&project, "tora.yml"), config);
}

#[test]
fn public_url_is_validated_and_only_applies_to_web_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run(root, &["create", ".", "--yes"], "", true);
    for cmd in ["check", "build"] {
        run(
            root,
            &[cmd, "--url", "https://example.org/wiki/?x=1"],
            "",
            false,
        );
        run(
            root,
            &[
                cmd,
                "--url",
                "https://example.org/wiki/",
                "--target",
                "help",
            ],
            "",
            false,
        );
    }
    assert!(!root.join("dist").exists());
}
