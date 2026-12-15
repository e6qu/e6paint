//! Exercise the real network and CLI boundaries against one isolated board.
#![cfg(not(target_arch = "wasm32"))]

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::{Child, Command},
    time::{Duration, Instant},
};

const BIN: &str = env!("CARGO_BIN_EXE_e6-app");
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
    let (method, payload) = if path.ends_with("schema") {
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
    let (_, discover) = rpc(&req, "")?;
    assert_eq!(discover["result"]["supportedVersions"][0], "2026-07-28");
    req["method"] = json!("tools/list");
    let (_, tools) = rpc(&req, "")?;
    assert_eq!(tools["result"]["tools"][0]["inputSchema"], schema);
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

    let shot = json!({"op":"screenshot"});
    let (status, body) = http(port, api, auth, &shot)?;
    assert_eq!(status, 200);
    let shot: Value = serde_json::from_str(&body)?;
    assert_eq!(shot["scope"], "viewport");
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
    Ok(())
}
