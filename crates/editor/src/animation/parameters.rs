//! Named arguments lower to the same operands as existing positional scripts.
//! Borrow the original tokens so variables keep their source lifetime.
use std::collections::BTreeMap;

pub(super) fn operands<'a>(words: &[&'a str]) -> Result<Vec<&'a str>, String> {
    let Some((&op, args)) = words.split_first() else {
        return Ok(Vec::new());
    };
    if !args.first().is_some_and(|s| s.contains('=')) {
        return Ok(words.to_vec());
    }
    let mut fields = BTreeMap::new();
    let mut tail = Vec::new();
    let mut iter = args.iter().copied();
    while let Some(word) = iter.next() {
        let (key, value) = word
            .split_once('=')
            .ok_or_else(|| format!("{op} expects key=value. Check {word}"))?;
        if key.is_empty() || value.is_empty() {
            return Err(format!("Use key=value without spaces in {op}"));
        }
        if fields.insert(key, value).is_some() {
            return Err(format!("Duplicate {key} in {op}"));
        }
        if key == "words" && matches!(op, "caption" | "text" | "cue") {
            tail.extend(iter);
            break;
        }
    }
    let required: &[&str] = match op {
        "frame" | "object" | "next" => &["id"],
        "loop" => &["mode"],
        "group" => &["ids"],
        "wait" | "caption" | "at" | "after" => &["ms"],
        "cue" => &["ms", "words"],
        "locator" => &["ms", "state"],
        "show" | "hide" | "cleartext" => &["id", "ms"],
        "text" => &["id", "ms", "words"],
        "position" => &["id", "ms", "x", "y"],
        "color" => &["id", "ms", "hex"],
        "grow" => &["id", "birth", "duration", "wind"],
        "shader" => &["id", "start", "end"],
        "survey" => &[
            "id", "world", "view", "start", "end", "from", "to", "payload", "dry", "power",
            "exhaust",
        ],
        "flight" => &[
            "id", "world", "field", "start", "end", "from", "to", "payload", "dry", "power",
            "exhaust",
        ],
        "timer" => &["id", "start", "end", "from", "to"],
        "repeat" => &["count"],
        "let" => &["name", "value"],
        _ => return Err(format!("Check the instruction {op}")),
    };
    let mut out = vec![op];
    for key in required {
        let v = fields
            .remove(key)
            .ok_or_else(|| format!("{op} needs {key}=…"))?;
        if *key == "ids" {
            out.extend(v.split(','));
        } else {
            out.push(v);
        }
    }
    if matches!(op, "at" | "after") {
        for (key, default) in [
            ("scale", "1"),
            ("turn", "0"),
            ("x", "0"),
            ("y", "0"),
            ("curve", "smooth"),
        ] {
            out.push(fields.remove(key).unwrap_or(default));
        }
        if let Some(shear) = fields.remove("shear") {
            out.extend(["shear", shear]);
        }
    } else if op == "caption"
        && let Some(words) = fields.remove("words")
    {
        out.push(words);
    }
    if let Some(key) = fields.keys().next() {
        return Err(format!("Unknown parameter {key} in {op}"));
    }
    out.extend(tail);
    Ok(out)
}
