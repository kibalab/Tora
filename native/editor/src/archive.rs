use super::{folders, join, normalized, Value};
use std::collections::BTreeSet;
use tora_core::{
    inspect_markdown, metadata, snippet_language, snippet_path, snippet_paths, Result, Source,
};

/// Individual project-relative dependencies that live outside the standard
/// source trees. Exporting a whole snippet root could copy unrelated code.
pub fn archive_dependencies(
    src: &dyn Source,
    project: &str,
    c: &Value,
) -> Result<BTreeSet<String>> {
    let mut files = BTreeSet::new();
    if let Some(logo) = c["logo"].as_str().filter(|s| *s != "tora") {
        let path = join(project, logo);
        if src.exists(&path) {
            // Check for links and directories before passing a path to an archive writer.
            src.checksum(&path)?;
            files.insert(logo.to_owned());
        }
    }
    if c["snippetRoots"].as_object().is_none_or(|m| m.is_empty()) {
        return Ok(files);
    }
    for folder in folders(c) {
        for path in src.documents(&join(project, &folder))? {
            let raw = normalized(&src.text(&path)?);
            if !raw.contains(":::snippet") {
                continue;
            }
            let (_, _, body) = metadata(&raw, &path)?;
            let info = inspect_markdown(body, 0)?;
            let code = info["code"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .collect::<BTreeSet<_>>();
            for (i, line) in body.lines().enumerate() {
                let Some(args) = line
                    .strip_prefix(":::snippet")
                    .filter(|rest| rest.starts_with([' ', '\t']))
                else {
                    continue;
                };
                if code.contains(&(i as u64)) {
                    continue;
                }
                let Ok(paths) = snippet_paths(args.trim()) else {
                    continue;
                };
                for input in paths {
                    if !input.starts_with('@') || input.starts_with("@shared/") {
                        continue;
                    }
                    let Ok(file) = snippet_path(input, &folder, &path, "", c) else {
                        continue;
                    };
                    if files.contains(&file) || snippet_language(&file, &c["languages"]).is_none() {
                        continue;
                    }
                    let full = join(project, &file);
                    if src.exists(&full) {
                        // Match the compiler's bounded source and reject non-file paths.
                        src.read_limit(&full, 512 * 1024)?;
                        files.insert(file);
                    }
                }
            }
        }
    }
    Ok(files)
}
