# Connect an agent to e6paint

Start with the **private board** to try scripting and screenshots. Choose
**shared board** to see edits in the desktop app or a local browser tab.
The two modes use separate boards unless you explicitly connect to a host.

Build the native executable from the repository root with the project's
[Rust toolchain and build prerequisites](README.md#quick-start). Run these
commands in a macOS or Linux shell.

```sh
cargo build --locked -p e6-app
target/debug/e6-app mcp --help
```

## Private board in Codex

Register the absolute executable path from the repository root.

```sh
codex mcp add e6paint -- "$PWD/target/debug/e6-app" mcp
codex mcp get e6paint
```

Open a new Codex session and check the server in `/mcp`. The client starts
e6paint on demand over standard input and output. No browser, API token,
port or separate server is needed. Running `e6-app mcp` by hand waits for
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
      "command": "/absolute/path/to/e6paint/target/debug/e6-app",
      "args": ["mcp"]
    }
  }
}
```

## Shared board in Codex

Use this **instead of the private registration**. If you already registered
the private server under this name, remove that entry first with
`codex mcp remove e6paint`.

From the repository root, start a local host and register its Streamable
HTTP endpoint. The following example launches the desktop editor. Run
Codex from the same shell so it inherits the same token.

```sh
export E6PAINT_API_TOKEN="$(openssl rand -hex 32)"
target/debug/e6-app --api &
codex mcp add e6paint --url http://127.0.0.1:7456/mcp --bearer-token-env-var E6PAINT_API_TOKEN
target/debug/e6-app read
codex
```

Wait for the host to report that it is listening before running `read`.
The configuration stores the token variable's name. If the host restarts
with a new token, restart the client with the same value. Keep the token
out of chat, URLs, source control and logs. A connected client can edit,
export, reset the board and obtain available room links.

Choose **one** host on a port. Replace the desktop launch line above
with the desired host command.

| Command | What the agent controls |
| --- | --- |
| `target/debug/e6-app --api` | Desktop editor, including its selection and camera |
| `target/debug/e6-app serve` | Shared headless board with no desktop window |
| `target/debug/e6-app bridge` | A local browser tab after [explicit attachment](API.md#connect-a-local-web-board) |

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
| `board_set_script` | `{"id":"@sky","source":"frame @sky\nobject @sun\nafter 2000 1 0 0 -0.4"}` |
| `board_get_script` | `{"id":"@sky"}` |
| `board_preview_script` | `{"source":"frame @sky\nobject @sun\nafter 2000 1 0 0 -0.4","time_ms":1000}` |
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
includes gestures, diagrams, templates, decks, scripts, lessons and export.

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
