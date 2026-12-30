use super::{Files, Result};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn command(name: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(name)
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().into())
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn listed(dir: &Path) -> Result<Vec<String>> {
    let mut names = vec![];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            names.push(entry.file_name().to_string_lossy().to_string())
        }
    }
    names.sort();
    Ok(names)
}
fn notice(dir: &Path, name: &str) -> Result<String> {
    Ok(format!(
        "--- {name} ---\n{}",
        String::from_utf8_lossy(&fs::read(dir.join(name))?).trim()
    ))
}
// Some crates only publish notices in their upstream repositories. These
// supplemental texts are pinned to reviewed revisions, as in the prior release.
fn supplemental(info: &Value, dir: &Path) -> Result<String> {
    let records: Vec<Value> = serde_json::from_str(include_str!("../../downloads/licenses.json"))?;
    let name = s(&info["name"]);
    let version = s(&info["version"]);
    let license = s(&info["license"]);
    let item = records
        .iter()
        .find(|entry| {
            entry["packages"]
                .as_array()
                .unwrap()
                .contains(&info["name"])
                && (entry["version"].is_null() || entry["version"] == version)
                && license.contains(s(&entry["license"]))
        })
        .ok_or_else(|| format!("Missing upstream notice for {name} {version} ({license})"))?;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("downloads");
    if !item["revision"].is_null() {
        let vcs: Value = serde_json::from_slice(&fs::read(dir.join(".cargo_vcs_info.json"))?)?;
        if vcs["git"]["sha1"] != item["revision"] || vcs["git"]["dirty"] == true {
            return Err(format!("Review updated license for {name}").into());
        }
    } else if item["version"] != version {
        return Err(format!("Review updated license for {name}").into());
    }
    let origin = item["url"].as_str().map_or_else(
        || {
            format!(
                "https://github.com/{}/blob/{}/{}",
                s(&item["origin"]),
                s(&item["revision"]),
                item["original"].as_str().unwrap_or("LICENSE")
            )
        },
        String::from,
    );
    let mut lines = vec![origin];
    if let Some(text) = item["credit"].as_str() {
        lines.push(text.into())
    }
    if name == "match_token" {
        lines.push(fs::read_to_string(folder.join("html5ever.COPYRIGHT"))?)
    }
    lines.push(fs::read_to_string(folder.join(s(&item["file"])))?);
    Ok(lines.join("\n"))
}
fn describe(info: &Value) -> Result<String> {
    let name = s(&info["name"]);
    let ver = s(&info["version"]);
    let license = s(&info["license"]);
    let dir = Path::new(s(&info["manifest_path"]))
        .parent()
        .ok_or("manifest path")?;
    let mut blocks = vec![format!(
        "{name} {ver}\n{license}\nhttps://crates.io/crates/{name}/{ver}"
    )];
    if license == "MPL-2.0" {
        blocks.push(format!(
            "Source code: https://crates.io/api/v1/crates/{name}/{ver}/download"
        ))
    }
    blocks.push(String::new());
    let first = blocks.len();
    for file in listed(dir)? {
        if matches!(
            file.to_ascii_lowercase().split(['.', '_', '-']).next(),
            Some("license" | "licence" | "copyright" | "notice" | "copying" | "unlicense")
        ) {
            blocks.push(notice(dir, &file)?)
        }
    }
    if dir.join("LICENSES").is_dir() {
        for file in listed(&dir.join("LICENSES"))? {
            if file.ends_with(".txt") {
                blocks.push(notice(dir, &format!("LICENSES/{file}"))?)
            }
        }
    }
    if blocks.len() == first {
        blocks.push(supplemental(info, dir)?)
    }
    if name == "epaint_default_fonts" {
        blocks.push(notice(dir, "fonts/Hack-Regular.txt")?);
        blocks.push(notice(dir, "fonts/emoji-icon-font-mit-license.txt")?);
        blocks
            .push("NotoEmoji-Regular.ttf\nCopyright 2013 Google Inc. All Rights Reserved.".into());
        blocks.push(notice(dir, "fonts/OFL.txt")?);
        blocks.push("Ubuntu-Light.ttf\nCopyright 2011 Canonical Ltd. Licensed under the Ubuntu Font Licence 1.0".into());
        blocks.push(notice(dir, "fonts/UFL.txt")?);
    }
    if name == "two-face" {
        let data = two_face::acknowledgement::listing();
        blocks.push(two_face::acknowledgement::url().into());
        for rule in data.for_syntaxes() {
            blocks.push(format!(
                "--- {} ---\n{}",
                rule.rel_path.display(),
                rule.text.trim()
            ));
        }
    }
    Ok(blocks.join("\n"))
}
/// Enumerate non-test dependencies of only the named targets. Include the
/// Rust distribution notices as well as graphics, font and compiler libraries.
pub fn notices(targets: &[(&str, &str)]) -> Result<Files> {
    let mut used = BTreeMap::new();
    for &(name, platform) in targets {
        let data: Value = serde_json::from_str(&command(
            "cargo",
            &[
                "metadata",
                "--format-version",
                "1",
                "--locked",
                "--filter-platform",
                platform,
            ],
        )?)?;
        // Workspace-wide metadata can enable optional features from a different
        // binary (e.g. wgpu for a glow-only Reader). Let Cargo resolve each
        // actual target and include its build and proc-macro dependencies too.
        let tree = command(
            "cargo",
            &[
                "tree",
                "--locked",
                "-p",
                name,
                "--target",
                platform,
                "--edges",
                "normal,build",
                "--prefix",
                "none",
                "--format",
                "{p}",
            ],
        )?;
        let mut required = HashSet::new();
        for line in tree.lines() {
            let mut parts = line.split_whitespace();
            let package = parts.next().ok_or("Missing dependency name")?;
            let version = parts
                .next()
                .and_then(|s| s.strip_prefix('v'))
                .ok_or_else(|| format!("Unexpected cargo tree entry {line}"))?;
            required.insert(format!("{package}@{version}"));
        }
        let packages = data["packages"]
            .as_array()
            .ok_or("Missing cargo packages")?;
        for pkg in packages {
            let key = format!("{}@{}", s(&pkg["name"]), s(&pkg["version"]));
            if !required.remove(&key) || pkg["source"].is_null() {
                continue;
            }
            used.entry(key).or_insert_with(|| pkg.clone());
        }
        if !required.is_empty() {
            return Err(format!("Missing metadata for {required:?}").into());
        }
    }
    let mut missing = vec![];
    let mut text = vec![];
    for pkg in used.values() {
        match describe(pkg) {
            Ok(value) => text.push(value),
            Err(e) => missing.push(e.to_string()),
        }
    }
    if !missing.is_empty() {
        return Err(missing.join("\n").into());
    }
    let rust = PathBuf::from(command("rustc", &["--print", "sysroot"])?).join("share/doc/rust");
    let mut files = Files::new();
    files.insert(
        "LICENSE.txt".into(),
        include_bytes!("../../../LICENSE").to_vec(),
    );
    files.insert(
        "NOTICE.md".into(),
        include_bytes!("../../../NOTICE.md").to_vec(),
    );
    files.insert(
        "LICENSES/Rust.txt".into(),
        text.join(&format!("\n\n{}\n\n", "=".repeat(80)))
            .into_bytes(),
    );
    files.insert(
        "LICENSES/COPYRIGHT-library.html".into(),
        fs::read(rust.join("COPYRIGHT-library.html"))?,
    );
    for file in listed(&rust.join("licenses"))? {
        if file.ends_with(".txt") {
            files.insert(
                format!("LICENSES/licenses/{file}"),
                fs::read(rust.join("licenses").join(file))?,
            );
        }
    }
    Ok(files)
}
