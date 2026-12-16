//! Both transports share request validation, discovery and the complete tool catalog.
use super::*;

const INSTRUCTIONS: &str = "Use board_search to find @names, board_read for state and board_screenshot to see the current view. Use board_get_script to inspect a saved action. Coordinates are world units unless you request screen pixels. Every tool also works through board_command with op.";

pub(super) enum Action {
    Call(Value),
    Reply(Reply),
}

pub(super) struct Reply {
    status: StatusCode,
    pub body: Value,
}

impl Reply {
    pub fn http(self) -> Response {
        if self.body.is_null() {
            return self.status.into_response();
        }
        (self.status, Json(self.body)).into_response()
    }
    fn silent() -> Self {
        Self {
            status: StatusCode::ACCEPTED,
            body: Value::Null,
        }
    }
}

pub(super) fn error(id: &Value, code: i32, message: &str, data: Option<Value>) -> Reply {
    let mut err = json!({"code":code,"message":message});
    if let Some(data) = data {
        err["data"] = data;
    }
    let status = if code == -32601 {
        StatusCode::NOT_FOUND
    } else {
        StatusCode::BAD_REQUEST
    };
    Reply {
        status,
        body: json!({"jsonrpc":"2.0","id":id,"error":err}),
    }
}
fn name_matches(headers: &HeaderMap, expected: &str) -> bool {
    let Some(name) = header(headers, "mcp-name") else {
        return false;
    };
    if let Some(encoded) = name
        .strip_prefix("=?base64?")
        .and_then(|n| n.strip_suffix("?="))
    {
        STANDARD
            .decode(encoded)
            .is_ok_and(|bytes| bytes == expected.as_bytes())
    } else {
        name == expected
    }
}

fn success(id: &Value, mut result: Value, legacy: bool) -> Reply {
    if !legacy {
        result["resultType"] = json!("complete");
        result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":info()});
    }
    Reply {
        status: StatusCode::OK,
        body: json!({"jsonrpc":"2.0","id":id,"result":result}),
    }
}

fn info() -> Value {
    json!({"name":"e6paint","version":env!("CARGO_PKG_VERSION")})
}

pub(super) fn image(input: &Value) -> bool {
    input["op"] == "screenshot"
        || (input["op"] == "export" && input["format"] == "png")
        || (input["op"] == "toolbar" && input["command"] == "ExportPng")
        || (input["op"] == "shortcut" && input["action"] == "ExportPng")
}

pub(super) fn completed(
    id: &Value,
    data: Result<Value, String>,
    image: bool,
    legacy: bool,
) -> Reply {
    let result = data
        .and_then(|data| tools::result(data, image))
        .unwrap_or_else(|err| json!({"content":[{"type":"text","text":err}],"isError":true}));
    success(id, result, legacy)
}

fn validate(req: &Value, method: &str, headers: Option<&HeaderMap>) -> Result<(), Reply> {
    let id = &req["id"];
    let params = &req["params"];
    let meta = &params["_meta"];
    let Some(version) = meta["io.modelcontextprotocol/protocolVersion"].as_str() else {
        return Err(error(id, -32602, "Missing protocol version", None));
    };
    let named_field = match method {
        "tools/call" => Some("name"),
        "resources/read" => Some("uri"),
        _ => None,
    };
    if let Some(headers) = headers
        && (header(headers, "mcp-method") != Some(method)
            || header(headers, "mcp-protocol-version") != Some(version)
            || named_field.is_some_and(|field| {
                !params[field]
                    .as_str()
                    .is_some_and(|name| name_matches(headers, name))
            }))
    {
        return Err(error(id, -32020, "Header mismatch", None));
    }
    if version != VERSION {
        return Err(error(
            id,
            -32022,
            "Unsupported protocol version",
            Some(json!({"requested":version,"supported":[VERSION]})),
        ));
    }
    if meta
        .get("io.modelcontextprotocol/clientInfo")
        .is_some_and(|v| !v["name"].is_string() || !v["version"].is_string())
        || !meta["io.modelcontextprotocol/clientCapabilities"].is_object()
    {
        return Err(error(id, -32602, "Invalid client metadata", None));
    }
    Ok(())
}

pub(super) fn prepare(
    req: &Value,
    headers: Option<&HeaderMap>,
    legacy: bool,
    tools: &[Value],
) -> Action {
    use Action::Reply as Immediate;
    let id = &req["id"];
    let Some(method) = req["method"].as_str() else {
        return Immediate(error(&Value::Null, -32600, "Missing method", None));
    };
    if req["jsonrpc"] != "2.0"
        || (req.get("id").is_some() && !(id.is_string() || id.is_i64() || id.is_u64()))
    {
        return Immediate(error(&Value::Null, -32600, "Invalid request", None));
    }
    if req.get("id").is_none() {
        if method.starts_with("notifications/") {
            return Immediate(Reply::silent());
        }
        return Immediate(error(&Value::Null, -32600, "Missing request ID", None));
    }
    let params = &req["params"];
    if method == "initialize"
        && (headers.is_none()
            || legacy
            || headers.is_some_and(|h| {
                !h.contains_key("mcp-protocol-version") && !h.contains_key("mcp-method")
            }))
    {
        if (legacy && headers.is_none())
            || !params["protocolVersion"].is_string()
            || !params["clientInfo"]["name"].is_string()
            || !params["clientInfo"]["version"].is_string()
            || !params["capabilities"].is_object()
        {
            return Immediate(error(id, -32602, "Invalid initialization", None));
        }
        let version = match params["protocolVersion"].as_str() {
            Some("2025-06-18") => "2025-06-18",
            _ => "2025-11-25",
        };
        return Immediate(success(
            id,
            json!({"protocolVersion":version,"capabilities":{"tools":{},"resources":{}},"serverInfo":info(),"instructions":INSTRUCTIONS}),
            true,
        ));
    }
    if !legacy && let Err(reply) = validate(req, method, headers) {
        return Immediate(reply);
    }
    let mut result = match method {
        "server/discover" if !legacy => {
            json!({"supportedVersions":[VERSION],"capabilities":{"tools":{},"resources":{}},"instructions":INSTRUCTIONS})
        }
        "ping" => json!({}),
        "resources/list" => json!({"resources":GUIDES.iter().map(|(key,_)|json!({
            "uri":format!("e6paint://docs/{key}"),"name":format!("e6paint {key}"),"mimeType":"text/markdown"
        })).collect::<Vec<_>>()}),
        "resources/templates/list" => json!({"resourceTemplates":[]}),
        "resources/read" => {
            let uri = &params["uri"];
            let Some(text) = uri
                .as_str()
                .and_then(|u| u.strip_prefix("e6paint://docs/"))
                .and_then(guide)
            else {
                return Immediate(error(id, -32002, "Resource not found", None));
            };
            json!({"contents":[{"uri":uri,"mimeType":"text/markdown","text":text}]})
        }
        "tools/list" => json!({"tools":tools}),
        "tools/call" => {
            if !tools.iter().any(|t| t["name"] == params["name"]) {
                return Immediate(error(id, -32602, "Unknown tool", None));
            }
            return match tools::arguments(params, tools) {
                Ok(input) => Action::Call(input),
                Err(message) => Immediate(completed(id, Err(message), false, legacy)),
            };
        }
        _ => return Immediate(error(id, -32601, "Method not found", None)),
    };
    if !legacy
        && matches!(
            method,
            "server/discover"
                | "tools/list"
                | "resources/list"
                | "resources/templates/list"
                | "resources/read"
        )
    {
        result["ttlMs"] = json!(60_000);
        result["cacheScope"] = json!("private");
    }
    Immediate(success(id, result, legacy))
}
