# Connect an agent to e6paint

| Board | Connection | State |
| --- | --- | --- |
| [Guest](#guest-board-without-sign-in) | Private link, Streamable HTTP | One hosted guest board |
| [Account](#saved-account-board-with-oauth) | Shauth OAuth, Streamable HTTP | Latest saved revision |
| [Local](#optional-local-modes) | stdio or authenticated loopback HTTP | Private process or running host |

[Implementation map](#how-mcp-works) · [Test the connection](#verify-the-connection) · [Troubleshooting](#troubleshooting)

## Guest board without sign-in

1. Open [Guest mode](https://paint.dev.e6qu.dev/#guest) and select **Create guest board**.
2. In **Guest**, choose **Copy Codex command** or **Copy MCP URL** for another Streamable HTTP client. Disable OAuth for that URL.
3. Ask the agent to call `board_read`. Reload the editor to see saved changes.

- **Copy board link** opens the same board on another device. Anyone with either link can change or delete it.
- After 15 idle minutes the active slot is released. Reopen the link to resume.
- Capacity is 10 active and 100 saved. At capacity, a guest must delete a board to free a saved slot.
- [GitHub Pages](https://e6qu.github.io/e6paint/#guest) stores boards in browser IndexedDB only. Export before switching devices.

## Saved account board with OAuth

Use an existing MCP client. Hosted access requires no local e6paint installation or API key.

Open [AI setup](https://paint.dev.e6qu.dev/#ai) or jump straight to
[Codex](https://paint.dev.e6qu.dev/#ai/codex),
[Claude Code](https://paint.dev.e6qu.dev/#ai/claude),
[Pi](https://paint.dev.e6qu.dev/#ai/pi) or
[OpenCode 2](https://paint.dev.e6qu.dev/#ai/opencode) to copy the instructions.

1. Choose one setup below. The client provides a sign-in link.
2. Open that link on the same computer, sign in with Shauth and approve
   access to read and change your saved board. Never paste tokens into chat.
3. Return to your agent and ask it to call `board_read` on `e6paint-cloud`.
   In the editor, use **Account → Download saved board**, then **Open board**
   to load the result. Save local edits first. The live canvas stays separate.

If discovery returns 404, the host has not enabled account MCP. Installing
a local executable will not enable the hosted endpoint.

### Server URL

Choose Streamable HTTP and OAuth in your client. If asked, use client ID e6paint-mcp and scope e6paint.mcp.

```text
https://paint.dev.e6qu.dev/api/v1/account/mcp
```

### Codex

Paste into your terminal. Codex prints the authorization link. To sign in again, run `codex -c mcp_oauth_callback_port=17653 mcp login e6paint-cloud`.

```sh
codex -c mcp_oauth_callback_port=17653 mcp add e6paint-cloud --url https://paint.dev.e6qu.dev/api/v1/account/mcp --oauth-client-id e6paint-mcp
```

### Claude Code

Paste into your terminal. In Claude Code, open /mcp, select e6paint-cloud and choose Authenticate.

```sh
claude mcp add --scope user --transport http --client-id e6paint-mcp --callback-port 17654 e6paint-cloud https://paint.dev.e6qu.dev/api/v1/account/mcp
```

### Pi

Paste both lines into your terminal. Pi prints the authorization link.

```sh
pi mcp add e6paint-cloud --url https://paint.dev.e6qu.dev/api/v1/account/mcp --oauth-client-id e6paint-mcp --oauth-callback-port 17653
pi mcp login e6paint-cloud
```

### OpenCode 2

Create opencode.jsonc with this block or merge the server entry into your existing config. Then run `opencode mcp auth --standalone e6paint-cloud`.

```json
{"mcp":{"servers":{"e6paint-cloud":{"type":"remote","url":"https://paint.dev.e6qu.dev/api/v1/account/mcp","oauth":{"client_id":"e6paint-mcp","scope":"e6paint.mcp","redirect_uri":"http://127.0.0.1:17655/callback"}}}}}
```

## Saved board behavior

- Each call loads your saved revision. Download and open it to refresh the live canvas. Save local edits first.
- A concurrent save rejects the write. Read again before retrying.
- Use IDs or names across calls. Keep selection-dependent steps in one macro. Undo history and selection are request-local.
- Editor capture and interactive controls require a live host. [Operator configuration](deploy/README.md#account-mcp-over-oauth)

## Desktop connections

**Sync safety** — avoid board sync on v1.3.0. Independently allocated element IDs can collide. Update both sides before syncing. Pair with a fresh empty destination, then keep using those linked copies. A conflicting history is refused before import.

- Extract the complete desktop archive. **Start local server** runs the bundled SQLite server on loopback, normally port 7457. Its independent board persists in `desktop-server.db` under the local application data directory. The desktop generates a fresh server credential per launch. **Stop local server** or exit to stop the child process.
- **Install desktop MCP in coding agents** detects Claude Code, Codex, OpenCode 2 and Pi. Enable the desktop listener and choose an agent to register `e6paint-desktop` for the current user. Review the displayed executable path before installing. Restart the agent to read the new entry.
- Agent registration targets the open canvas. Keep the desktop listener running. Token-protected listeners require manual credential configuration.

- Open **Servers and MCP** from the desktop share icon. Enable the loopback API or launch with `--api`. Local clients can edit the board. Set `E6PAINT_API_TOKEN` before launch to require a bearer token.
- The toolbar highlights successful MCP traffic for a minute. The panel shows time since the last request. HTTP is stateless and cannot report a persistent client count.
- Use **public** for the hosted service or **Add server** for another origin. Profiles share the CLI configuration. For OAuth, use the registered issuer and public client ID with the CLI callback port 17652.
- For a local server listening on `http://127.0.0.1:7456`, leave the desktop listener off or choose a separate desktop port. Launch the desktop with the server’s `E6PAINT_API_TOKEN`.
- **Sign in with OAuth** opens the browser. **Connect** checks read access. **Sync both ways now** exchanges the full edit history with the selected server’s automation board. Repeat after further changes. Disconnect clears the active selection’s connection status and keeps saved credentials.

## Optional local modes

### Private board

The standalone stdio adapter owns a private board for the life of its
process. Set `E6PAINT_BOARD_DIR` to a dedicated directory for persistence.

## Shared board

If you already registered a private server under this name, remove that entry with
`codex mcp remove e6paint`.

With the editor and CLI on your path, start a local host and register its
Streamable HTTP endpoint. Start Codex from the same shell to share the token.

```sh
export E6PAINT_API_TOKEN="$(openssl rand -hex 32)"
e6paint-desktop --api &
```

When the host reports that it is listening, verify access and start Codex.

```sh
e6paint-cli read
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
| `e6paint-desktop --api` | Desktop editor, including its selection and camera |
| `e6paint-server serve` | Persistent server board in SQLite |
| `e6paint-server serve --browser-board` | [A tab on the server website after explicit attachment](deploy/README.md#automate-a-browser-board) |
| `e6paint-cli serve` | Shared headless board |
| `e6paint-cli bridge` | A local browser tab after [explicit attachment](API.md#connect-a-local-web-board) |

With the packaged server, use the same `/mcp` endpoint or register the
`e6paint-server mcp --connect` stdio command with the server's port and token.

The bridge needs a token. Run `make run-web` in another terminal and open
the local URL it prints. In that trusted tab's developer console, run
`const disconnect = await window.e6paint.attach(7456, prompt("API token"))`
and enter the host token. Call `disconnect()` to detach. A hosted Pages
demo cannot attach to the loopback bridge. Only the browser host supports
the display picker. The presenter chooses the actual device.

To share the host over stdio, launch the absolute path to `e6paint-mcp`
with `["--connect"]` and supply the running host's
`E6PAINT_API_TOKEN` and optional `E6PAINT_PORT` through the client's
server environment. This adapter forwards commands to the existing host.
It reports an error if that host is missing or refuses access.

## Inspect or control the workspace

| Task | Tools and arguments |
| --- | --- |
| Inspect tabs and panels | `board_read` |
| Open a view | `board_workspace` with `{"action":{"canvas":"new"}}` |
| Open the code inspector | `board_workspace` with `{"action":{"window":{"name":"code","state":"open"}}}` |
| Find scenes and shaders | `board_work_area`, `board_scenes`, `board_get_workspace_source` |
| Export editable JSON | `board_export` with `{"format":"json"}` |

The Actions log and REPL transcripts stay private. [Workspace operations](API.md#workspace-control)

## Edit a demo presentation

- **Create** — call `board_create_presentation`, `board_create_animation`, `board_create_shader` or `board_create_mandelbrot` with `{}`.
- **Inspect** — find owners with `board_work_area`, then read `board_get_script` or `board_get_appearance`.
- **Preview** — use `board_rehearse_script` or `board_rehearse_appearance`. Return with `board_edit_presentation`.
- **Commit** — use `board_set_script`, `board_set_button` or `board_set_appearance`. Editing an attached browser demo or calling `board_keep_demo_copy` saves a local copy.

[Presentation operations](API.md#edit-a-running-presentation) · [Macros](API.md#macros) · [Curves and effects](API.md#curves-erasing-and-stroke-effects) · [Projects](API.md#projects-and-scheduling)

Equivalent CLI examples for a connected host

```sh
e6paint-cli create_presentation '{"name":"Orbit"}'
e6paint-cli create_animation '{"name":"Moonrise"}'
e6paint-cli create_shader '{"name":"Horizon","gradient":{"from":4283647703,"to":4280864700}}'
e6paint-cli work_area
```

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

For example, `board_create` takes the fields you pass to
`e6paint-cli create`. HTTP clients add `"op":"create"` to the same fields and POST
to `/api/v1/command`. Inspect the catalog with `e6paint-cli tools` or
one operation with `e6paint-cli create --help`. The [API reference](API.md)
covers drawing, presentations, scripts, lessons and export. See the
[CLI example](README.md#cli) to edit the same board from a terminal.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Tools missing | Check your [registration](docs/releases.md#connect-an-agent) and sign in again. |
| Wrong board | A private stdio process has its own document. Use HTTP or `e6paint-mcp --connect` for the live board. |
| Connection refused | Check the host process and port. Set `E6PAINT_PORT` on both ends and update the URL for a custom port. |
| HTTP 401 | Follow the OAuth prompt for the hosted board. For loopback, check the local API token. |
| No browser attached | Open the local web app and run the attachment command in the intended tab. |
| Editor capture unavailable | Use viewport capture in headless mode, or start a desktop or browser host. |
| Changes vanished after restart | Use a dedicated board directory for persistence. The process lifetime determines the lifetime of an in-memory board. |

To remove the Codex entry, run `codex mcp remove e6paint`. Stop any
separately launched host when finished. Removing a registration leaves
saved board files in place.

## How MCP works

e6paint implements MCP directly in Rust. Axum and Tokio serve HTTP. Serde JSON handles JSON-RPC 2.0. Schemars generates the tool inputs. There is no MCP SDK dependency.

```mermaid
flowchart LR
    Command[BoardCommand enum] --> Schema[Schemars JSON Schema]
    Schema --> Catalog[Tool catalog]
    Catalog --> Named[board_create and other named tools]
    Catalog --> Generic[board_command with op]
    Named --> Execute[BoardApi.execute]
    Generic --> Execute
    CLI[CLI and HTTP commands] --> Execute
```

- [BoardCommand and execution](crates/app/src/app/api.rs) define operations and their behavior.
- [Schema generation](crates/app/src/server.rs) and [tool catalog](crates/app/src/server/tools.rs) turn each command variant into a named tool. For example, `board_read` takes `{}` and `board_command` takes `{"op":"read"}`.
- [RPC dispatch](crates/app/src/server/rpc.rs) handles protocol validation, discovery, `tools/list` and `tools/call`. [stdio](crates/app/src/server/stdio.rs) and [Streamable HTTP](crates/app/src/server.rs) share it.

```mermaid
sequenceDiagram
    participant C as MCP client
    participant A as Account API
    participant S as Shauth
    C->>A: Request without a bearer token
    A-->>C: 401 with resource metadata
    C->>S: Open browser for sign-in and consent
    S-->>C: Authorization code
    C->>S: Exchange code for token
    S-->>C: Access token
    C->>A: tools/call with bearer token
    A->>A: Check access and load caller's board
    A->>A: Execute and conditionally save edits
    A-->>C: Tool result or revision conflict
```

- [Account handler](crates/server/src/account_api.rs) requires the account resource and `e6paint.mcp` scope.
- [Guest handler](crates/server/src/guest.rs) resolves a single board by UUID. Treat the URL as a secret.
- [Integration tests](crates/app/tests/interfaces.rs) exercise discovery and run the tool table above.

## Protocol and documentation

The server supports [MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)
over [stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)
and [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http).
Modern clients send metadata on each request. Handshake clients can use
[2025-06-18](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports)
or [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle).
HTTP keeps no protocol session ID. See [Codex MCP configuration](https://developers.openai.com/codex/mcp/)
and the [raw HTTP example](API.md#stateless-mcp).

The server exposes `setup`, `api`, `animation`, `tutorial`, and `skill`
under `e6paint://docs/`. Read the same content with `e6paint-cli guide setup`
or `GET /api/v1/guides/setup`, substituting the guide name.

The [E6Paint skill](.agents/skills/e6paint/SKILL.md) describes how to inspect,
edit, and export a board safely. Codex, OpenCode, and Pi discover it in
`.agents/skills/e6paint`. Claude Code loads the same file through
`.claude/skills/e6paint`. If your checkout stores symlinks as text, copy the
skill directory to `.claude/skills/e6paint`.

[Install a release](docs/releases.md) · [API reference](API.md) · [All guides](README.md#pick-a-guide)
