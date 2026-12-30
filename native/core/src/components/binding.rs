use super::*;
pub(crate) fn prepare_tutorial(front: &mut V, lang: &str) -> Result<()> {
    let Some(tutorial) = front.get_mut("tutorial") else {
        return Ok(());
    };
    let Some(steps) = tutorial["steps"].as_array_mut() else {
        return Ok(());
    };
    if steps.len() > 128 && steps.iter().any(|s| s.get("target").is_some()) {
        return Err("up to 128 interactive steps per page".into());
    }
    let mut bound = false;
    for step in steps.iter_mut() {
        if step.get("target").is_none() && !step["check"].is_object() {
            continue;
        }
        if !safe_part(s(&step["target"]), false) || !step["check"].is_object() {
            return Err("expected a component target and check mapping".into());
        }
        bound = true;
        if step.get("revision").is_none() {
            step["revision"] = json!(1)
        }
        if step.get("expected").is_none() {
            step["expected"] = step.get("hint").unwrap_or(&step["title"]).clone()
        }
        if step.get("help").is_none() {
            step["help"] = step.get("feedback").unwrap_or(&step["expected"]).clone()
        }
    }
    if bound && tutorial.get("title").is_none() {
        tutorial["title"] = json!(tr(lang, "실습", "Practice", "実習"))
    }
    Ok(())
}
pub(super) fn validate(step: &V, fields: &V, state: &V) -> Result<()> {
    let check = &step["check"];
    only(check, "all any")?;
    if keys(check).count() != 1 {
        return Err("check needs exactly one of all or any".into());
    }
    for op in ["all", "any"] {
        if check.get(op).is_none() {
            continue;
        }
        let tests = list(check, op, 48)?;
        if tests.is_empty() {
            return Err(format!("{op} requires at least one predicate"));
        }
        for test in tests {
            only(test, "field equals min max")?;
            let key = s(&test["field"]);
            let sample = state
                .get(key)
                .ok_or_else(|| format!("unknown field {key}"))?;
            if let Some(value) = test.get("equals") {
                if test.get("min").is_some()
                    || test.get("max").is_some()
                    || !(sample.is_number() && value.is_number()
                        || sample.is_boolean() && value.is_boolean()
                        || sample.is_string() && value.is_string())
                {
                    return Err(format!("{key}: incompatible equals"));
                }
                if fields.get(key).is_some() {
                    let v = normalize(&fields[key], value)?;
                    if v != *value && (!v.is_number() || v.as_f64() != value.as_f64()) {
                        return Err(format!("{key}: unreachable equals"));
                    }
                }
            } else if !sample.is_number()
                || !["min", "max"].iter().any(|k| test[*k].is_number())
                || ["min", "max"]
                    .iter()
                    .any(|k| test.get(*k).is_some_and(|v| !v.is_number()))
                || matches!((test["min"].as_f64(),test["max"].as_f64()),(Some(a),Some(b)) if a>b)
            {
                return Err(format!("{key}: expected equals or numeric min/max"));
            }
        }
    }
    for k in ["hint", "feedback"] {
        if step.get(k).is_some_and(|v| !v.is_string()) {
            return Err(format!("{k}: expected text"));
        }
    }
    if let Some(initial) = step.get("initial") {
        for (k, v) in initial.as_object().ok_or("initial expected mapping")? {
            normalize(&fields[k], v).map_err(|e| format!("initial.{k}: {e}"))?;
        }
    }
    for key in list(step, "highlight", 96)? {
        if fields.get(s(key)).is_none() {
            return Err(format!("unknown highlight {key}"));
        }
    }
    Ok(())
}
