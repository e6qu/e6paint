# Connect an agent to e6paint

## Guest board without sign-in

Open [Guest mode](https://paint.dev.e6qu.dev/#guest) and select **Create guest board**.
Open **Guest** on the canvas. Use **Copy MCP URL** with a Streamable HTTP client
without OAuth, or run the command from **Copy Codex command**. Ask your agent
to call `board_read`. Reload the editor to see changes made by the agent.
Use **Copy board link** to return on another device.

Keep both links private. Anyone with either link can change or delete the board.
After 15 minutes without a request the board releases its active slot. Reopen
the link to resume. Ten boards can be active and 100 can be saved. If all
100 are saved, a guest must explicitly delete a board to make space.

[GitHub Pages guests](https://e6qu.github.io/e6paint/#guest) stay in the current
browser's IndexedDB. Export a file before switching browsers or clearing site
data. Pages has no remote guest MCP server.

## Saved account board with OAuth

Use your existing MCP client with the saved board on [E6Paint](https://paint.dev.e6qu.dev).
No local E6Paint installation, adapter, API key or client secret is needed.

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

Each HTTP tool call loads the current saved revision for your account.
A write fails if someone saved a newer revision during the call. Read again
before retrying. Use names or IDs across calls. A selection or undo stack
in one request does not persist to the next. Use a single macro for steps
that depend on a selection. Editor capture and interactive controls need a
live host. [Operator configuration](deploy/README.md#account-mcp-over-oauth)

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

Use `board_read` for current tab IDs, the active panel and window state.
Use `board_workspace` with `{"action":{"canvas":"new"}}` for another
view or `{"action":{"window":{"name":"code","state":"open"}}}` for
the code inspector. The CLI uses `workspace` with the same arguments.
Use `board_export` with `{"format":"json"}` for the editable document.
The local Actions log and REPL transcripts stay private. See the
[workspace operations](API.md#workspace-control).

## Edit a demo presentation

Use `board_project`, `board_get_project`, `board_export_bpmn` and
`board_delete_project` for [agile boards and diagrams](API.md#projects-and-scheduling).
`board_critical_path` analyzes task dependencies without drawing.
`board_macro` records, checks or runs [editable commands](API.md#macros).
To keep bindings across calls, use `board_macro` with
`{"action":{"kind":"eval","source":"let dot = ellipse(120,140,80,80)"}}`
and then `{"action":{"kind":"eval","source":"dot.move(30,0)"}}` on the
same board. See [scene code](API.md#scene-language). Recording also
returns an editable `animation` and its `animation_attached` flag.

Stopping a recording returns the scene frame ID alongside the editable code.
Use `board_toolbar` after `board_select` for `{"command":{"MergeShapes":"union"}}`,
`{"command":"SplitShapes"}`, `{"command":{"FillAlpha":128}}` or
`{"command":{"LineAlpha":255}}`. The CLI uses the same names without the `board_` prefix.

Use `board_style` with `{"id":1,"stroke_curve":"Smooth"}` on freehand ink.
Append a translucent effect with `board_create_shader` and
`{"id":1,"effect":"glow"}`. Use `board_erase` for a swept vector cut.
See [curves and effects](API.md#curves-erasing-and-stroke-effects) for parameters.

Start with `board_work_area` to list presentations, animation owners and
individual shaders, including gradients. Use `board_create_presentation`,
`board_create_animation` or `board_create_shader` with empty arguments for
editable starters. For growth and wind scenes, fetch `board_plant_presets`,
edit one recipe and pass it as the `recipe` field of `board_create_plant`.
`board_create_mandelbrot` takes empty arguments. Both operations return a
frame ID for `board_get_script`. Supply a gradient to `board_create_shader` and use
`board_convert_to_shader` to edit the generated formula. The same calls are
available from a terminal on a connected host.

```sh
e6paint-cli create_presentation '{"name":"Orbit"}'
e6paint-cli create_animation '{"name":"Moonrise"}'
e6paint-cli create_shader '{"name":"Horizon","gradient":{"from":4283647703,"to":4280864700}}'
e6paint-cli work_area
```

See [work area operations](API.md#create-and-browse-the-work-area) for IDs
and paint paths. Use `board_scenes` to find slides and clickable objects, and `board_get_script`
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
