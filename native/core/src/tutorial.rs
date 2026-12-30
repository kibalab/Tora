use crate::*;
use std::{collections::BTreeMap, fmt::Write};

fn fields(v: &V, allowed: &str) -> Result<()> {
    let map = v.as_object().ok_or("expected object")?;
    for key in map.keys() {
        if !allowed.split_whitespace().any(|x| x == key) {
            return Err(format!("{key} unknown field"));
        }
    }
    Ok(())
}
pub fn render(config: &V, lang: &str) -> Result<String> {
    if config.is_null() {
        return Ok(String::new());
    }
    fields(config, "title steps")?;
    if s(&config["title"]).trim().is_empty() {
        return Err("title expected title".into());
    }
    let steps = array(&config["steps"]);
    if steps.is_empty() {
        return Err("steps expected non-empty list".into());
    }
    let mut titles = BTreeMap::new();
    let mark = tr(lang, "직접 완료 표시", "Mark complete", "完了にする");
    let help = tr(
        lang,
        "예상대로 되지 않나요?",
        "Need help?",
        "うまくいかないときは",
    );
    let mut rows = String::new();
    let mut host = false;
    for (i, step) in steps.iter().enumerate() {
        fields(
            step,
            if step.get("target").is_some(){"id title revision requires expected help check target initial highlight hint feedback"}else{"id title revision requires expected help check field example"},
        )
        .map_err(|e| format!("steps[{i}].{e}"))?;
        let id = s(&step["id"]);
        if !safe_part(id, false) || titles.contains_key(id) {
            return Err(format!("steps[{i}].id invalid or duplicate id"));
        }
        let rev = step["revision"]
            .as_u64()
            .filter(|v| (1..=9007199254740991).contains(v))
            .ok_or_else(|| format!("steps[{i}].revision expected positive integer"))?;
        for field in ["title", "expected", "help"] {
            if s(&step[field]).trim().is_empty() {
                return Err(format!("steps[{i}].{field} expected text"));
            }
        }
        let mut names = vec![];
        let mut deps = vec![];
        if let Some(list) = step.get("requires") {
            for key in list
                .as_array()
                .ok_or("requires expected unique earlier step IDs")?
            {
                let key = s(key);
                if names.contains(&key) || !titles.contains_key(key) {
                    return Err(format!(
                        "steps[{i}].requires expected unique earlier step IDs"
                    ));
                }
                names.push(key);
                deps.push(format!(r##"<a href="#kd-step-{key}">{}</a>"##, titles[key]));
            }
        }
        let check = if step.get("target").is_some() {
            "component"
        } else {
            step.get("check").map_or("manual", s)
        };
        if !matches!(check, "manual" | "host")
            && !(check == "component" && step.get("target").is_some())
        {
            return Err(format!("steps[{i}].check invalid check"));
        }
        host |= check == "host";
        let title = esc(s(&step["title"]));
        titles.insert(id, title.clone());
        write!(rows,r##"<li id="kd-step-{id}" data-step="{id}" data-revision="{rev}" data-requires="{}" data-check="{check}">
      <h3><a href="#kd-step-{id}">{}. {title}</a></h3>"##,names.join(" "),i+1).unwrap();
        if !deps.is_empty() {
            write!(
                rows,
                r#"<p class="kt-deps">{} · {}</p>"#,
                tr(lang, "먼저 할 일", "First", "前提となる手順"),
                deps.join(", ")
            )
            .unwrap()
        }
        if step.get("field").is_some() || step.get("example").is_some() {
            let field = s(&step["field"]);
            let name = match field {
                "projectName" => tr(lang, "프로젝트", "Project", "プロジェクト"),
                "appVersion" => tr(lang, "앱 버전", "App version", "アプリのバージョン"),
                "platform" => tr(lang, "플랫폼", "Platform", "プラットフォーム"),
                _ => return Err(format!("steps[{i}].field unsupported host field")),
            };
            let example = esc(s(&step["example"]));
            if example.trim().is_empty() {
                return Err(format!("steps[{i}].example expected public example"));
            }
            host = true;
            write!(
                rows,
                r#"<p class="kt-example">{name} · <bdi data-field="{field}">{example}</bdi></p>"#
            )
            .unwrap();
        }
        write!(
            rows,
            r#"<p>{}</p>
      <details><summary>{help}</summary><p>{}</p></details>
      <div class="kt-step" hidden>
        <label><input type="checkbox" aria-label="{title} · {mark}">{mark}</label>
        <span data-status></span>
      </div>
    </li>"#,
            esc(s(&step["expected"])),
            esc(s(&step["help"]))
        )
        .unwrap();
    }
    let status = if host {
        format!(
            r#"<div class="kt-host"><span>{}</span><button type="button" hidden>{}</button></div>"#,
            tr(
                lang,
                "앱에서 상태를 받기 전에는 공개 예시를 표시합니다.",
                "Public examples are shown until the app provides context.",
                "アプリから情報が届くまで公開サンプルを表示します。"
            ),
            tr(
                lang,
                "앱 정보 지우기",
                "Clear app data",
                "アプリの情報をクリア"
            )
        )
    } else {
        String::new()
    };
    let reset = if steps.iter().any(|step| step.get("target").is_none()) {
        format!(
            r#"<button type="button">{}</button>"#,
            tr(lang, "진행 초기화", "Reset progress", "進捗をリセット")
        )
    } else {
        String::new()
    };
    Ok(format!(
        r#"<section id="kd-tutorial" aria-labelledby="kd-tutorial-title">
    <h2 id="kd-tutorial-title">{}</h2>
    {status}
    <div class="kt-progress" hidden>
      <progress max="{}" value="0" aria-label="{}"></progress>
      <output aria-live="polite"></output>
      {reset}
    </div>
    <ol>{rows}</ol>
  </section>"#,
        esc(s(&config["title"])),
        steps.len(),
        tr(lang, "단계 진행률", "Tutorial progress", "手順の進捗")
    ))
}
