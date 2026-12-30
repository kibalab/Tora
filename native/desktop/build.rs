// Reuse web SVG paths verbatim. No JS interpreter or network fetch in the UI.
fn icons() {
    let mut paths = std::collections::BTreeMap::new();
    for (file, marker, prefix) in [
        ("../../web/editor.js", "const icons = {", ""),
        ("../../web/studio.js", "Object.assign(icons, {", ""),
    ] {
        println!("cargo:rerun-if-changed={file}");
        let text = std::fs::read_to_string(file).expect("web icon definitions");
        let block = text
            .split_once(marker)
            .expect("SVG path block")
            .1
            .split_once('}')
            .unwrap()
            .0;
        for entry in block.split("',") {
            if entry.trim().is_empty() {
                continue;
            }
            let (name, path) = entry.split_once(':').expect("named path");
            let path = path.trim().trim_matches('\'');
            assert!(
                path.starts_with(['M', 'm'])
                    && path
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b". +-,".contains(&b))
            );
            paths.insert(format!("{prefix}{}", name.trim()), path.to_string());
        }
    }
    println!("cargo:rerun-if-changed=../../web/symbols.txt");
    for line in include_str!("../../web/symbols.txt").lines() {
        let (id, path) = line.split_once(' ').expect("Tora symbol");
        paths.insert(format!("kd-{id}"), path.to_owned());
    }
    let mut out = String::from("fn path_for(name:&str)->&'static str { match name {\n");
    for (name, path) in paths {
        out.push_str(&format!("{name:?} => {path:?},\n"))
    }
    out.push_str("_=> \"\", } }");
    std::fs::write(
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("icons.rs"),
        out,
    )
    .unwrap();
}
fn main() {
    icons();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=icons/icon.ico");
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("icons/icon.ico")
            .set("ProductName", "Tora");
        resource.set("FileDescription", "Tora");
        // Both binaries use the same product icon and resource.
        resource.compile().expect("Windows resources");
    }
}
