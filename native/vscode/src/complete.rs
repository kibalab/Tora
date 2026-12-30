use super::*;

fn relative(source: &str, target: &str) -> String {
    let mut src: Vec<_> = source.split('/').collect();
    src.pop();
    let dest: Vec<_> = target.split('/').collect();
    let same = src.iter().zip(&dest).take_while(|(a, b)| a == b).count();
    let prefix = if same == src.len() {
        "./".into()
    } else {
        "../".repeat(src.len() - same)
    };
    prefix + &dest[same..].join("/")
}
fn candidates(prefix: &str, options: impl IntoIterator<Item = V>) -> V {
    let length = prefix.encode_utf16().count();
    let prefix = prefix.to_lowercase();
    V::Array(
        options
            .into_iter()
            .filter(|v| s(&v["label"]).to_lowercase().contains(&prefix))
            .map(|mut v| {
                v["replace"] = json!(length);
                v
            })
            .collect(),
    )
}
pub fn suggest(req: &V) -> V {
    let page = &req["page"];
    let file = s(&page["file"]);
    let before = s(&req["before"]);
    let row = &req["row"];
    let n = row.as_u64().unwrap_or_default();
    let offset = page["offset"].as_u64().unwrap_or_default();
    if array(&page["code"]).contains(row) {
        return json!([]);
    }
    if n < offset {
        if n == 0 || !before.chars().all(|c| c.is_ascii_alphabetic()) {
            return json!([]);
        }
        return candidates(before,FIELDS.into_iter().filter(|(key,_)|page["header"].get(*key).is_none()).map(|(label,detail)|
            json!({"label":label,"detail":detail,"insert":format!("{label}: "),"kind":"Property"})));
    }
    let pages = &req["pages"];
    let files = &req["files"];
    let axes = &req["axes"];
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\]\(([^()\s]*)$").unwrap());
    if let Some(m) = LINK.captures(before) {
        let image = before[..m.get(0).unwrap().start()]
            .rsplit_once('[')
            .is_some_and(|(p, _)| p.ends_with('!'));
        let path = &m[1];
        if path.contains(':') || path.starts_with('/') {
            return json!([]);
        }
        if path.contains('#') && !image {
            let Some((dest, fragment)) = destination(file, path) else {
                return json!([]);
            };
            return candidates(&fragment,map(&pages[&dest]["anchors"]).map(|(name,item)|
                json!({"label":name,"detail":item["label"],"kind":"Reference","file":dest})));
        }
        let source = if image { files } else { pages };
        return candidates(
            path,
            map(source)
                .filter(|(name, _)| !image || ASSET.is_match(name))
                .map(|(name, _)| {
                    let detail = pages[name]["title"]
                        .as_str()
                        .filter(|v| !v.is_empty())
                        .unwrap_or(name);
                    json!({"label":relative(file,name),"detail":detail,"kind":"File","file":name})
                }),
        );
    }
    static DIRECTIVE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^:::(\w+)\s+(\S*)$").unwrap());
    if let Some(m) = DIRECTIVE.captures(before) {
        let name = &m[1];
        let prefix = &m[2];
        let Some((_, detail)) = DIRECTIVES.iter().find(|(key, _)| *key == name) else {
            return json!([]);
        };
        if name == "choice" {
            return candidates(
                prefix,
                map(axes)
                    .map(|(key, axis)| json!({"label":key,"detail":axis["label"],"kind":"Enum"})),
            );
        }
        if name == "directory" {
            return json!([]);
        }
        let allowed = |path: &str| {
            if name == "snippet" {
                snippet_source(path, req)
            } else if name == "diagram" {
                path.ends_with(".mmd")
            } else {
                SOURCE.is_match(path)
            }
        };
        return candidates(
            prefix,
            map(files)
                .filter(|(name, _)| allowed(name))
                .filter_map(|(name, _)| {
                    let label = relative(file, name);
                    (!label.starts_with("../"))
                        .then(|| json!({"label":label,"detail":detail,"kind":"File","file":name}))
                }),
        );
    }
    let block = array(&page["blocks"]).iter().find(|b| {
        b["start"].as_u64().unwrap_or_default() < n && n <= b["end"].as_u64().unwrap_or_default()
    });
    static CASE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^::case\s+(\S*)$").unwrap());
    if let (Some(block), Some(m)) = (block, CASE.captures(before)) {
        let axis = &axes[s(&block["axis"])];
        return candidates(
            &m[1],
            map(&axis["options"])
                .filter(|(key, _)| block["used"].get(*key).is_none_or(|v| v == row))
                .map(|(key, label)| json!({"label":key,"detail":label,"kind":"EnumMember"})),
        );
    }
    static PARTIAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^:{2,3}[\w.-]*$").unwrap());
    if !PARTIAL.is_match(before) {
        return json!([]);
    }
    let mut result = vec![];
    if block.is_some() {
        result.push(
            json!({"label":"::case","detail":"선택 항목 추가","insert":"::case ","kind":"Keyword"}),
        )
    }
    for (key, detail) in DIRECTIVES {
        if block.is_some() && key == "choice" {
            continue;
        }
        let snippet = key == "directory";
        let insert = if snippet {
            ":::directory\n\n- [${1:제목}](${2:./index.md}) ${3:설명}".into()
        } else {
            format!(":::{key} ")
        };
        result.push(json!({"label":format!(":::{key}"),"detail":detail,"kind":"Keyword","insert":insert,"snippet":snippet}))
    }
    for (key, _) in map(&req["components"]).filter(|(key, _)| safe_part(key, false)) {
        result.push(json!({"label":format!(":::{key}"),"detail":"프로젝트의 인터랙티브 블록","kind":"Snippet","snippet":true,"insert":format!(":::{key}\ntarget: ${{1:{key}}}\n:::")}));
    }
    if block.is_some() {
        result.push(json!({"label":":::","detail":"선택 블록 닫기","kind":"Keyword"}))
    } else {
        for (key, axis) in map(axes) {
            let options: Vec<_> = map(&axis["options"])
                .enumerate()
                .map(|(i, (value, _))| format!("::case {value}\n${{{}:설명}}", i + 1))
                .collect();
            if !(1..=50).contains(&options.len()) {
                continue;
            }
            let insert = format!(":::choice {key} required\n{}\n:::", options.join("\n"));
            result.push(json!({"label":format!(":::choice {key}"),"detail":format!("{} · 모든 선택 항목 삽입",s(&axis["label"])),"kind":"Snippet","snippet":true,"insert":insert}));
        }
    }
    candidates(before, result)
}
