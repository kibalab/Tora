use super::*;

/// Normalize in the same order as the browser host, including negative halves.
pub fn normalize(field: &V, value: &V) -> Result<V> {
    match s(&field["type"]) {
        "number" | "range" | "integer" => {
            let mut n = value
                .as_f64()
                .filter(|v| v.is_finite())
                .ok_or("expected a number")?;
            if field["type"] == "integer" {
                n = (n + 0.5).floor();
            }
            Ok(json!(n
                .max(field["min"].as_f64().unwrap_or(-1e9))
                .min(field["max"].as_f64().unwrap_or(1e9))))
        }
        "text" | "program"
            if value
                .as_str()
                .is_some_and(|s| s.encode_utf16().count() <= 512) =>
        {
            Ok(value.clone())
        }
        "toggle" if value.is_boolean() => Ok(value.clone()),
        "select" if array(&field["options"]).contains(value) => Ok(value.clone()),
        _ => Err("unknown field or invalid value".into()),
    }
}
/// Portable stack program. No recursion, branching into code, or host access.
pub fn evaluate(expr: &str, state: &V) -> Result<f64> {
    let mut stack = Vec::<f64>::new();
    for (i, token) in expr.split_whitespace().enumerate() {
        if i >= 128 || stack.len() > 48 {
            return Err("program limit exceeded".into());
        }
        let mut pop = || {
            stack
                .pop()
                .ok_or_else(|| format!("missing operand for {token}"))
        };
        let next = match token {
            "sqrt" => pop()?.sqrt(),
            "sin" => pop()?.sin(),
            "cos" => pop()?.cos(),
            "abs" => pop()?.abs(),
            "round" => (pop()? + 0.5).floor(),
            "floor" => pop()?.floor(),
            "+" | "-" | "*" | "/" | "%" | "max" | "min" | "pow" | "<" | ">" | "=" => {
                let b = pop()?;
                let a = pop()?;
                match token {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    "max" => a.max(b),
                    "min" => a.min(b),
                    "pow" => a.powf(b),
                    "<" => f64::from(a < b),
                    ">" => f64::from(a > b),
                    _ => f64::from(a == b),
                }
            }
            "if" => {
                let no = pop()?;
                let yes = pop()?;
                if pop()? != 0. {
                    yes
                } else {
                    no
                }
            }
            "pi" => std::f64::consts::PI,
            _ => state
                .get(token)
                .and_then(|v| v.as_f64().or_else(|| v.as_bool().map(f64::from)))
                .or_else(|| token.parse::<f64>().ok())
                .ok_or_else(|| format!("unknown numeric field or instruction {token}"))?,
        };
        if !next.is_finite() || next.abs() > 1e15 {
            return Err("result out of range".into());
        }
        stack.push(next)
    }
    if stack.len() != 1 {
        return Err("expected a single result".into());
    }
    Ok(stack[0])
}
pub fn recompute(panel: &V, state: &mut V) -> Result<()> {
    for k in keys(&panel["outputs"]) {
        let out = &panel["outputs"][k];
        state[k] = json!(evaluate(s(&out["expr"]), state)?)
    }
    Ok(())
}
pub fn passed(check: &V, state: &V) -> bool {
    let matches = |test: &V| {
        let v = &state[s(&test["field"])];
        if let Some(eq) = test.get("equals") {
            return !v.is_null() && (v == eq || v.is_number() && v.as_f64() == eq.as_f64());
        }
        v.as_f64().is_some_and(|x| {
            test["min"].as_f64().is_none_or(|n| x >= n)
                && test["max"].as_f64().is_none_or(|n| x <= n)
        })
    };
    if let Some(items) = check["all"].as_array() {
        !items.is_empty() && items.iter().all(matches)
    } else {
        array(&check["any"]).iter().any(matches)
    }
}
pub(super) fn validate_scene(scene: &V, state: &V) -> Result<()> {
    only(scene, "items mesh")?;
    let items = list(scene, "items", 128)?;
    if items.is_empty() && scene.get("mesh").is_none() {
        return Err("expected scene items or mesh".into());
    }
    let color = |v: &V| -> Result<()> {
        let c = s(v);
        if !v.is_null()
            && !(c.len() == 7
                && c.starts_with('#')
                && c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit))
        {
            return Err("expected #RRGGBB".into());
        }
        Ok(())
    };
    for item in items {
        only(item, "kind x y x2 y2 w h r color text")?;
        color(&item["color"])?;
        let names = match s(&item["kind"]) {
            "circle" => "x y r",
            "rect" => "x y w h",
            "line" => "x y x2 y2",
            "label" => "x y",
            _ => return Err("unknown drawing primitive".into()),
        };
        for name in names.split_whitespace() {
            if !item[name].is_number() {
                evaluate(s(&item[name]), state)?;
            }
        }
    }
    if let Some(mesh) = scene.get("mesh") {
        only(mesh, "vertices faces angle color opacity wireframe")?;
        for prop in ["opacity", "wireframe"] {
            if let Some(value) = mesh.get(prop) {
                let number = evaluate(s(value), state)?;
                if !(0.0..=1.0).contains(&number) {
                    return Err(format!("mesh.{prop} expected an expression in 0..1"));
                }
            }
        }
        color(&mesh["color"])?;
        let points = list(mesh, "vertices", 4096)?;
        let faces = list(mesh, "faces", 4096)?;
        if points.len() < 3
            || faces.is_empty()
            || points.iter().any(|v| {
                array(v).len() != 3
                    || array(v)
                        .iter()
                        .any(|n| !n.as_f64().is_some_and(|a| a.abs() <= 10.))
            })
            || faces.iter().any(|v| {
                array(v).len() != 3
                    || array(v)
                        .iter()
                        .any(|n| !n.as_u64().is_some_and(|a| a < points.len() as u64))
            })
        {
            return Err("expected mesh vertices and indexed triangles".into());
        }
        evaluate(s(&mesh["angle"]), state)?;
    }
    Ok(())
}
