# e6paint board API

Every board host accepts the same JSON command objects. A command acts on the
current board, including its selection, camera, undo history and presentation.
Clients share that state. Send a complete pointer gesture in one request when
another client may be editing. Separate commands can interleave.

## Choose a host

Build with `cargo build -p e6-app`. The examples assume `target/debug` is on PATH.

| Command | Board owner |
| --- | --- |
| `e6-app` | Desktop editor with networking disabled |
| `e6-app --api` | Desktop editor with a loopback listener |
| `e6-app serve` | Headless board with a 1280 × 800 viewport |
| `e6-app bridge` | A local browser tab attached explicitly below |

The default listener is `127.0.0.1:7456`. Set `E6PAINT_PORT` on both the server
and CLI to change it. With no token, local processes can read, change, export or
reset the board. Set `E6PAINT_API_TOKEN` to a strong random secret on both ends
to require `Authorization: Bearer <token>`. The bridge requires this variable.
Keep the listener on loopback. The server checks Host and Origin and accepts
request bodies up to 16 MiB. A timed-out command may have already run. Read the
board before retrying a mutation.

Headless boards are in memory by default. Set `E6PAINT_BOARD_DIR` to load and
save `board.e6p` in a dedicated directory. Use one process per directory.
Use `--api` to edit the same live desktop board from multiple clients.

## Send commands

```sh
export PATH="$PWD/target/debug:$PATH"
e6-app read
e6-app call '{"op":"rename","title":"Review flow"}'
echo '{"op":"toolbar","command":"Fit"}' | e6-app call -
curl --fail-with-body http://127.0.0.1:7456/api/v1/command \
  -H 'Content-Type: application/json' -d '{"op":"read"}'
```

With a token, add `-H "Authorization: Bearer $E6PAINT_API_TOKEN"` to curl.
`GET /api/v1/schema` and `e6-app schema` return the full JSON Schema. The
browser exposes `await window.e6paint.command({op:"read"})` after startup.
The Rust equivalent is `BoardApi::execute(BoardCommand)`. Validation failures
return HTTP 422 with an error message, a nonzero CLI exit, a rejected browser
promise or an MCP tool error.

## Draw and present

Run these calls in the local web app's console. Positions and pointer events
use world units. Pan deltas and zoom pivots use viewport pixels. Colors are
unsigned ARGB integers. Keep returned IDs intact. Large IDs are decimal strings.

```js
const send = body => window.e6paint.command(body)
const a = await send({
  op: "create", kind: "Rect", text: "Review", diagram: {form: "Diamond"},
  bounds: {min: {x: 100, y: 80}, max: {x: 260, y: 180}}
})
const b = await send({
  op: "create", kind: "Ellipse", text: "Ship",
  bounds: {min: {x: 460, y: 160}, max: {x: 620, y: 260}}
})
const edge = await send({
  op: "connect", start: {id: a.id, side: "East"}, end: {id: b.id, side: "West"},
  text: "Approved", diagram: {route: "Elbow", tips: ["Circle", "Arrow"], pattern: "Dashed"}
})
await send({op: "label", id: edge.id, text: "Approved by QA"})
await send({op: "style", id: edge.id, route: "Curve", label_position: "End"})
await send({op: "settings", minimap: true, reduced_motion: true})
await send({op: "toolbar", command: "Fit"})
```

| Goal | Command or result |
| --- | --- |
| Inspect the board | `{"op":"read"}` includes elements, selection, settings, view, presentation and room status |
| Edit selection | `{"op":"select","ids":[1,2]}` then `{"op":"toolbar","command":"Group"}` |
| Draw with the editor | `{"op":"toolbar","command":{"Tool":"Rect"}}` then `{"op":"pointer","events":[{"Press":{"at":{"x":10,"y":10}}},{"Move":{"at":{"x":190,"y":90}}},{"Release":{"at":{"x":190,"y":90}}}]}` |
| Place at a point | `{"op":"place","tool":"Sticky","at":{"x":200,"y":100}}` opens the editor. Set the label and send `{"op":"finish_editing"}`. Use `paste_at` with `at` for the board clipboard. |
| Use a keyboard action | `{"op":"shortcut","action":"SelectAll"}` |
| Move the camera | `{"op":"view","center":{"x":100,"y":100},"zoom":2}` |
| Reorder a frame | `{"op":"toolbar","command":{"OrderFrame":[7,-1]}}` moves frame ID 7 one step earlier |
| Present | Create elements of kind `Frame`. Use `{"op":"toolbar","command":{"BeginPresentation":0}}` with a zero-based path index. String commands include `Overview`, `AutoPlay` and `ExitPresentation`. |
| Import | Send `image` with `base64` PNG or JPEG bytes, or `code` with `source`, `mermaid` and `expand` |
| Export | `{"op":"export","format":"svg"}` returns `svg`. Formats `png` and `snapshot` return `base64`. Format `json` returns the document dump. |

Use `rename` and `image` for title changes and image input. The GUI handles file
pickers, clipboard permissions and download destinations. API exports return
data. Browser PNG exports use the raster worker.

## Styles and diagram templates

These commands work through the browser, HTTP, CLI and MCP. Each line is a
separate request. Use IDs from your own board.

```jsonl
{"op":"toolbar","command":{"Panel":{"Insert":{"Diagram":"Flowchart"}}}}
{"op":"style","id":2,"fill":2157528115,"fill_style":"Crosshatch","pattern":"DashDot","stroke":{"color":4280493370,"width":3}}
{"op":"style","id":2,"font_size":22,"typography":{"family":"Mono","bold":true,"align":"Left"}}
{"op":"select","ids":[2,3]}
{"op":"toolbar","command":{"Format":{"Italic":true}}}
{"op":"toolbar","command":{"Playback":{"seconds":10,"repeat":true}}}
```

Choose `Flowchart`, `MindMap` or `OrgChart`. The returned selection identifies
the new frame. Read the board to obtain its node and connector IDs.
Shape `fill_style` accepts `Solid`, `Hatch` or `Crosshatch`. Stroke `pattern`
accepts `Solid`, `Dashed`, `Dotted` or `DashDot`.

A supplied `typography` replaces that object. Fields are `family` (Sans or Mono),
`align` (Auto, Left, Center or Right), `bold`, `italic`, `underline`, `strike` and
`auto_fit` (sticky notes only). Use toolbar `Format` with `Family`, `Align`,
`Bold`, `Italic`, `Underline`, `Strike`, `AutoFit` or `Color` to change only one
property across a selection. Use `{"Color":null}` to restore automatic ink.
The manual `FontSize` command accepts 1–1024 world units and disables auto fit.
Playback accepts 1–600 seconds. Read `presentation.seconds` and
`presentation.repeat` to inspect the current session.

## Resize and reuse a style

A `geometry` edit scales existing text with the object. A change from 100 × 60
to 200 × 120 doubles the font. Unequal side changes use the geometric mean
of the two scale factors. Line labels follow the distance between endpoints
during a resize or explicit `reconnect`. Auto-fit notes continue to measure
their contents. Translating or zooming leaves stored font sizes unchanged.

`style` and toolbar formatting also update the personal defaults for the next
object. A resize, undo, selection change or explicit override on `create` leaves
them alone. Read `settings.defaults` to inspect the defaults. The `defaults`
field on `settings` replaces the entire set, so send the previous object with
the desired changes to retain the remaining choices. An empty object resets
the tools. The existing top-level settings such as `pen` still work individually.

```json
{"op":"settings","pen":{"width":6,"color":4280189440}}
{"op":"settings","defaults":{}}
```

The `pins` array under `settings.defaults` accepts unique shape objects such
as `{"Shape":"Diamond"}` and the strings `Line`, `Arrow`, `Elbow` and `Curve`.
The toolbar displays pins in palette order. The board menu’s Reset drawing
defaults preserves pins. Passing `defaults: {}` through the API clears them.
The minimap is a separate session setting. Toggle it through the toolbar
or set visibility explicitly.

```json
{"op":"settings","minimap":true}
{"op":"toolbar","command":"ToggleMinimap"}
```

Preferences live in browser local storage or in `drawing.json` beside the
native snapshot. Headless servers keep preferences in memory unless
`E6PAINT_BOARD_DIR` is set. Collaborators keep their own preferences.

## Connect a local web board

Run the web app locally and start `e6-app bridge` with a secret token. In the
trusted app tab at a loopback HTTP origin, enter the following in the console.

```js
const disconnect = await window.e6paint.attach(7456, prompt("API token"))
```

The CLI, HTTP and MCP now target that tab. Only one tab can attach. Call
`disconnect()` to end the connection. Closing the tab also disconnects it.
The bridge grants clients the tab's board access, including the ability to
obtain room links from an editing session. Protect the token like an edit link.
The web relay handles collaboration. Use `{"op":"toolbar","command":"ShareEdit"}`
to start sharing and wait for `read.room` to report a writable room. Use
`{"op":"room_link","view":true}` for the creator's viewer URL or `view:false`
for the edit URL. View-only sessions reject mutations and link requests.

## Stateless MCP

Use [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)
at `http://127.0.0.1:7456/mcp`. Each POST carries one JSON-RPC message with
its protocol version and client metadata. There is no initialization handshake
or MCP session ID. The server supports `server/discover`, `ping`, `tools/list`
and `tools/call`. The single tool `board_command` accepts the command schema.
The HTTP response contains JSON. Tool results include both structured content
and text.

```sh
curl --fail-with-body http://127.0.0.1:7456/mcp \
  -H 'Content-Type: application/json' \
  -H 'Accept: application/json, text/event-stream' \
  -H 'MCP-Protocol-Version: 2026-07-28' \
  -H 'Mcp-Method: tools/call' -H 'Mcp-Name: board_command' \
  -d '{
    "jsonrpc":"2.0","id":1,"method":"tools/call",
    "params":{
      "_meta":{
        "io.modelcontextprotocol/protocolVersion":"2026-07-28",
        "io.modelcontextprotocol/clientInfo":{"name":"example","version":"1.0"},
        "io.modelcontextprotocol/clientCapabilities":{}
      },
      "name":"board_command","arguments":{"op":"read"}
    }
  }'
```
