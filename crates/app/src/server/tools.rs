//! Named tools are projections of the command schema. Keep only the reachable
//! definitions so listing tools doesn't repeat the entire schema per action.
use super::*;

fn definitions(
    value: &Value,
    root: &Value,
    out: &mut serde_json::Map<String, Value>,
) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            if let Some(key) = map
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|s| s.strip_prefix("#/$defs/"))
                && !out.contains_key(key)
            {
                let def = root["$defs"]
                    .get(key)
                    .ok_or_else(|| format!("Missing schema definition {key}"))?;
                out.insert(key.to_owned(), def.clone());
                definitions(def, root, out)?;
            }
            for value in map.values() {
                definitions(value, root, out)?;
            }
        }
        Value::Array(values) => {
            for value in values {
                definitions(value, root, out)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn catalog(root: &Value) -> Result<Vec<Value>, String> {
    let mut list = vec![
        json!({"name":TOOL,"description":"Execute a complete e6paint command including op. Use read for element IDs or screenshot for a PNG of the current view.","inputSchema":root}),
    ];
    for variant in root["oneOf"]
        .as_array()
        .ok_or("Missing command alternatives")?
    {
        let op = variant["properties"]["op"]["const"]
            .as_str()
            .ok_or("Missing command tag")?;
        let mut input = variant.clone();
        input["properties"]
            .as_object_mut()
            .ok_or("Missing command fields")?
            .remove("op");
        input["required"]
            .as_array_mut()
            .ok_or("Missing required fields")?
            .retain(|k| k != "op");
        let mut defs = serde_json::Map::new();
        definitions(&input, root, &mut defs)?;
        if !defs.is_empty() {
            input["$defs"] = Value::Object(defs);
        }
        let description = input
            .as_object_mut()
            .ok_or("Invalid command schema")?
            .remove("description")
            .ok_or_else(|| format!("Missing description for {op}"))?;
        list.push(
            json!({"name":format!("board_{op}"),"description":description,"inputSchema":input}),
        );
    }
    Ok(list)
}

pub(super) fn named(op: &str, mut args: Value) -> Result<Value, String> {
    let obj = args
        .as_object_mut()
        .ok_or("Expected a JSON object of command arguments")?;
    if obj.contains_key("op") {
        return Err("Omit op when using a named command".into());
    }
    obj.insert("op".into(), json!(op));
    Ok(args)
}

pub(super) fn arguments(params: &Value, tools: &[Value]) -> Result<Value, String> {
    let name = params["name"].as_str().ok_or("Missing tool name")?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    if name == TOOL {
        return Ok(args);
    }
    let op = name
        .strip_prefix("board_")
        .filter(|_| tools.iter().any(|t| t["name"] == name))
        .ok_or("Unknown tool")?;
    named(op, args)
}

pub(super) fn result(mut data: Value, image: bool) -> Result<Value, String> {
    let content = if image {
        let pixels = data
            .as_object_mut()
            .and_then(|obj| obj.remove("base64"))
            .filter(Value::is_string)
            .ok_or("Missing PNG content")?;
        data["mimeType"] = json!("image/png");
        json!([{"type":"image","mimeType":"image/png","data":pixels}])
    } else {
        json!([{"type":"text","text":data.to_string()}])
    };
    Ok(json!({"content":content,"structuredContent":data,"isError":false}))
}
