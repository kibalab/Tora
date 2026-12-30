//! Deterministic VSIX. The extension manifest belongs to VS Code and is
//! generated from manifest.json and the shared release version.
use serde_json::Value;
use std::{
    env, fs,
    io::{Cursor, Write},
    path::Path,
};
use tora_pack::{Files, Result};
use zip::{write::SimpleFileOptions, ZipWriter};

const TYPES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="vsixmanifest" ContentType="text/xml"/>
  <Default Extension="json" ContentType="application/json"/>
  <Default Extension="md" ContentType="text/markdown"/>
  <Default Extension="png" ContentType="image/png"/>
  <Default Extension="cjs" ContentType="application/javascript"/>
  <Default Extension="wasm" ContentType="application/wasm"/>
  <Default Extension="html" ContentType="text/html"/>
  <Default Extension="txt" ContentType="text/plain"/>
</Types>"#;

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}
fn manifest(p: &Value) -> String {
    let value = |key: &str| xml(p[key].as_str().unwrap());
    let array = |key: &str| {
        xml(&p[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap())
            .collect::<Vec<_>>()
            .join(","))
    };
    let icon = value("icon");
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="ko-KR" Id="{}" Version="{}" Publisher="{}"/>
    <DisplayName>{}</DisplayName>
    <Icon>extension/{icon}</Icon>
    <Description xml:space="preserve">{}</Description>
    <Tags>{}</Tags>
    <Categories>{}</Categories>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="{}"/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace"/>
      <Property Id="Microsoft.VisualStudio.Code.ExecutesCode" Value="true"/>
    </Properties>
  </Metadata>
  <Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE.txt" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Icons.Default" Path="extension/{icon}" Addressable="true"/>
  </Assets>
</PackageManifest>"#,
        value("name"),
        value("version"),
        value("publisher"),
        value("displayName"),
        value("description"),
        array("keywords"),
        array("categories"),
        xml(p["engines"]["vscode"].as_str().unwrap())
    )
}

fn package(assets: &Path, wasm: &[u8], notices: &Files) -> Result<Vec<u8>> {
    if !wasm.starts_with(b"\0asm\x01\0\0\0") {
        return Err("Expected compiled tora_vscode.wasm".into());
    }
    let mut config: Value = serde_json::from_slice(&fs::read(assets.join("manifest.json"))?)?;
    config["version"] = Value::String(env!("CARGO_PKG_VERSION").into());
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::from_date_and_time(2020, 1, 1, 0, 0, 0).unwrap());
    let mut add = |name: &str, data: &[u8]| -> Result<()> {
        zip.start_file(name, options)?;
        zip.write_all(data)?;
        Ok(())
    };
    add("[Content_Types].xml", TYPES.as_bytes())?;
    add("extension.vsixmanifest", manifest(&config).as_bytes())?;
    add(
        "extension/package.json",
        &serde_json::to_vec_pretty(&config)?,
    )?;
    add("extension/tora_vscode.wasm", wasm)?;
    for name in [
        "README.md",
        "tora-icon.png",
        "tora-wordmark.png",
        "extension.cjs",
    ] {
        add(&format!("extension/{name}"), &fs::read(assets.join(name))?)?;
    }
    for (name, bytes) in notices {
        let path = if name == "LICENSES/Rust.txt" {
            "ThirdPartyNotices.txt"
        } else {
            name
        };
        add(&format!("extension/{path}"), bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut args = env::args_os().skip(1);
    let out = args
        .next()
        .map(Into::into)
        .unwrap_or_else(|| root.join("test-results/vscode"));
    let binary = args.next().map(Into::into).unwrap_or_else(|| {
        root.join("native/target/wasm32-unknown-unknown/release/tora_vscode.wasm")
    });
    if args.next().is_some() {
        return Err("usage: package-vsix [output folder] [tora_vscode.wasm]".into());
    }
    let notices = tora_pack::notices(&[("tora-vscode", "wasm32-unknown-unknown")])?;
    let bytes = package(&root.join("editors/vscode"), &fs::read(binary)?, &notices)?;
    fs::create_dir_all(&out)?;
    let file = out.join(format!("tora-{}.vsix", env!("CARGO_PKG_VERSION")));
    fs::write(&file, bytes)?;
    println!("{}", file.display());
    Ok(())
}

#[test]
fn vsix_structure_and_reproducibility() -> Result<()> {
    use std::io::Read;
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editors/vscode");
    let tests = Files::from([
        ("LICENSES/Rust.txt".into(), b"License notices".to_vec()),
        (
            "LICENSE.txt".into(),
            include_bytes!("../../../LICENSE").to_vec(),
        ),
    ]);
    let wasm = b"\0asm\x01\0\0\0";
    let first = package(&assets, wasm, &tests)?;
    assert_eq!(first, package(&assets, wasm, &tests)?);
    let mut zip = zip::ZipArchive::new(Cursor::new(first))?;
    let config: Value = serde_json::from_reader(zip.by_name("extension/package.json")?)?;
    assert_eq!(config["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(config["publisher"], "kibalab");
    assert_eq!(config["license"], "MIT");
    assert!(zip.by_name("extension/LICENSE.txt")?.size() > 0);
    assert_eq!(config["name"], "tora");
    assert_eq!(config["main"], "./extension.cjs");
    assert_eq!(
        config["capabilities"]["untrustedWorkspaces"]["supported"],
        false
    );
    assert_eq!(
        config["contributes"]["commands"].as_array().unwrap().len(),
        3
    );
    for name in [
        "extension/tora_vscode.wasm",
        "extension/ThirdPartyNotices.txt",
        "extension/tora-icon.png",
        "extension/tora-wordmark.png",
        "extension/README.md",
        "extension.vsixmanifest",
        "[Content_Types].xml",
    ] {
        assert!(zip.by_name(name)?.size() > 0)
    }
    let mut entry = String::new();
    zip.by_name("extension/extension.cjs")?
        .read_to_string(&mut entry)?;
    assert!(entry.contains("require('vscode')") && entry.contains("exports.activate"));
    assert_eq!(entry.matches("require(").count(), 1);
    Ok(())
}
