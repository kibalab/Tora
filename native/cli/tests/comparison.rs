//! Compare the actual CLI responses with the editor's approval records.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn run(dir: &Path, args: &[&str], success: bool) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tora"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .args(args)
        .arg("--json")
        .current_dir(dir)
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        success,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn approvals_control_the_check_exit_status_and_edition_comparison_uses_the_requested_locale() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    fs::write(
        root.join("tora.yml"),
        "locale: en\nlocales: {en: {label: English}, ko: {label: Korean}}\nedition: v2\neditions: {v1: {label: First}, v2: {label: Second}}\n",
    )
    .unwrap();
    for folder in ["docs", "translations/ko", "editions/v1/translations/ko"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    fs::write(root.join("docs/index.md"), "# English\n\nMax 8").unwrap();
    fs::write(
        root.join("editions/v1/translations/ko/index.md"),
        "# 안내\n\n최대 16",
    )
    .unwrap();
    let check = ["translations", "--check", "--edition", "v2"];
    let missing = run(root, &check, false);
    assert_eq!(missing["rows"][0]["cells"][1]["status"], "missing");
    fs::write(root.join("translations/ko/index.md"), "# 안내\n\n최대 8").unwrap();
    let review = run(root, &check, false);
    let token = &review["rows"][0]["cells"][1]["token"];
    let query = json!({"action":"review","id":"index","lang":"ko","token":token});
    tora_editor_core::request(root, &root.join("dist"), false, &query, &|_| Ok(())).unwrap();
    assert_eq!(run(root, &check, true)["pending"], 0);
    fs::write(root.join("docs/index.md"), "# English\n\nMax 10").unwrap();
    assert_eq!(
        run(root, &check, false)["rows"][0]["cells"][1]["status"],
        "stale"
    );
    let report = run(
        root,
        &[
            "compare",
            "--from",
            "v1",
            "--edition",
            "v2",
            "--locale",
            "ko",
        ],
        true,
    );
    assert_eq!(report["rows"][0]["status"], "changed");
    assert_eq!(
        report["rows"][0]["changes"],
        json!([{"before":"최대 16","after":"최대 8","beforeLine":3,"afterLine":3}])
    );
}
