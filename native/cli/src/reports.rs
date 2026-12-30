use super::{Args, Path, Result};
use serde_json::{json, Value};

pub(super) fn run(root: &Path, args: &Args, compare: bool) -> Result<()> {
    let allowed = |name: &str| {
        matches!(name, "edition" | "mdx" | "json")
            || compare && matches!(name, "from" | "locale")
            || !compare && name == "check"
    };
    if args.options.keys().chain(&args.flags).any(|k| !allowed(k)) {
        return Err("Unsupported report option. See tora --help".into());
    }
    if compare && args.get("from").is_none() {
        return Err("compare requires --from EDITION".into());
    }
    let query = json!({
        "action":"translations","edition":args.get("edition"),
        "from":args.get("from"),"locale":args.get("locale"),
        "changes":compare
    });
    let report =
        tora_editor_core::request(root, &root.join("dist"), args.flag("mdx"), &query, &|_| {
            Ok(())
        })?;
    if args.flag("json") {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        println!(
            "Tora · {} · {}",
            text(&report["edition"]),
            if compare {
                format!("changes from {}", text(&report["from"]))
            } else {
                format!("{} translations pending", report["pending"])
            }
        );
        for row in report["rows"].as_array().into_iter().flatten() {
            print!("{}", text(&row["id"]));
            for cell in row["cells"].as_array().into_iter().flatten() {
                print!("\t{} {}", text(&cell["label"]), text(&cell["status"]));
                if cell["issues"].as_array().is_some_and(|v| !v.is_empty()) {
                    print!(
                        " ({})",
                        cell["issues"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(text)
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
            }
            println!();
            for change in row["changes"].as_array().into_iter().flatten() {
                for (key, prefix) in [("before", "-"), ("after", "+")] {
                    for line in text(&change[key]).lines() {
                        println!("{prefix} {line}");
                    }
                }
            }
        }
    }
    if args.flag("check") && report["pending"] != 0 {
        return Err("Translation review required".into());
    }
    Ok(())
}
