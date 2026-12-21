# Connect an agent to e6paint

[Private board](#private-board-in-codex) · [Shared board](#shared-board-in-codex) · [Test a connection](#verify-the-connection) · [Troubleshooting](#troubleshooting)

Choose how your Model Context Protocol (MCP) client reaches a board.

| Goal | Connection |
| --- | --- |
| Give the agent its own board | Start `e6paint-mcp` over stdio. |
| See edits in the CLI, desktop app or a local browser | Connect to the running host at `http://127.0.0.1:7456/mcp`. |
| Share a host with a stdio-only client | Start `e6paint-mcp --connect` with the host's token and port. |

Download the dedicated executable from the [release archives](docs/releases.md)
or build it with the project's [build prerequisites](CONTRIBUTING.md#prerequisites).
The following commands use a macOS or Linux shell.

```sh
cargo build --locked -p e6-app --features native-tools --bins
target/debug/e6paint-mcp --help
```

## Private board in Codex

Register the absolute executable path from the repository root.

```sh
codex mcp add e6paint -- "$PWD/target/debug/e6paint-mcp"
codex mcp get e6paint
```

Open a new Codex session and check the server in `/mcp`. The client starts
e6paint on demand over standard input and output. No browser, API token,
port or separate server is needed. Running `e6paint-mcp` by hand waits for
a JSON-RPC message on stdin.

Each process owns one board. By default it disappears when the process
exits. To keep it, set `E6PAINT_BOARD_DIR` to an absolute, dedicated
directory in the server configuration. Use a single writer per directory.
Use a shared host when several clients need to see the same changes.

### Other local clients

For clients using an `mcpServers` JSON configuration, replace the path with
the absolute path to the executable you built. Use the same command and
arguments in clients with a graphical stdio setup screen.

```json
{
  "mcpServers": {
    "e6paint": {
      "command": "/absolute/path/to/e6paint-mcp",
      "args": []
    }
  }
}
```

## Shared board in Codex

If you already registered a private server under this name, remove that entry with
`codex mcp remove e6paint`.

From the repository root, start a local host and register its Streamable
HTTP endpoint. The following example launches the desktop editor. Run
Codex from the same shell so it inherits the same token.

```sh
export E6PAINT_API_TOKEN="$(openssl rand -hex 32)"
target/debug/e6-app --api &
```

When the host reports that it is listening, verify access and start Codex.

```sh
target/debug/e6paint-cli read
codex mcp add e6paint --url http://127.0.0.1:7456/mcp --bearer-token-env-var E6PAINT_API_TOKEN
codex
```

The configuration stores the token variable's name. If the host restarts
with a new token, restart the client with the same value. Keep the token
out of chat, URLs, source control and logs. A connected client can edit,
export, reset the board and obtain available room links.

Run one host per port. Choose the launch command for your board.

| Command | What the agent controls |
| --- | --- |
| `target/debug/e6-app --api` | Desktop editor, including its selection and camera |
| `target/debug/e6paint-cli serve` | Shared headless board with no desktop window |
| `target/debug/e6paint-cli bridge` | A local browser tab after [explicit attachment](API.md#connect-a-local-web-board) |

The bridge needs a token. Run `make run-web` in another terminal and open
the local URL it prints. In that trusted tab's developer console, run
`const disconnect = await window.e6paint.attach(7456, prompt("API token"))`
and enter the host token. Call `disconnect()` to detach. A hosted Pages
demo cannot attach to the loopback bridge. Only the browser host supports
the display picker. The presenter chooses the actual device.

For a client limited to stdio, launch the absolute executable with
`["mcp", "--connect"]` and supply the running host's
`E6PAINT_API_TOKEN` and optional `E6PAINT_PORT` through the client's
server environment. This adapter forwards commands to the existing host.
It reports an error if that host is missing or refuses access.

## Edit a demo presentation

Use `board_scenes` to find slides and clickable objects, and `board_get_script`
or `board_get_appearance` to inspect their authored values.
`board_rehearse_script` and `board_rehearse_appearance` update playback.
Call `board_edit_presentation` to return to the board and focus the target.
On a live host, its `editor` option opens code, motion, or fill controls.
Use `board_set_script`, `board_set_button`, or `board_set_appearance`
to commit edits. For an attached temporary browser demo, editing a
presentation or calling `board_keep_demo_copy` creates a persistent copy
on that device. [Presentation operations](API.md#edit-a-running-presentation)

To move an editable board between hosts, call `board_export` with
`{"format":"snapshot"}`. Pass its base64 data to `board_open_board` with
`"confirm":true` to replace the destination's local board. Use `board_image`
with base64 PNG or JPEG data to add a picture. [Board commands](API.md#draw-and-present)

## Verify the connection

Try this prompt on a private board.

> Use e6paint to create a frame named @sky with a yellow circle named @sun
> inside it. Animate the sun rising over two seconds. Show me a screenshot
> at one second and read back the saved script.

An agent can make the following calls in sequence. The second column
contains the exact tool arguments. Use fresh names on an existing board.

| Tool | Arguments |
| --- | --- |
| `board_create` | `{"kind":"Frame","name":"sky","bounds":{"min":{"x":0,"y":0},"max":{"x":960,"y":540}},"fill":4280624723}` |
| `board_create` | `{"kind":"Ellipse","name":"sun","bounds":{"min":{"x":400,"y":310},"max":{"x":560,"y":470}},"fill":4294950212}` |
| `board_set_script` | `{"id":"@sky","source":"frame id=@sky\nobject id=@sun\nafter ms=2000 y=-0.4"}` |
| `board_get_script` | `{"id":"@sky"}` |
| `board_preview_script` | `{"source":"frame id=@sky\nobject id=@sun\nafter ms=2000 y=-0.4","time_ms":1000}` |
| `board_screenshot` | `{"scope":"viewport"}` |
| `board_toolbar` | `{"command":"ExitPresentation"}` |

The screenshot is a PNG image block. Use `scope: "editor"` on a live
host to include controls. Use `board_hit_test` with `screen: true` to
resolve a point in the screenshot. `board_search` finds layers by text
or reference. `board_read` returns the full board state.

For every operation, `board_<op>` takes the fields you pass to
`e6-app <op>`. HTTP clients add `"op":"<op>"` to the same fields and POST
to `/api/v1/command`. Inspect the complete catalog with `e6-app tools`
or one operation with `e6-app create --help`. The [API reference](API.md)
covers drawing, presentations, scripts, lessons and export. See the
[CLI example](README.md#cli) to edit the same board from a terminal.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Tools missing | Confirm the absolute binary path and arguments with `codex mcp get e6paint`. Rebuild after upgrading, then restart the client. |
| Wrong board | A private stdio process has its own document. Use HTTP or `mcp --connect` for the live board. |
| Connection refused | Check the host process and port. Set `E6PAINT_PORT` on both ends and update the URL for a custom port. |
| HTTP 401 | Ensure the host and client inherit the same token. |
| No browser attached | Open the local web app and run the attachment command in the intended tab. |
| Editor capture unavailable | Use viewport capture in headless mode, or start a desktop or browser host. |
| Changes vanished after restart | Use a dedicated board directory for persistence. The process lifetime determines the lifetime of an in-memory board. |

To remove the Codex entry, run `codex mcp remove e6paint`. Stop any
separately launched host when finished. Removing a registration leaves
saved board files in place.

## Protocol and documentation

The server supports [MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)
over [stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)
and [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http).
Modern clients send metadata on each request. Handshake clients can use
[2025-06-18](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports)
or [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle).
HTTP keeps no protocol session ID. See [Codex MCP configuration](https://developers.openai.com/codex/mcp/)
and the [raw HTTP example](API.md#stateless-mcp).

The server supplies four Markdown resources, `e6paint://docs/setup`,
`e6paint://docs/api`, `e6paint://docs/animation` and `e6paint://docs/tutorial`.
Read the same guides with `e6-app guide setup` or `GET /api/v1/guides/setup`,
substituting any of the four guide names.
