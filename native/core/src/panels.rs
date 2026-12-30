//! Keep source locations intact. Replace directive lines with a fenced slot
//! before Markdown parsing, then match by source line, never by HTML strings.
use super::*;
use components::Context;
use std::collections::{BTreeMap, HashSet};
use tora_markdown::PreparedBlock;

#[derive(Default)]
pub(crate) struct Prepared {
    pub text: String,
    pub slots: BTreeMap<usize, PreparedBlock>,
    pub diagrams: bool,
}

fn panel(model: &V) -> PreparedBlock {
    let title = s(&model["title"]);
    let description = s(&model["description"]);
    let mut text = format!("{title} {description}");
    let mut fallback = String::new();
    for key in keys(&model["fields"]) {
        let f = &model["fields"][key];
        text.push(' ');
        text.push_str(s(&f["label"]));
        let value = f["value"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| f["value"].to_string());
        fallback += &format!("<dt>{}</dt><dd>{}</dd>", esc(s(&f["label"])), esc(&value));
    }
    let description = if description.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="tc-description">{}</div>"#, esc(description))
    };
    let html = format!(
        r#"<section class="tc-panel" data-tora-panel="{}" aria-label="{}">{description}<dl>{fallback}</dl></section>"#,
        esc(&model.to_string()),
        esc(title),
    );
    PreparedBlock { html, text }
}

pub(crate) fn prepare(
    ctx: &Context<'_>,
    models: &V,
    body: &str,
    offset: usize,
    front: &mut V,
) -> Result<Prepared> {
    let mut output = Prepared::default();
    let file = ctx.file;
    components::prepare_tutorial(front, ctx.locale)
        .map_err(|e| format!("{file}: tutorial: {e}"))?;
    for key in ["sidebar", "toc"] {
        if front.get(key).is_some_and(|v| !v.is_boolean()) {
            return Err(format!("{file}: {key} expected a boolean"));
        }
    }
    let steps = array(&front["tutorial"]["steps"]);
    if !body.contains(":::") && !steps.iter().any(|v| v.get("target").is_some()) {
        output.text = body.to_owned();
        return Ok(output);
    }
    let mut lines = body.split('\n').collect::<Vec<_>>();
    let mut cursor = 0;
    let mut fence: Option<(char, usize)> = None;
    let mut targets = HashSet::new();
    let mut bytes = 0;
    while cursor < lines.len() {
        let i = cursor;
        cursor += 1;
        let line = lines[i].trim_end();
        let trimmed = line.trim_start_matches(' ');
        if let Some((ch, n)) = fence {
            if line.len() - trimmed.len() <= 3
                && trimmed.len() >= n
                && trimmed.chars().all(|x| x == ch)
            {
                fence = None
            }
            continue;
        }
        if let Some(ch @ ('`' | '~')) = trimmed.chars().next() {
            let width = trimmed.len() - trimmed.trim_start_matches(ch).len();
            if width >= 3 && line.len() - trimmed.len() <= 3 {
                fence = Some((ch, width));
                continue;
            }
        }
        let Some(cmd) = line.strip_prefix(":::") else {
            continue;
        };
        if cmd.is_empty() || cmd.starts_with("choice ") || cmd == "directory" {
            continue;
        }
        let (name, args) = cmd.split_once(char::is_whitespace).unwrap_or((cmd, ""));
        let at = offset + i + 1;
        let fail = |e: &str| format!("{file}:{at} :::{name} — {e}");
        if name == "diagram" {
            let path = ctx.data_path(args.trim()).map_err(|e| fail(&e))?;
            if !path.ends_with(".mmd") {
                return Err(fail("expected a .mmd file"));
            }
            let contents = extensions::bounded(ctx.src, &path).map_err(|e| fail(&e))?;
            if contents.lines().any(|l| l.trim_start().starts_with("~~~")) {
                return Err(fail("unexpected directive in diagram"));
            }
            let html = tora_markdown::render_diagram(&contents, "", ctx.locale, at);
            output.diagrams = true;
            output.slots.insert(
                at - 1,
                PreparedBlock {
                    html: format!("<section>{html}</section>"),
                    text: contents,
                },
            );
            lines[i] = "<!--tora-shared-diagram-->";
            continue;
        }
        if !safe_part(name, false)
            || matches!(
                name,
                "choice"
                    | "commands"
                    | "artifacts"
                    | "install"
                    | "openapi"
                    | "settings"
                    | "snippet"
            )
        {
            continue;
        }
        if !args.is_empty() {
            return Err(fail("place block settings on the following lines"));
        }
        let manifest = models
            .get(name)
            .ok_or_else(|| fail("unregistered block, check components in tora.yml"))?;
        let end = (cursor..lines.len())
            .find(|k| lines[*k].trim_end() == ":::")
            .ok_or_else(|| fail("missing closing :::"))?;
        let raw = lines[cursor..end].join("\n");
        if raw.len() > 128 * 1024 {
            return Err(fail("block exceeds 128 KiB"));
        }
        let props = if raw.trim().is_empty() {
            json!({})
        } else {
            yaml(&raw, file).map_err(|e| fail(&e))?
        };
        let model = ctx
            .panel(name, &props, manifest, steps)
            .map_err(|e| fail(&e))?;
        if !targets.insert(s(&model["target"]).to_owned()) {
            return Err(fail("duplicate target, assign a unique target per block"));
        }
        let slot = panel(&model);
        bytes += slot.html.len();
        if output.slots.len() >= 128 || bytes > 4 * 1024 * 1024 {
            return Err(fail(
                "too many blocks or too much component data on one page",
            ));
        }
        output.slots.insert(at - 1, slot);
        lines[i] = "~~~tora-panel";
        lines[cursor..end].fill("");
        lines[end] = "~~~";
        cursor = end + 1;
    }
    for step in steps {
        if let Some(target) = step["target"].as_str() {
            if !targets.contains(target) {
                return Err(format!(
                    "{file}: tutorial.{}: missing target {target}",
                    s(&step["id"])
                ));
            }
        }
    }
    output.text = lines.join("\n");
    Ok(output)
}
