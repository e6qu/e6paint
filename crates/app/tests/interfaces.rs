//! Exercise the real network and CLI boundaries against one isolated board.
#![cfg(not(target_arch = "wasm32"))]

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const BIN: &str = env!("CARGO_BIN_EXE_e6paint-desktop");
type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        if let Err(e) = self.0.kill() {
            eprintln!("Server shutdown failed — {e}");
        }
        if let Err(e) = self.0.wait() {
            eprintln!("Server wait failed — {e}");
        }
    }
}
fn http(port: u16, path: &str, headers: &str, body: &Value) -> TestResult<(u16, String)> {
    let mut socket = TcpStream::connect(("127.0.0.1", port))?;
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    let (method, payload) =
        if path.ends_with("schema") || path.ends_with("tools") || path.contains("/guides/") {
            ("GET", String::new())
        } else {
            ("POST", body.to_string())
        };
    // Auth can reject a request at the end of the headers. Submit the small
    // request as a single buffer so a late body cannot race a closed socket.
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nAccept: application/json, text/event-stream\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\n\r\n{payload}",
        payload.len()
    );
    socket.write_all(request.as_bytes())?;
    let mut result = String::new();
    socket.read_to_string(&mut result)?;
    let (head, body) = result.split_once("\r\n\r\n").ok_or("Missing response")?;
    Ok((
        head.split_whitespace().nth(1).ok_or("No status")?.parse()?,
        body.into(),
    ))
}
#[test]
fn cli_http_and_mcp_share_commands_and_schema() -> TestResult<()> {
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let cli = || {
        let mut cmd = Command::new(BIN);
        cmd.env_remove("E6PAINT_BOARD_DIR")
            .env("E6PAINT_PORT", port.to_string())
            .env("E6PAINT_API_TOKEN", "test-local");
        cmd
    };
    let mut server = Server(cli().arg("serve").spawn()?);
    let deadline = Instant::now() + Duration::from_secs(10);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        if server.0.try_wait()?.is_some() || Instant::now() > deadline {
            return Err("Server did not start".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let auth = "Authorization: Bearer test-local\r\n";
    let cmd = json!({"op":"create","kind":"Rect","bounds":{"min":{"x":0,"y":0},"max":{"x":120,"y":80}},"diagram":{"form":"Diamond"}});
    let created = cli().arg("call").arg(cmd.to_string()).output()?;
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    let created: Value = serde_json::from_slice(&created.stdout)?;
    let api = "/api/v1/command";
    let read = json!({"op":"read"});
    assert_eq!(http(port, api, "", &read)?.0, 401);
    assert_eq!(
        http(
            port,
            api,
            &format!("{auth}Origin: https://example.com\r\n"),
            &read
        )?
        .0,
        403
    );
    let schema: Value = serde_json::from_str(&http(port, "/api/v1/schema", auth, &Value::Null)?.1)?;
    assert_eq!(
        schema,
        serde_json::from_slice::<Value>(&cli().arg("schema").output()?.stdout)?
    );
    let mut req = json!({"id":"abc","jsonrpc":"2.0","method":"server/discover","params":{"_meta":{
        "io.modelcontextprotocol/protocolVersion":"2026-07-28",
        "io.modelcontextprotocol/clientInfo":{"name":"e6-test","version":"1"},
        "io.modelcontextprotocol/clientCapabilities":{}}}});
    let rpc = |req: &Value, extra: &str| -> TestResult<(u16, Value)> {
        let method = req["method"].as_str().ok_or("Missing method")?;
        let (status, body) = http(
            port,
            "/mcp",
            &format!("{auth}MCP-Protocol-Version: 2026-07-28\r\nMcp-Method: {method}\r\n{extra}"),
            req,
        )?;
        Ok((status, serde_json::from_str(&body)?))
    };
    let mut minimal = req.clone();
    minimal["params"]["_meta"]
        .as_object_mut()
        .ok_or("metadata")?
        .remove("io.modelcontextprotocol/clientInfo");
    assert_eq!(rpc(&minimal, "")?.0, 200);
    minimal["params"]["_meta"]["io.modelcontextprotocol/clientInfo"] = json!({});
    assert_eq!(rpc(&minimal, "")?.0, 400);
    let (_, discover) = rpc(&req, "")?;
    assert_eq!(discover["result"]["supportedVersions"][0], "2026-07-28");
    req["method"] = json!("tools/list");
    let (_, tools) = rpc(&req, "")?;
    assert_eq!(tools["result"]["tools"][0]["inputSchema"], schema);
    for reply in [&discover, &tools] {
        assert_eq!(reply["result"]["cacheScope"], "private");
        assert!(reply["result"]["ttlMs"].is_u64());
    }
    req["method"] = json!("resources/list");
    let resources = rpc(&req, "")?.1;
    assert_eq!(
        resources["result"]["resources"]
            .as_array()
            .ok_or("resources")?
            .len(),
        5
    );
    req["method"] = json!("resources/read");
    req["params"]["uri"] = json!("e6paint://docs/setup");
    assert_eq!(rpc(&req, "")?.0, 400);
    let doc = rpc(&req, "Mcp-Name: e6paint://docs/setup\r\n")?.1;
    let guide = http(port, "/api/v1/guides/setup", auth, &Value::Null)?.1;
    assert!(guide.contains("codex mcp add"));
    assert_eq!(doc["result"]["contents"][0]["text"], guide);
    assert_eq!(
        cli().args(["guide", "setup"]).output()?.stdout,
        guide.as_bytes()
    );
    req["params"]["uri"] = json!("e6paint://docs/skill");
    let skill = include_str!("../../../.agents/skills/e6paint/SKILL.md");
    let doc = rpc(&req, "Mcp-Name: e6paint://docs/skill\r\n")?.1;
    assert_eq!(doc["result"]["contents"][0]["text"], skill);
    assert_eq!(
        cli().args(["guide", "skill"]).output()?.stdout,
        skill.as_bytes()
    );
    assert_eq!(
        http(port, "/api/v1/guides/unknown", auth, &Value::Null)?.0,
        404
    );
    req["params"].as_object_mut().ok_or("params")?.remove("uri");
    let init = json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"editor","version":"1"}}});
    let initialized: Value = serde_json::from_str(&http(port, "/mcp", auth, &init)?.1)?;
    assert_eq!(initialized["result"]["protocolVersion"], "2025-06-18");
    let legacy = format!("{auth}MCP-Protocol-Version: 2025-06-18\r\n");
    let list = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
    let legacy_tools: Value = serde_json::from_str(&http(port, "/mcp", &legacy, &list)?.1)?;
    assert_eq!(legacy_tools["result"]["tools"], tools["result"]["tools"]);
    assert_eq!(http(port, "/mcp", &legacy, &req)?.0, 400);
    req["method"] = json!("tools/call");
    req["params"]["name"] = json!("board_command");
    req["params"]["arguments"] = json!({"op":"label","id":created["id"],"text":"Review"});
    assert_eq!(rpc(&req, "")?.1["error"]["code"], -32020);
    let (_, changed) = rpc(&req, "Mcp-Name: board_command\r\n")?;
    assert_eq!(changed["result"]["resultType"], "complete");
    assert_eq!(changed["result"]["isError"], false);
    let state: Value = serde_json::from_str(&http(port, api, auth, &read)?.1)?;
    assert_eq!(state["elements"][0]["text"], "Review");
    assert_eq!(state["elements"][0]["diagram"]["form"], "Diamond");
    assert_eq!(
        state,
        serde_json::from_slice::<Value>(&cli().arg("read").output()?.stdout)?
    );
    req["params"]["arguments"] = read.clone();
    assert_eq!(
        rpc(&req, "Mcp-Name: board_command\r\n")?.1["result"]["structuredContent"],
        state
    );
    let catalog = tools["result"]["tools"]
        .as_array()
        .ok_or("Missing MCP tools")?;
    let projected: Value = serde_json::from_slice(&cli().arg("tools").output()?.stdout)?;
    assert_eq!(tools["result"]["tools"], projected);
    assert_eq!(
        serde_json::from_str::<Value>(&http(port, "/api/v1/tools", auth, &Value::Null)?.1)?,
        projected
    );
    assert_eq!(http(port, "/api/v1/tools", "", &Value::Null)?.0, 401);
    let help = cli().args(["get_script", "--help"]).output()?;
    assert_eq!(
        serde_json::from_slice::<Value>(&help.stdout)?["name"],
        "board_get_script"
    );
    let variants = schema["oneOf"]
        .as_array()
        .ok_or("Missing command alternatives")?;
    assert_eq!(catalog.len(), variants.len() + 1);
    for v in variants {
        let op = v["properties"]["op"]["const"]
            .as_str()
            .ok_or("Missing op")?;
        let tool = catalog
            .iter()
            .find(|t| t["name"] == format!("board_{op}"))
            .ok_or("Missing named tool")?;
        assert!(tool["inputSchema"]["properties"].get("op").is_none());
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    }
    let mut invoke = |name: &str, args: Value| -> TestResult<Value> {
        req["params"]["name"] = json!(name);
        req["params"]["arguments"] = args;
        let (status, response) = rpc(&req, &format!("Mcp-Name: {name}\r\n"))?;
        assert_eq!(status, 200, "{response}");
        Ok(response["result"].clone())
    };
    assert_eq!(
        invoke("board_read", json!({"op":"rename","title":"Wrong"}))?["isError"],
        true
    );
    assert_eq!(
        invoke("board_pin", json!({"tool":"Arrow","pinned":true}))?["isError"],
        false
    );
    assert_eq!(
        invoke("board_workspace", json!({"action":{"canvas":"new"}}))?["isError"],
        false
    );
    let workspace = invoke("board_read", json!({}))?;
    assert_eq!(
        workspace["structuredContent"]["workspace"]["canvas"]["active"],
        2
    );
    assert!(workspace["structuredContent"]["workspace"]["code"]["lines"].is_number());
    let close = cli()
        .args(["workspace", r#"{"action":{"canvas":{"close":2}}}"#])
        .output()?;
    assert!(
        close.status.success(),
        "{}",
        String::from_utf8_lossy(&close.stderr)
    );
    let search = cli().args(["search", r#"{"query":"review"}"#]).output()?;
    assert!(
        search.status.success(),
        "{}",
        String::from_utf8_lossy(&search.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&search.stdout)?["matches"][0]["id"],
        created["id"]
    );
    let state: Value = serde_json::from_str(&http(port, api, auth, &json!({"op":"read"}))?.1)?;
    assert_eq!(state["settings"]["defaults"]["pins"], json!(["Arrow"]));

    let named = invoke(
        "board_name_element",
        json!({"id":created["id"],"name":"box"}),
    )?;
    assert_eq!(named["isError"], false);
    let attached = stdio(
        cli().args(["mcp", "--connect"]),
        &[
            tool(1, "board_search", json!({"query":"@box"})),
            tool(2, "board_label", json!({"id":"@box","text":"Shared"})),
            tool(3, "board_projection", json!({"action":"status"})),
            tool(4, "board_screenshot", json!({})),
        ],
    )?;
    assert_eq!(
        attached[0]["result"]["structuredContent"]["matches"][0]["id"],
        created["id"]
    );
    assert_eq!(attached[1]["result"]["isError"], false);
    assert_eq!(
        attached[2]["result"]["structuredContent"]["projection"],
        "unavailable"
    );
    assert_eq!(
        invoke("board_read", json!({}))?["structuredContent"]["elements"][0]["text"],
        "Shared"
    );
    let denied = stdio(
        cli()
            .env_remove("E6PAINT_API_TOKEN")
            .args(["mcp", "--connect"]),
        &[tool(1, "board_read", json!({}))],
    )?;
    assert_eq!(denied[0]["result"]["isError"], true);
    let shot = json!({"op":"screenshot"});
    let (status, body) = http(port, api, auth, &shot)?;
    assert_eq!(status, 200);
    let shot: Value = serde_json::from_str(&body)?;
    assert_eq!(shot["scope"], "viewport");
    assert_eq!(attached[3]["result"]["content"][0]["data"], shot["base64"]);
    let bytes = STANDARD.decode(shot["base64"].as_str().ok_or("No image")?)?;
    let image = image::load_from_memory(&bytes)?;
    assert_eq!((image.width(), image.height()), (1280, 800));
    let out = cli().args(["screenshot", "-"]).output()?;
    assert!(out.status.success());
    assert_eq!(out.stdout, bytes);
    for (name, args) in [
        ("board_command", json!({"op":"screenshot"})),
        ("board_screenshot", json!({})),
    ] {
        let result = invoke(name, args)?;
        assert_eq!(result["isError"], false);
        assert_eq!(result["content"][0]["type"], "image");
        assert_eq!(result["content"][0]["mimeType"], "image/png");
        assert_eq!(result["content"][0]["data"], shot["base64"]);
        assert!(result["structuredContent"].get("base64").is_none());
        assert_eq!(result["structuredContent"]["world"], shot["world"]);
    }
    assert_eq!(
        invoke("board_screenshot", json!({"scope":"editor"}))?["isError"],
        true
    );
    assert_eq!(
        invoke("board_export", json!({"format":"png"}))?["content"][0]["type"],
        "image"
    );
    let template = invoke("board_insert_template", json!({"template":"Cutscene"}))?;
    let id = template["structuredContent"]["frames"][0].clone();
    let rename = invoke(
        "board_deck",
        json!({"action":{"kind":"rename","slide":id,"name":"Sunrise"}}),
    )?;
    assert_eq!(rename["isError"], false);
    let presentations = invoke("board_presentations", json!({}))?;
    assert_eq!(
        presentations["structuredContent"]["presentations"][0]["name"],
        "Sunrise"
    );
    let decks = cli().arg("presentations").arg("{}").output()?;
    assert!(
        decks.status.success(),
        "{}",
        String::from_utf8_lossy(&decks.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&decks.stdout)?,
        presentations["structuredContent"]
    );
    let inventory = invoke("board_scenes", json!({}))?;
    assert_eq!(inventory["structuredContent"]["scripts"], 1);
    let list = cli().arg("scenes").arg("{}").output()?;
    assert!(
        list.status.success(),
        "{}",
        String::from_utf8_lossy(&list.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&list.stdout)?,
        inventory["structuredContent"]
    );
    let script = format!("frame {id}\ncamera\nat 2000 4 360 0 0 linear");
    let checked = invoke("board_check_script", json!({"id":id,"source":script}))?;
    assert_eq!(checked["structuredContent"]["duration_ms"], 2000);
    let save = cli()
        .arg("set_script")
        .arg(json!({"id":id,"source":script}).to_string())
        .output()?;
    assert!(
        save.status.success(),
        "{}",
        String::from_utf8_lossy(&save.stderr)
    );
    let preview = invoke(
        "board_preview_script",
        json!({"source":script,"time_ms":1000}),
    )?;
    assert_eq!(preview["isError"], false);
    let now: Value = serde_json::from_str(&http(port, api, auth, &read)?.1)?;
    assert_eq!(now["presentation"]["rotation"], 180.);
    assert_eq!(now["presentation"]["animation"]["playing"], false);
    assert_eq!(
        invoke("board_screenshot", json!({}))?["content"][0]["type"],
        "image"
    );
    let draft = script.replace("360", "90");
    let rehearsal = invoke("board_rehearse_script", json!({"source":draft}))?;
    assert_eq!(rehearsal["isError"], false);
    let response: Value = serde_json::from_str(&http(port, api, auth, &read)?.1)?;
    assert_eq!(response["presentation"]["rotation"], 45.);
    assert_eq!(response["authoring"]["rehearsal_script"], draft);

    let edit = cli()
        .arg("edit_presentation")
        .arg(r#"{"editor":"code"}"#)
        .output()?;
    assert!(
        edit.status.success(),
        "{}",
        String::from_utf8_lossy(&edit.stderr)
    );
    let editing: Value = serde_json::from_slice(&edit.stdout)?;
    assert_eq!(editing["id"], id);
    assert_eq!(editing["authoring"]["animation_editor"]["source"], script);
    let save = invoke("board_set_script", json!({"id":id,"source":draft}))?;
    assert_eq!(save["isError"], false);
    let saved: Value =
        serde_json::from_str(&http(port, api, auth, &json!({"op":"get_script", "id":id}))?.1)?;
    assert_eq!(saved["script"], draft);
    for op in [
        "board_create_animation",
        "board_create_presentation",
        "board_create_shader",
    ] {
        let created = invoke(op, json!({}))?;
        assert_eq!(created["isError"], false, "{created}");
    }
    let area = invoke("board_work_area", json!({}))?;
    let list = cli().arg("work_area").output()?;
    assert!(
        list.status.success(),
        "{}",
        String::from_utf8_lossy(&list.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&list.stdout)?,
        area["structuredContent"]
    );
    assert_eq!(area["structuredContent"]["shaders"][0]["kind"], "fill");
    Ok(())
}

fn stdio(cmd: &mut Command, requests: &[Value]) -> TestResult<Vec<Value>> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    {
        let mut input = child.stdin.take().ok_or("No MCP input")?;
        for request in requests {
            writeln!(input, "{request}")?;
        }
    }
    let output = child.wait_with_output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::str::from_utf8(&output.stdout)?;
    let replies: Vec<Value> = text
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    assert_eq!(
        replies.len(),
        requests.iter().filter(|r| r.get("id").is_some()).count()
    );
    Ok(replies)
}

fn tool(id: u32, name: &str, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{
        "_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}},
        "name":name,"arguments":args
    }})
}

#[test]
fn stdio_runs_named_scripts_and_returns_png_without_a_listener() -> TestResult<()> {
    let mut discover = tool(1, "board_read", json!({}));
    discover["method"] = json!("server/discover");
    let bounds = json!({"min":{"x":0,"y":0},"max":{"x":180,"y":120}});
    let source = "frame @sky\nobject @sun\nafter 900 1 0 0 -0.2";
    let mut bad = discover.clone();
    bad["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!("unknown");
    let replies = stdio(
        Command::new(BIN)
            .env_remove("E6PAINT_BOARD_DIR")
            .env("E6PAINT_PORT", "unused")
            .arg("mcp"),
        &[
            discover,
            tool(
                2,
                "board_create",
                json!({"name":"sky","kind":"Frame","bounds":bounds}),
            ),
            tool(
                3,
                "board_create",
                json!({"name":"@sun","kind":"Ellipse","bounds":bounds}),
            ),
            tool(
                4,
                "board_create",
                json!({"name":"@sun","kind":"Rect","bounds":bounds}),
            ),
            tool(5, "board_set_script", json!({"id":"@sky","source":source})),
            tool(6, "board_get_script", json!({"id":"@sky"})),
            tool(
                7,
                "board_preview_script",
                json!({"source":source,"time_ms":450}),
            ),
            tool(8, "board_screenshot", json!({})),
            tool(9, "board_read", json!({})),
            bad,
        ],
    )?;
    assert_eq!(replies[0]["result"]["supportedVersions"][0], "2026-07-28");
    assert_eq!(
        replies[2]["result"]["structuredContent"]["reference"],
        "@sun"
    );
    assert_eq!(replies[3]["result"]["isError"], true);
    assert_eq!(
        replies[5]["result"]["structuredContent"]["named_script"],
        source
    );
    assert_eq!(replies[6]["result"]["isError"], false);
    assert_eq!(replies[7]["result"]["content"][0]["type"], "image");
    let state = &replies[8]["result"]["structuredContent"];
    assert_eq!(state["elements"].as_array().ok_or("elements")?.len(), 2);
    assert_eq!(state["presentation"]["animation"]["time_ms"], 450);
    assert_eq!(replies[9]["error"]["code"], -32022);
    Ok(())
}

#[test]
fn stdio_handshake_clients_share_the_same_tools() -> TestResult<()> {
    let replies = stdio(
        Command::new(BIN).env_remove("E6PAINT_BOARD_DIR").arg("mcp"),
        &[
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"editor","version":"1"}}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"board_read","arguments":{}}}),
        ],
    )?;
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-11-25");
    assert!(replies[1]["result"].get("resultType").is_none());
    assert_eq!(
        replies[1]["result"]["tools"],
        serde_json::from_slice::<Value>(&Command::new(BIN).arg("tools").output()?.stdout)?
    );
    assert_eq!(
        replies[2]["result"]["structuredContent"]["elements"],
        json!([])
    );
    Ok(())
}

#[test]
fn setup_guide_runs_as_written() -> TestResult<()> {
    let mut requests = Vec::new();
    for row in include_str!("../../../MCP.md")
        .lines()
        .filter(|s| s.starts_with("| `board_"))
    {
        let (name, args) = row
            .strip_prefix("| `")
            .and_then(|s| s.strip_suffix("` |"))
            .and_then(|s| s.split_once("` | `"))
            .ok_or("Malformed setup example")?;
        requests.push(tool(
            u32::try_from(requests.len())?,
            name,
            serde_json::from_str(args)?,
        ));
    }
    let results = stdio(
        Command::new(BIN).env_remove("E6PAINT_BOARD_DIR").arg("mcp"),
        &requests,
    )?;
    let mut image = false;
    for (request, response) in requests.iter().zip(results) {
        let result = &response["result"];
        assert_eq!(result["isError"], false, "{request}: {response}");
        if request["params"]["name"] == "board_screenshot" {
            let png = result["content"][0]["data"]
                .as_str()
                .ok_or("No screenshot")?;
            image = STANDARD.decode(png)?.starts_with(b"\x89PNG");
        }
    }
    assert!(image);
    Ok(())
}

#[test]
fn public_mcp_requires_account_login_instead_of_opening_a_private_board() -> TestResult<()> {
    let dir = tempfile::tempdir()?;
    let result = stdio(
        Command::new(BIN)
            .env("E6PAINT_CREDENTIALS_DIR", dir.path().join("credentials"))
            .env("E6PAINT_CONFIG_FILE", dir.path().join("nonexistent"))
            .env("E6PAINT_PORT", "unused")
            .args(["mcp", "--public"]),
        &[tool(1, "board_read", json!({}))],
    )?;
    assert_eq!(result[0]["result"]["isError"], true);
    assert!(
        result[0]["result"]["content"][0]["text"]
            .as_str()
            .is_some_and(|s| s.contains("--public login"))
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_instance_logs_in_refreshes_and_reads_the_remote_board() -> TestResult<()> {
    use axum::{
        Json, Router,
        http::{HeaderMap, StatusCode},
        routing::{get, post},
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let origin = format!("http://{}", listener.local_addr()?);
    let discovery = json!({
        "issuer":format!("{origin}/tenant"),
        "authorization_endpoint":format!("{origin}/authorize"),
        "token_endpoint":format!("{origin}/token"),
        "device_authorization_endpoint":format!("{origin}/device")
    });
    let device = json!({"device_code":"test","user_code":"TEST","verification_uri":format!("{origin}/verify"),"interval":1,"expires_in":30});
    let app=Router::new()
        .route("/tenant/.well-known/openid-configuration",get(move ||async {Json(discovery)}))
        .route("/device",post(move ||async {Json(device)}))
        .route("/token",post(|body:String|async move{
            if body.contains("grant_type=refresh_token") && body.contains("refresh_token=renew") {
                Json(json!({"token_type":"Bearer","access_token":"current","expires_in":300}))
            } else {
                Json(json!({"token_type":"Bearer","access_token":"initial","refresh_token":"renew","expires_in":5}))
            }
        }))
        .route("/api/v1/account/session",get(|h:HeaderMap|async move {
            if h.get("authorization").is_some_and(|v|v=="Bearer initial") { Ok(Json(json!({"subject":"tester"}))) } else { Err(StatusCode::UNAUTHORIZED) }
        }))
        .route("/api/v1/account/command",post(|h:HeaderMap,Json(input):Json<Value>|async move {
            if h.get("authorization").is_some_and(|v|v=="Bearer current") && input["op"]=="read" {
                Ok(Json(json!({"title":"Saved on remote"})))
            } else { Err(StatusCode::UNAUTHORIZED) }
        }));
    let server = tokio::spawn(axum::serve(listener, app).into_future());
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        format!(
            r#"default_instance="work"
[instances.work]
kind="server"
url="{origin}"
[instances.work.oauth]
issuer="{origin}/tenant"
client_id="test-client"
"#
        ),
    )?;
    let adapter = || {
        let mut cmd = Command::new(BIN);
        cmd.env("E6PAINT_CONFIG_FILE", &path)
            .env("E6PAINT_CREDENTIALS_DIR", dir.path().join("credentials"))
            .env("E6PAINT_API_TOKEN", "unrelated-local-host")
            .args(["mcp", "--instance", "work"]);
        cmd
    };
    let login = adapter().args(["login", "--device-code"]).output()?;
    assert!(
        login.status.success(),
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );
    let replies = stdio(&mut adapter(), &[tool(1, "board_read", json!({}))])?;
    server.abort();
    assert_eq!(
        replies[0]["result"]["structuredContent"]["title"], "Saved on remote",
        "{replies:?}"
    );
    Ok(())
}
