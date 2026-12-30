//! Add one language while leaving hand-edited project settings intact.
use super::*;

pub(super) fn add(
    store: &mut impl Store,
    folder: &str,
    input: &Value,
    snapshot: &Snapshot,
) -> Result<Value> {
    if input["version"] != snapshot.version {
        return Err(Error::stale("tora.yml"));
    }
    let raw = normalized(&snapshot.raw);
    let c = config(&raw)?;
    let lang = normalize_locale(input["language"].as_str().unwrap_or(""))?;
    let label = input["label"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(&lang);
    if label.chars().count() > 48 || label.chars().any(char::is_control) || !valid_part(&lang) {
        return Err(Error::bad("언어 이름과 코드를 확인하세요."));
    }
    if c["locales"].as_object().unwrap().iter().any(|(id, v)| {
        id.eq_ignore_ascii_case(&lang)
            || v["prefix"]
                .as_str()
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(&lang))
    }) {
        return Err(Error::new(409, "같은 언어나 주소 접두사가 이미 있습니다."));
    }
    let mut intended = tora_core::yaml(&raw, "tora.yml")?;
    let existing = intended.get("locales").is_some();
    if !existing {
        intended["locales"] = c["locales"].clone();
    }
    let value = json!({"label":label,"prefix":lang});
    intended["locales"][&lang] = value.clone();
    let mut changed = raw.clone();
    let unsupported = || {
        Error::new(
            422,
            "tora.yml의 locales에 직접 언어를 추가하세요. 기존 서식을 보존할 수 없습니다.",
        )
    };
    if !existing {
        if !changed.is_empty() && !changed.ends_with('\n') {
            changed.push('\n');
        }
        changed.push_str(&format!("locales: {}\n", intended["locales"]));
    } else {
        let mut start = 0;
        let row = raw
            .split_inclusive('\n')
            .find(|l| {
                if l.starts_with("locales:") {
                    return true;
                }
                start += l.len();
                false
            })
            .ok_or_else(unsupported)?;
        let content = row.trim_start_matches("locales:").trim_start();
        let pair = format!("{}: {value}", json!(lang));
        if content.starts_with('{') {
            let pos = start + row.find('{').unwrap() + 1;
            changed.insert_str(pos, &format!("{pair}, "));
        } else if content.is_empty() || content.starts_with('#') {
            let pos = start + row.len();
            let item = raw[pos..]
                .lines()
                .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
                .ok_or_else(unsupported)?;
            let spaces = item.len() - item.trim_start().len();
            changed.insert_str(pos, &format!("{}{pair}\n", " ".repeat(spaces)));
        } else {
            return Err(unsupported());
        }
    }
    if tora_core::yaml(&changed, "tora.yml").map_err(|_| unsupported())? != intended {
        return Err(unsupported());
    }
    config(&changed)?;
    if snapshot.raw.contains("\r\n") {
        changed = changed.replace('\n', "\r\n");
    }
    if snapshot.raw.starts_with('\u{feff}') {
        changed.insert(0, '\u{feff}');
    }
    if changed.len() > MAX {
        return Err(Error::new(413, "tora.yml이 1 MiB를 넘습니다."));
    }
    store.save(&join(folder, "tora.yml"), snapshot, changed.as_bytes())?;
    Ok(json!({"language":lang}))
}
