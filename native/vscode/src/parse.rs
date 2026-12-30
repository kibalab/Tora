use super::*;
use std::collections::HashSet;

fn yaml(text: &str, issues: &mut Vec<V>, offset: usize) -> V {
    match tora_core::yaml(text, "buffer") {
        Ok(data) if data.is_object() => return data,
        Ok(_) => {
            issues.push(json!({"line":offset,"message":"키와 값으로 구성된 YAML이 필요합니다."}))
        }
        Err(msg) => {
            let (line, error) = msg
                .strip_prefix("buffer:")
                .and_then(|m| m.split_once(' '))
                .unwrap_or(("1", &msg));
            let last = text.lines().count().saturating_sub(1);
            let line = offset
                + line
                    .parse::<usize>()
                    .unwrap_or(1)
                    .saturating_sub(1)
                    .min(last);
            issues.push(json!({"line":line,"message":error.lines().next().unwrap_or(error)}))
        }
    }
    json!({})
}

pub fn axes(text: &str) -> V {
    let mut issues = vec![];
    let data = yaml(text, &mut issues, 0);
    let mut result = json!({});
    for (key, axis) in map(&data["axes"]) {
        if !safe_part(key, false) {
            continue;
        }
        let mut opts = json!({});
        for (name, option) in map(&axis["options"]) {
            if safe_part(name, false) {
                opts[name] = json!(option["label"].as_str().unwrap_or(name))
            }
        }
        result[key] = json!({"label":axis["label"].as_str().unwrap_or(key),"options":opts});
    }
    json!({"axes":result,"issues":issues,"languages":data["languages"],"snippetRoots":data["snippetRoots"],"components":data["components"]})
}

pub fn page(file: &str, text: &str, axes: &V, components: &V) -> V {
    let clean = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let lines: Vec<_> = clean.split('\n').collect();
    let mut offset = 0;
    let mut issues = vec![];
    let mut header = json!({});
    if lines.first() == Some(&"---") {
        let end = lines
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, v)| **v == "---")
            .map(|p| p.0);
        if end.is_none() {
            issues.push(json!({"line":0,"message":"문서 설정을 --- 로 닫으세요."}))
        }
        offset = end.map_or(lines.len(), |n| n + 1);
        header = yaml(
            &lines[1..end.unwrap_or(lines.len())].join("\n"),
            &mut issues,
            1,
        );
        for key in ["id", "slug"] {
            if !header[key].is_null() && !safe_part(s(&header[key]), true) {
                let row = lines
                    .iter()
                    .position(|line| line.starts_with(&format!("{key}:")))
                    .unwrap_or(0);
                issues.push(json!({"line":row,"message":format!("잘못된 경로입니다. {key}")}))
            }
        }
    }
    let mut metadata =
        tora_markdown::inspect(&lines[offset..].join("\n"), offset).unwrap_or_else(|message| {
            issues.push(json!({"line":offset,"message":message}));
            json!({"title":"","anchors":{},"links":[],"code":[],"headings":[]})
        });
    let mut links = metadata["links"]
        .take()
        .as_array()
        .cloned()
        .unwrap_or_default();
    issues.extend_from_slice(array(&metadata["issues"]));
    let title = header["title"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| s(&metadata["title"]));
    let code: HashSet<_> = array(&metadata["code"])
        .iter()
        .filter_map(V::as_u64)
        .map(|n| n as usize)
        .collect();
    let mut report =
        |line: usize, message: String| issues.push(json!({"line":line,"message":message}));
    let mut blocks = vec![];
    let mut block: Option<V> = None;
    let mut pending = None;
    let mut skip = 0;
    static CHOICE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^:::choice\s+(\S+)(?:\s+(required))?$").unwrap());
    static DIRECTIVE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^:::([\w.-]+)(?:\s+(.*))?$").unwrap());
    for (i, line) in lines.iter().enumerate().skip(offset) {
        let line = line.trim_end();
        if i < skip {
            continue;
        }
        if code.contains(&i) {
            pending = None;
            continue;
        }
        let is = |word: &str| {
            line.strip_prefix(word).is_some_and(|rest| {
                !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
        };
        if line == ":::choice" || line.starts_with(":::choice ") || line.starts_with(":::choice\t")
        {
            if block.is_some() {
                report(
                    i,
                    "선택 블록 안에서 다른 선택 블록을 열 수 없습니다.".into(),
                );
                continue;
            }
            let matched = CHOICE.captures(line);
            let key = matched.as_ref().map_or("", |m| m.get(1).unwrap().as_str());
            if key.is_empty() {
                report(i, ":::choice 다음에 선택 축 이름을 입력하세요.".into())
            } else if axes.get(key).is_none() {
                report(i, format!("tora.yml에 없는 선택 축입니다. {key}"))
            }
            block = Some(
                json!({"start":i,"end":lines.len(),"axis":key,"required":matched.is_some_and(|m|m.get(2).is_some()),"used":{}}),
            );
        } else if is("::case") {
            let Some(current) = block.as_mut() else {
                report(i, "::case 앞에 :::choice 블록이 필요합니다.".into());
                continue;
            };
            if let Some(row) = pending.take() {
                report(row, "선택 항목의 본문이 비어 있습니다.".into())
            }
            let value = line[6..].trim();
            let axis = &axes[s(&current["axis"])];
            if value.is_empty() || (!axis.is_null() && axis["options"].get(value).is_none()) {
                report(i, format!("등록되지 않은 선택 항목입니다. {value}"))
            } else if current["used"].get(value).is_some() {
                report(i, format!("중복된 선택 항목입니다. {value}"))
            }
            current["used"][value] = json!(i);
            pending = Some(i);
        } else if line == ":::" {
            let Some(mut current) = block.take() else {
                report(i, "닫을 선택 블록이 없습니다.".into());
                continue;
            };
            if let Some(row) = pending.take() {
                report(row, "선택 항목의 본문이 비어 있습니다.".into())
            }
            current["end"] = json!(i);
            if map(&current["used"]).next().is_none() {
                report(i, "선택 블록에 ::case 항목이 필요합니다.".into())
            } else if current["required"] == true {
                let missing = map(&axes[s(&current["axis"])]["options"])
                    .map(|(k, _)| k)
                    .filter(|k| current["used"].get(*k).is_none())
                    .collect::<Vec<_>>();
                if !missing.is_empty() {
                    report(
                        i,
                        format!("필수 선택 항목이 빠졌습니다. {}", missing.join(", ")),
                    )
                }
            }
            blocks.push(current);
        } else {
            if !line.is_empty() {
                pending = None;
                if let Some(current) = block.as_mut() {
                    if map(&current["used"]).next().is_none() && current["warned"] != true {
                        report(i, "본문 앞에 ::case 항목이 필요합니다.".into());
                        current["warned"] = json!(true);
                    }
                }
            }
            let Some(m) = DIRECTIVE.captures(line) else {
                continue;
            };
            let name = &m[1];
            let href = m.get(2).map_or("", |v| v.as_str());
            if components.get(name).is_some() {
                if !href.is_empty() {
                    report(i, "블록 설정은 다음 줄부터 작성하세요.".into());
                }
                let Some(end) = (i + 1..lines.len()).find(|&n| lines[n].trim_end() == ":::") else {
                    report(i, format!(":::{name} 블록을 ::: 로 닫으세요."));
                    break;
                };
                skip = end + 1;
                let raw = lines[i + 1..end].join("\n");
                if raw.len() > 128 * 1024 {
                    report(i, "블록 설정은 128 KiB까지 지원합니다.".into());
                    continue;
                }
                match tora_core::yaml(&raw, "buffer") {
                    Err(e) => report(i, e),
                    Ok(props) => {
                        if !props.is_object() {
                            report(i, "블록에 YAML 설정이 필요합니다.".into());
                        }
                        if let Some(path) = props.get("source") {
                            links.push(json!({"href":path,"line":i,"directive":"component"}));
                        }
                    }
                }
            } else if !DIRECTIVES.iter().any(|(key, _)| *key == name) {
                report(i, format!("알 수 없는 지시문입니다. {name}"))
            } else if name == "snippet" {
                match tora_core::snippet_paths(href) {
                    Ok(paths) => {
                        for path in paths {
                            links.push(json!({"line":i,"href":path,"directive":name}));
                        }
                    }
                    Err(message) => report(i, message),
                }
            } else if name != "directory" {
                links.push(json!({"line":i,"href":href,"directive":name}))
            } else if !href.is_empty() {
                report(i, ":::directory 다음 줄에 링크 목록을 작성하세요.".into())
            }
        }
    }
    if let Some(current) = block {
        report(
            current["start"].as_u64().unwrap() as usize,
            "선택 블록을 ::: 로 닫으세요.".into(),
        );
        blocks.push(current);
    }
    if title.is_empty() {
        report(offset, "페이지 제목을 # 또는 title로 지정하세요.".into())
    }
    for (i, heading) in array(&metadata["headings"]).iter().enumerate() {
        let row = heading.as_u64().unwrap();
        if i > 0
            || blocks
                .iter()
                .any(|b| b["start"].as_u64().unwrap() < row && row < b["end"].as_u64().unwrap())
        {
            report(
                row as usize,
                "큰 제목(#)은 선택 블록 밖에 한 번만 쓸 수 있습니다.".into(),
            )
        }
    }
    json!({"file":file,"issues":issues,"links":links,"code":metadata["code"],"blocks":blocks,
        "header":header,"anchors":metadata["anchors"],"title":title,"offset":offset})
}
