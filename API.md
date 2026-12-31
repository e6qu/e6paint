# e6paint board API

[CLI quickstart](README.md#cli) · [MCP setup](MCP.md) · [Terminology](docs/terminology.md)

[Commands](#send-commands) · [Names](#address-elements-by-name) · [Screenshots](#see-the-current-board) · [Drawing](#draw-and-present) · [Styles](#resize-and-reuse-a-style) · [Work area](#create-and-browse-the-work-area) · [Presentations](#arrange-presentations) · [Scenes](#inspect-scenes) · [Scripts](#animation-programs) · [Lessons](#interactive-lessons)

Every board host accepts the same JSON command objects. A command acts on the
current board, including its selection, camera, undo history and presentation.
Clients share that state. Send a complete pointer gesture in one request when
another client may be editing. Separate commands can interleave.

## Choose a host

Install the [release binaries](docs/releases.md) or build the editor and tools
from source. Examples use `e6paint-cli` on your PATH. From a source build, add
`target/debug` to PATH. For a temporary board, run `e6paint-cli serve` and
use another terminal for commands. [Token-protected example](README.md#cli)

| Command | Board owner |
| --- | --- |
| `e6paint-desktop` | Desktop editor with networking disabled |
| `e6paint-desktop --api` | Desktop editor with a loopback listener |
| `e6paint-server serve` | Persistent server board backed by SQLite |
| `e6paint-server serve --browser-board` | [An explicitly attached tab on the server website](deploy/README.md#automate-a-browser-board) |
| `e6paint-cli serve` | Headless board with a 1280 × 800 viewport |
| `e6paint-mcp` | Private headless MCP server over stdio |
| `e6paint-mcp --public` | Saved account board after `e6paint-mcp --public login` |
| `e6paint-mcp --instance public` | Configured public profile, sharing CLI sign-in and refresh |
| `e6paint-mcp --connect` | MCP stdio adapter for a running local host |
| `e6paint-cli bridge` | A local browser tab attached explicitly below |

From source, use `cargo build --locked -p e6-app --features native-tools --bins`.
The desktop binary is `target/debug/e6paint-desktop` in source builds.

The default listener is `127.0.0.1:7456`. Set `E6PAINT_PORT` on both the server
and CLI to change it. With no token, local processes can read, change, export or
reset the board. Set `E6PAINT_API_TOKEN` to a strong random secret on both ends
to require `Authorization: Bearer <token>`. The bridge requires this variable.
The packaged server requires a token and binds to loopback. See
[how to deploy it behind HTTPS and Shauth](deploy/README.md#public-origin-and-shauth).
The automation hosts check Host and Origin and accept
request bodies up to 16 MiB. A timed-out command may have already run. Read the
board before retrying a mutation.

Standalone CLI and stdio headless boards are in memory by default. Set
`E6PAINT_BOARD_DIR` to load and save `board.e6p` in a dedicated directory.
Use one process per directory. The packaged server uses `E6PAINT_SERVER_DB`.
Use `--api` to edit the same live desktop board from multiple clients.

## Send commands

```sh
e6paint-cli read
e6paint-cli tools
e6paint-cli settings '{"dark":true}'
e6paint-cli search '{"query":"Review","open":true}'
e6paint-cli call '{"op":"rename","title":"Review flow"}'
echo '{"op":"toolbar","command":"Fit"}' | e6paint-cli call -
curl --fail-with-body http://127.0.0.1:7456/api/v1/command \
  -H 'Content-Type: application/json' -d '{"op":"read"}'
```

With a token, add `-H "Authorization: Bearer $E6PAINT_API_TOKEN"` to curl.
`GET /api/v1/schema` and `e6paint-cli schema` return the full JSON Schema. The
browser exposes `await window.e6paint.command({op:"read"})` after startup.
The Rust equivalent is `BoardApi::execute(BoardCommand)`. Validation failures
return HTTP 422 with an error message, a nonzero CLI exit, a rejected browser
promise or an MCP tool error.

Every operation is also a CLI subcommand. Use `e6paint-cli <op> '<fields>'`
without the `op` key, or pass `-` for JSON on stdin. The screenshot command
uses `-` for binary output. Use `e6paint-cli call -` for JSON input in that case.
Run `e6paint-cli --help` for the operation list or `e6paint-cli style --help` for
a single schema. `GET /api/v1/tools` and `e6paint-cli tools` return the MCP
tool catalog. `GET /api/v1/guides/api` and `e6paint-cli guide api` return this
guide. Other guide names are `setup`, `animation`, `tutorial`, and `skill`.

## Address elements by name

Give a new element a unique `name` with `create`. The result includes its
numeric `id` and current `reference`. Duplicate names fail before placement.
Use `search` with a partial name like `@su` to see matching layers and references.
The `scenes` inventory also reports each entry's reference.

```sh
e6paint-cli create '{"name":"idea","kind":"Sticky","bounds":{"min":{"x":80,"y":40},"max":{"x":260,"y":220}}}'
e6paint-cli label '{"id":"@idea","text":"First draft"}'
e6paint-cli select '{"ids":["@idea"]}'
e6paint-cli name_element '{"id":"@idea","name":"proposal"}'
e6paint-cli search '{"query":"@prop"}'
```

Top-level `id` and `select.ids` accept an exact case-sensitive `@name`,
numeric ID or decimal ID string. Use numeric handles for nested fields
such as anchor IDs, camera steps, deck actions and toolbar commands.
A tutorial has its own document and uses its own IDs for editing actions.
Use [named references](ANIMATION.md#reference) in scripts on either canvas.
Rust callers can use `Target::Reference` or convert an `ElementId` with `.into()`.

## See the current board

```sh
e6paint-cli screenshot board.png
e6paint-cli screenshot --viewport - > view.png
e6paint-cli hit_test '{"screen":true,"at":{"x":380,"y":240}}'
```

On desktop and in an attached browser tab, `{"op":"screenshot"}` captures the
application surface, including the toolbar, overlays and active presentation.
It excludes other windows and browser chrome. Live hosts wait for camera
transitions before submitting that frame. The headless server defaults to
`viewport` and rejects an explicit `editor` request.

Use `{"op":"screenshot","scope":"viewport"}` for a clean rendering at the
current camera on any host. It uses the SVG rasterizer, including the paper
color and the current slide, without the grid, selection or editor controls.
Text metrics and sketch strokes can differ from the GPU view. Whole-board
exports keep document colors regardless of the local theme.

HTTP and browser results include `base64`, `mimeType`, physical `width` and
`height`, `scope`, `selection`, `world`, `zoom` and `pixels_per_point`.
For an agent, call `board_screenshot` with `{}`, then `board_hit_test` with
`{"screen":true,"at":{"x":380,"y":240}}`. This identifies the topmost
selectable board object under those pixels. It ignores locked and hidden
objects. Supply its ID to `board_label` and take another screenshot to verify.
`board_pointer` also accepts `screen: true` for canvas gestures. Use the named
operations for controls drawn over the canvas. Recapture after a camera change.

For a quick shape or line drag, send `Press` and `Release` with their respective
coordinates. `Move` samples are optional and the release sets the endpoint.
A bare `Release` places a default-sized shape or line at that point. With
`settings.repeat` enabled, send multiple pairs in one request. Undo removes
one placement at a time. Cancel or switch to Select to end repeat mode.
For selection drags the release point also completes a move, resize or marquee.
Clicking places a blank 180 × 180 sticky and selects it. Dragging sets its
bounds. Text boxes and comments enter editing on placement.
If both shape fill and outline are invisible, drawing
returns an error. Set a visible `settings.pen` or `settings.fill` before retrying.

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
| Find layers and comments | `{"op":"search","query":"Review","comments":true,"open":true}` filters comments and opens the panel. Omit both flags to query all layers without changing the UI. |
| Pick or pin a tool | `{"op":"pick","tool":{"Shape":"Diamond"}}` or `{"op":"pin","tool":"Arrow","pinned":true}` |
| Edit selection | `{"op":"select","ids":[1,2]}` then `{"op":"toolbar","command":"Group"}` |
| Draw with the editor | `{"op":"toolbar","command":{"Tool":"Rect"}}` then `{"op":"pointer","events":[{"Press":{"at":{"x":10,"y":10}}},{"Move":{"at":{"x":190,"y":90}}},{"Release":{"at":{"x":190,"y":90}}}]}` |
| Place at a point | `{"op":"place","tool":"Sticky","at":{"x":200,"y":100}}` returns the selection. Add text later with `{"op":"label","id":7,"text":"Next step"}` using the selected ID. Use `paste_at` with `at` for the board clipboard. |
| Use a keyboard action | `{"op":"shortcut","action":"SelectAll"}` |
| Move the camera | `{"op":"view","center":{"x":100,"y":100},"zoom":2}` |
| Step through a presentation | `{"op":"navigate","direction":"next"}` also accepts `parent`, `previous`, `first` and `last` |
| Reorder a frame | `{"op":"toolbar","command":{"OrderFrame":[7,-1]}}` moves frame ID 7 one step earlier |
| Present | Create elements of kind `Frame`. Use `{"op":"toolbar","command":{"BeginPresentation":0}}` with a zero-based path index. String commands include `Overview`, `AutoPlay`, `PreviousSlide` and `ExitPresentation`. `PreviousSlide` and `previous` rewind scripted camera moves before stepping through the slide path. |
| Import | Send `image` with `base64` PNG or JPEG bytes, or `code` with `source`, `mermaid` and `expand`. Images larger than 2,048 pixels per side are resized proportionally. |
| Open an editable board file | `{"op":"open_board","base64":"…","confirm":true}` validates an `.e6p` or JSON file before replacing the current local board. Use `e6paint-cli open-board --replace FILE` or MCP tool `board_open_board`. |
| Export | `{"op":"export","format":"svg"}` returns `svg`. Formats `png`, `pdf`, `png_zip`, and `snapshot` return `base64`. Embedded HTML returns `html` and `json` returns the editable board description. |

Use `rename` and `image` for title changes and image input. The GUI handles file
pickers, clipboard permissions and download destinations. API exports return
data. Use `e6paint-cli save-board FILE.e6p` to write a snapshot or
`e6paint-cli save-board FILE.json` to write the editable JSON board. The browser uses its raster worker for PNG, PDF,
and ZIP exports.

Set `scope` to choose what to export. The whole board is the default.

| Scope | Formats | Example scope |
| --- | --- | --- |
| Whole board | `svg`, `png`, `pdf`, `json`, `snapshot` | `{"kind":"board"}` |
| Current selection | `svg`, `png`, `pdf` | `{"kind":"selection"}` |
| Shapes by ID or exact name | `svg`, `png`, `pdf` | `{"kind":"elements","ids":[7,"@diagram"]}` |
| Group by a member's ID or exact name | `svg`, `png`, `pdf` | `{"kind":"group","member":7}` |
| Scene frame | `svg`, `png`, `pdf`, `html`, animated `gif` options | `{"kind":"scene","id":7}` |
| Presentation identified by a member slide | `pdf`, `png_zip` | `{"kind":"presentation","slide":7}` |

Scene exports crop to the authored frame. Presentation exports keep deck order
and skip hidden slides. See the [editor export guide](UX.md#save-and-export).

### Animated scene and board sync

Export a 3-second section of animated scene 7, starting one second in.

```json
{"op":"export","scope":{"kind":"scene","id":7},"format":{"gif":{"width":640,"start_ms":1000,"duration_ms":3000,"interval_ms":100,"repeat":true}}}
```

- The response includes `mimeType` (`image/gif`) and `base64`. See [timing and limits](ANIMATION.md#export-an-animated-gif).
- Send `sync_board` with `protocol` set to 1 and `confirm` set to true and `base64` from a snapshot export to merge a complete board history. Apply the returned `base64` snapshot to the source with the same operation. Both peers must support sync.
- Sync shares history, including deleted material. Use it only with trusted servers. Use a fresh destination for first sync. Independent boards with colliding IDs are rejected. Shared history includes deletions. Both sides must support protocol 1.

### Board JSON

The JSON file has a `version`, board `title`, `sketch` setting,
`presentations` indexed by stable deck keys, and an `elements` array in paint
order. `next_id` reserves the next local identifier. Elements carry geometry,
styles, group and scene membership, connector references, scripts, camera
steps, and editable shape operands. Image elements carry their PNG or JPEG
bytes in `image_base64`. Large IDs are decimal strings so JavaScript can
preserve them exactly. Fill colors use `#AARRGGBB`.

Open the JSON from the **Open board file** menu or with
`e6paint-cli open-board --replace FILE.json`. Opening starts a fresh undo
history. Use the original `.e6p` file or re-export the source board to recover
images from older JSON dumps, which omitted image data.

The browser exposes room save status under `read.room`.

| Field | Meaning |
| --- | --- |
| `commit_acks` | The current connection supports relay commit receipts. |
| `unconfirmed_changes` | Local changes are waiting for relay confirmation, including recovered edits and the initial board upload. |
| `unprotected_changes` | Some local changes still need either a device save or a relay receipt. |
| `local_recovery_failed` | Reading or decoding the local room journal failed. |

A receipt confirms that the sent batch's history is durable on the relay.
Each peer receives committed changes on its own socket.
[Commit order](DESIGN.md#edit-queues-and-commit-order)

## Project from the website

Use `projection` or `board_projection` with `action` set to `status`, `choose`
or `stop`. Each returns the current `projection` state. For example, run
`e6paint-cli projection '{"action":"status"}'`. A successful `choose` opens the
picker. Poll status to see when the audience connects. Playback continues
when the sender tab is hidden, subject to browser suspension.

With a live browser host, including a CLI or MCP client attached via the
browser bridge, send `{"op":"toolbar","command":"Project"}`. This opens
the same display chooser as the cast icon. The user picks the destination
directly in the browser. A command cannot silently open an audience window
or select a device. Send `{"op":"toolbar","command":"StopProjection"}`
to cancel the picker or disconnect. Neither command changes the document.

The top-level `projection` field of `read` is `off`, `choosing`, `connecting`,
`window`, `device` or `unavailable`. Native and headless hosts return
`unavailable` and reject `choose` and `stop`. The browser also reports
`unavailable` if the display controller failed to load.

## Create and browse the work area

Open the panel with `{"op":"panel","tab":"WorkArea"}`. The read-only
`work_area` command works without opening any panel. CLI and MCP expose
the same arguments, with the operation name supplied separately.

| Operation | Result |
| --- | --- |
| `create_presentation` | `deck` and `slide` for one blank slide. Optional `name` and world-space `origin` as in [deck creation](#arrange-presentations). |
| `create_animation` | `id` and `reference` of a new frame with a working three-key object track. Optional `name`. Pass the ID to `get_script` or `edit_presentation` with `editor` set to `motion`. |
| `create_shader` | Shape `id`, `reference`, zero-based layer `index` and `line` flag. Supply an existing shape `id` to append or omit it to create a rectangle. Optional `name`, `line` (default false) and one of `source`, `gradient` or `effect`. Paths use the line stack. |
| `convert_to_shader` | Replaces one visual gradient with its editable `source`. Pass `id`, `index`, optional `line` and optional `operand` from the saved layer. |
| `work_area` | Arrays of `presentations`, `animations`, `shaders` and `projects` across the board, including hidden owners and disabled layers. |

Presentations use the [deck format](#arrange-presentations). Animations are
[scene entries](#inspect-scenes) with a script or camera steps. For a
`timeline` shader, `id` owns the script, `index` addresses the compiled event
and `target` receives the effect. For `fill` and `line`, `id` owns the appearance.
Follow the zero-based `operand` path through `compound.operands[i].appearance`,
then use `layers[index]` or `line_layers[index]`. An empty path means the root.
Use `get_appearance` and `set_appearance` to inspect and replace the full stack.

```js
await send({op: "create_presentation", name: "Orbit"})
await send({op: "create_animation", name: "Moonrise"})
const {id, index} = await send({
  op: "create_shader", line: true, name: "Horizon",
  gradient: {from: 0xff5346d7, to: 0xff28cfbc, direction: "diagonal"}
})
await send({op: "convert_to_shader", id, index, line: true})
await send({op: "work_area"})
```

Gradient colors are unsigned ARGB integers. Directions are `across` (default),
`down`, `diagonal` and `radial`. Line shaders use the shape's stroke color,
width and pattern. Set a positive stroke width first on a borderless shape.

### Curves, erasing and stroke effects

Create a `Stroke` with `diagram.stroke_curve` set to `Bezier` for exactly four
points in start, first control, second control, end order. To update those
four points on an existing cubic, send
`{"op":"set_bezier","id":1,"points":[{"x":0,"y":100},{"x":30,"y":0},{"x":70,"y":0},{"x":100,"y":100}]}`.
The coordinates use the same space as the stored stroke points. The edit
recomputes bounds and retains the object's identity, appearance and layer. For freehand paths
use `Smooth` or `Polyline` (default). The `style` command accepts `stroke_curve`
without replacing the samples. In the Scene REPL, use `smooth(id)` and
`unsmooth(id)` on freehand strokes with at least three points.

```js
let ink = bezier(100,300,200,40,400,560,500,300,"#FFFFFFFF",8)
effect(ink,"fire")
effect(ink,"glow")
```

The equivalent preset request is `{"op":"create_shader","id":1,"effect":"fire"}`.
Choose `fire`, `glow`, `neon`, `electric` or `aurora`. Presets supply a default
reach even on a borderless shape. Use `set_appearance` with the edited
appearance to adjust `halo` (0–512 world units) and ordered `line_layers`.
The first layer reads the stroke coverage in `input.a`. Later layers receive
the preceding RGBA result. Use `vec4` to return alpha. The stack shares one
reach and inherits the owner's z-order. Stroke opacity applies once to the result.

`{"op":"erase","points":[{"x":230,"y":50},{"x":230,"y":400}],"width":18}`
subtracts a round brush along 1–65,536 world points. The diameter range is
0.5–1,024. Cut strokes and layered operands become flat vector contours.
The operation keeps object IDs and commits all cuts as one edit.

For `pointer` events, pen and cubic endpoints snap to nearby path endpoints,
segments or shape outlines within six screen pixels. Pass `"free":true` for
exact placement. Direct geometry commands such as `set_bezier` use the
coordinates supplied without snapping.

Insert a vector emoji with
`{"op":"toolbar","command":{"Panel":{"Insert":{"Emoji":"🚀"}}}}`.
Its fitted contours are saved directly, so other viewers need no emoji font.

For pointer gestures, click an already selected ungrouped shape to switch
between resize and rotation handles. For a pen drawing, use Select (V),
click the ink once to select it and again to reveal the dial, handles and
movable pivot. Click the ink again to leave rotation mode. On Bézier
curves, click the path away from its control points. The `read.rotation_owner` field identifies
the shape in rotation mode. Drag a handle with `shift:true` to snap in 15°
steps. Element rotations and toolbar `Rotate` deltas are in radians.

Set a pivot with `{"op":"toolbar","command":{"Pivot":{"x":0,"y":0}}}`.
Coordinates are local fractions of the unrotated width and height from the
top left. Use `{"Pivot":null}` to reset. Multi-selection toolbar commands
include `{"Grid":{"rows":2,"columns":3,"gap":24}}`, `{"FillColor":4294967295}`
and `{"LineColor":4278190080}`. Colors use unsigned ARGB. Use
`{"FillAlpha":128}` or `{"LineAlpha":0}` to adjust just the alpha byte
(0 transparent, 255 opaque) and retain each selected object's RGB values.

Click the selection border or send `{"op":"toolbar","command":"RotationHandles"}`.
In this mode `read.selection_pivots` lists a representative `id` and world
`point` per object or group. A multi-selection has a relative
`read.selection_angle` in radians. `read.selection_pivot` contains a world
point only for a single group with multiple members. Escape or the toolbar
command `{"Tool":"Select"}` returns to resize handles.

`Rotate` always applies the same delta about each object's own center.
Grouped members use their group's center. In multi-object rotation mode
`Pivot` applies local fractions to each eligible shape and each group's
world bounds. Drag a specific crosshair to move only that pivot. Shape
pivots persist, including on freehand, smoothed and Bézier strokes. For
straight strokes a zero-width or zero-height axis uses an eight-unit span
centered on the path for pivot coordinates. Group pivots last until rotation
mode ends. Connected endpoints remain attached to their anchors.

Send `{"op":"toolbar","command":{"Align":"Left"}}` with at least two
independent objects selected. Horizontal modes are `Left`, `CenterH`, `Right`.
Vertical modes are `Top`, `CenterV`, `Bottom`. The selection's world bounds
include rotated corners. Groups and merged paths each count as one item.

With three or more items use `DistributeH` or `DistributeV` for uniform
center spacing, or `EqualGapsH` or `EqualGapsV` for clear space between
edges. Items are ordered by center with layer order breaking ties. Equal
gaps expand the span from the first item if it would otherwise be negative.
An undersized selection returns an error.

For pointer commands, Shift at the start of a marquee adds to the selection.
A resize drag stretches freely unless `shift:true` constrains proportions.

After `select`, send these through the same toolbar command in the API, CLI,
MCP or macro recorder.

```json
{"op":"toolbar","command":"FlipHorizontal"}
{"op":"toolbar","command":"FlipVertical"}
{"op":"toolbar","command":{"MergeShapes":"union"}}
{"op":"toolbar","command":"SplitShapes"}
```

`MergeShapes` produces one path in layer order. Operations are `union`,
`intersect`, `exclude` and `subtract` (bottom minus all cutters). Select
at least two visible, unlocked, ungrouped objects in one frame. Resolve
links and action dependencies first. The backmost shape supplies the paint.
Strokes expand along their sampled centerlines with round joins and ends.
Arrowheads and text use vector outlines. Only raster inputs require an
alpha trace for a flat merge. Ordinary gradients and hatching remain vector
in SVG exports. Procedural shader paint can still embed textures.
An empty result replaces the inputs with one selected shape. It stores
`"contours":[]` and keeps the combined bounds for editing. Omitting
`contours` still uses the primitive form or layered geometry.
Oversized appearances fail before any replacements.

`appearance.contours` contains connected components. Each component starts
with its outer ring, followed by any holes. Each ring contains implicitly
closed `{x,y}` points in normalized local coordinates. `SplitShapes` requires
one disconnected shape. It selects the new pieces and keeps the label on
the first one. Undo and redo restore the local selection with the edit.

For editable operand paint use `{"CombineShapes":"union"}`. This layered
mode accepts 2–16 objects, up to 9 for subtraction, and four levels of nesting.
Sampled operands store bounded row-major `stamp` runs of exclusive end index
and unsigned RGBA. See the [merge guide](UX.md#combine-shapes-and-paint-the-result).

## Projects and scheduling

`project` without an ID creates a managed frame. Include the frame's `id`
to replace its specification. `get_project` reads the saved `spec`, `origin`,
schedule, `original` geometry by source key and each part's `current` document
ID and geometry. Bounds and route points are relative to the frame's top left.
A bend is an offset from the line's live midpoint. Keep IDs stable on updates
to preserve manual node offsets and bends. Set `reset:true` to reapply layout.
`delete_project` takes the frame ID. Generated parts share one undo step.

```js
const spec = {name:"Release", content:{kind:"mermaid", source:"flowchart LR\n A[Plan] --> B[Ship]"}}
const {id, current} = await send({op:"project", spec})
await send({op:"select", ids:[current.A.id]})
await send({op:"move", dx:0, dy:50})
spec.content.source += "\n B --> C[Measure]"
await send({op:"project", id, spec})
await send({op:"get_project", id})
```

| Content kind | Fields |
| --- | --- |
| `mermaid` | `source` in Mermaid syntax. Graphs use board primitives and specialized charts are source-backed images. Mermaid Gantt times are elapsed days. For an acyclic flowchart, set `analyze:true` and optionally supply `durations` keyed by node ID. Each omitted weight is one. |
| `bpmn` | `source` containing BPMN XML. `export_bpmn` takes the saved frame ID and returns `source` with a single DI plane for the current shapes and paths. Keep IDs on flows. |
| `agile` | `board` with ordered `lanes` and `categories` (each with string `id`, `name`, ARGB `color` and optional lane `limit`) and `cards` (string `id`, `title`, `lane`, `category`, optional `owner` and `detail`). Editing reflows the cards. |
| `gantt`, `dag` | `tasks` in the same format as `critical_path`. |

```js
const tasks = [
  {id:"plan",duration:2}, {id:"build",duration:5,after:["plan"]},
  {id:"docs",duration:2,after:["plan"]}, {id:"ship",duration:0,after:["build","docs"]}
]
const timing = await send({op:"critical_path",tasks})
await send({op:"project",spec:{name:"Release",content:{kind:"gantt",tasks}}})
```

The dependency analysis accepts 1–10,000 tasks with unique string IDs,
nonnegative durations, optional `label`, earliest `start` and finish-to-start
predecessor IDs in `after`. The result includes project `duration`, per-task
`early`, `finish`, `late`, `slack` and `critical`, and all `critical_edges`.
Missing or repeated dependencies and cycles are errors. Drawing limits are
smaller than analysis limits. Use up to 64 KiB of source, 500 nodes and 1,500
connections for automatic graph layout.

## Canvas views and procedural scenes

`read.workspace` exposes the canvas and console tab lists, stable session IDs,
active IDs, scene owners, pinned and draft flags, console visibility and window
states. Window rectangles are the last painted edges in egui points, in
left, top, right, bottom order. Tab identity is local to the current board session.
`toolbar` with `{"Focus":42}` opens or revisits the tab for frame 42.

```js
const {recipes} = await send({op:"plant_presets"})
const recipe = recipes.find(p => p.species === "Apple blossom")
await send({op:"create_plant", recipe:{...recipe, wind:0.72, growth:false}})
await send({op:"create_mandelbrot"})
```

Both creation operations return the frame `id` and the number of inserted
`parts`. Recipes contain `species`, `rules`, `generations` (1–8), `angle`
(1–115 degrees), `wind` (0–1) and `growth`. Set growth to false for a
mature plant moving in a continuous breeze.

The grammar has one `start=...` line and one production per uppercase
symbol. All matches expand simultaneously per generation. Unexpanded
nonterminals at the final depth draw nothing. F extends the stem. + and -
turn right and left. Brackets push and restore the cursor, length, thickness
and growth clock. ! tapers subsequent segments. L makes a leaf and N makes
needles. The flower production `B=SPIO` combines sepals, petals, stamens
and a center. Limits are 4 KiB of rules, 8,192 expanded symbols, 32 saved
branch states and 450 parts. Invalid recipes fail before insertion.

## Scene language

Use `macro` with `action.kind` set to `eval` for the same read, evaluate,
print loop as the editor console. This small, JavaScript-like language
executes only the supported board operations. Commands never evaluate
host JavaScript. Bindings belong to the active console tab. Use
`clear_console` to discard them. Results include `value`, printed `output`,
the number of board operations in `steps`, `selection`, and `ran`.

```js
const evaluate = source => send({op:"macro", action:{kind:"eval",source}})
await evaluate('let box = rect(240, 160, 120, 80, "#3862ca")')
await evaluate('box.move(40, 0).rotate(15); print(box.x)')
```

Use a newline or semicolon between statements, double quotes for strings
and `//` for comments. Write decimal numbers, parentheses and arithmetic
with `+ - * / %`. The plus operator also joins strings. Conditions accept
`<` and `>`. Variables use `let` and reassignment with `=`. A repeat block
binds `i` starting at zero. Functions have local variables and can return a
value. Existing shapes can be addressed by numeric ID or `get("@name")`.

```js
function badge(x, caption) {
  let card = sticky(x, 200, 120, 100, caption, "#ffc234")
  return card.rotate(8)
}
repeat(4) { badge(120 + i * 150, "Card " + i) }
if (box.width > 100) { box.resize(100, 80) }
```

| Call | Effect |
| --- | --- |
| `rect(x,y,w,h,fill,label)`, `ellipse(x,y,w,h,fill,label)` | Create a shape. The last two arguments are optional. |
| `text(x,y,w,h,label,fill)`, `sticky(...)`, `frame(...)` | Create text, paper or a scene. Label and fill are optional. |
| `plant("Sunflower")`, `plant("English oak","wind")`, `command({"op":"create_mandelbrot"})` | Insert a procedural scene and return its frame ID. |
| `line(x1,y1,x2,y2,color,width)` | Draw a segment. |
| `get(id)`, `selected()`, `select(a,b,c)` | Resolve a reference, get the first selected ID or replace the selection. `select()` clears it. |
| `a.x`, `a.y`, `a.width`, `a.height`, `a.angle`, `a.id`, `a.text`, `a.fill` | Read live properties. Bounds use the unrotated rectangle. |
| `a.move(dx,dy)`, `a.resize(w,h)`, `a.pivot(x,y)`, `a.rotate(degrees)` | Translate, size, set a fractional pivot or turn clockwise. |
| `a.fill(color)`, `a.stroke(color,width)`, `a.label(s)`, `a.remove()` | Style, rename the label or delete. Colors are quoted #RRGGBB or #AARRGGBB. |
| `group()`, `ungroup()`, `flipX()`, `flipY()`, `merge("union")`, `split()` | Operate on the current selection. Merge accepts the toolbar Boolean modes. |
| `align("EqualGapsH")`, `grid(rows,columns,gap)` | Apply an alignment mode or arrange the current selection in a table. |
| `stage.animate(a,dx,dy,degrees,ms)` | Give a blank frame a single motion track. Existing scripts are protected. |
| `stage.script(source)`, `stage.play()` | Replace a frame's timeline with explicit animation code or preview it. |
| `move(dx,dy)`, `rotate(degrees)`, `fill(color)`, `lineColor(color)` | Operate on the current selection or change the toolbar color defaults. |
| `tool("Rect")`, `view(x,y,zoom)` | Choose a tool or change the camera. |
| `print(value)`, `command({"op":"select","ids":[1]})` | Print a result or issue an allowed board command. Quoted JSON strings still work. |

`check` and `run` accept a complete scene program or the existing JSON
lines format. Both start with fresh bindings. Interactive submissions
retain the previous bindings only after a successful evaluation. Programs
are checked against a private board copy before application. Each applied
command retains its own undo entry. Keep each submission within 64 KiB,
16,384 evaluation steps, 1,024 board calls and 100 prints. Use at most 128
variables, 32 functions with up to 16 parameters, eight nested calls and
1–256 iterations per repeat. Recursion is unavailable.

### Workspace control

Interactive `eval` also provides these controls. The terminal and
`board_macro` use the same evaluator. The code inspector shows recent
local actions in this language. Each REPL has its own transcript. An
action is evaluated only if you submit it.

| Call | Effect |
| --- | --- |
| `read()`, `workspace()`, `board()` | Inspect live editor state, local workspace metadata or the declarative JSON board. |
| `board().elements.at(0).kind`, `read().selection.length` | Inspect fields and zero-based lists. |
| `undo()`, `redo()` | Use the current board's undo or redo stack as top-level statements. |
| `rename("Plan")`, `panel("Scenes")`, `panel()` | Change the title, open a panel or close it. |
| `workspace({"canvas":"new"})`, `workspace({"repl":"new"})` | Create a view or REPL session. |
| `workspace({"canvas":{"select":2}})` | Use a stable tab ID. Other actions are `pin` (toggle), `close`, `others`, `right` and `move` with `[id, zeroBasedPosition]`. The same actions work on `repl`. |
| `workspace({"window":{"name":"code","state":"open"}})` | Choose `code`, `repl` or `scenes`. States are `open`, `close`, `minimize`, `maximize` and `restore`. |
| `workspace({"layout":{"name":"code","rect":[160,240,600,580]}})` | Position the window in screen points using left, top, right and bottom. The UI constrains the result to the viewport. |
| `workspace({"source":"actions"})` | Inspect `actions`, `board`, `{"script":id}` or `{"shader":[id,operandPath,line,index]}`. |
| `workspace({"logging":false})` | Pause reflection. Pass `true` to resume. |

The board API accepts `{"op":"workspace","action":{"canvas":"new"}}`.
CLI and MCP use `workspace` and `board_workspace` respectively.
The `workspace.code` field of `read` exposes the page, window, paused
flag and line count. It omits action text, board drafts and REPL contents.

```js
let box = rect(120, 100, 240, 150, "#305cca")
box.move(12, 0)
undo()
redo()
print(box.x)
command({"op":"work_area"})
```

A JSON argument to `command` or `workspace` is a single-line literal.
Interactive commands cover the ordinary editing operations plus panel,
clipboard, tab, window, search and inspection requests. File dialogs,
host access, invitations, nested macros and board replacement remain
outside the language. Calls that return an ID yield that ID. Other calls
yield their result. REPL history operations are explicit execution
boundaries. Each subsequent block is checked against the board after
the history change. A later error leaves earlier blocks applied.
The reusable macro formats continue to exclude history and workspace
management.

## Macros

```js
const macro = action => send({op:"macro", action})
await macro({kind:"start"})
await send({op:"create_animation",name:"Orbit"})
const {source, scene} = await macro({kind:"stop"})
const edited = source.replace("Orbit","Orbit copy")
await macro({kind:"check",source:edited})
await macro({kind:"run",source:edited})
```

`stop` returns the recorded code and a `scene` frame ID. Stopping frames
visible, unlocked edits outside existing frames, or reuses a frame created
or edited during recording. A recording without visible edits can have a
null scene. The automatic frame is separate from the replay commands.
`read` returns the recording state, scene ID, step count and code. Use one JSON
command per line. Blank lines and lines beginning with `#` are ignored.
The recorder captures board commands including pointer gestures in world
coordinates. A creation line can carry `bind:[1,2]` to map the first two
new objects to IDs 1 and 2 in subsequent commands and script references.
`move` translates the selection by `dx` and `dy` in board units. Replay
validates on a private snapshot first. Each command keeps its normal undo
boundary. Macros exclude host actions, file access, sharing, nested macros
and history manipulation. Limit each macro to 10,000 commands and 2 MiB.

The `animation` result is a separate editable timeline for changes to
surviving objects. It records movement, turn, independent width and height,
fill, outline, flips and label changes. New frames include the traveled
bounds. A blank, editable scene receives the script and returns
`animation_attached:true`. A pre-existing script stays intact. A recording
without animated edits returns an empty animation. Replaying the JSON
commands alone does not insert the automatically generated frame or script.

A discrete change advances 400 ms and a pointer batch consisting only of
movement advances 40 ms. Objects in one operation share a timestamp.
A key's optional `height` suffix sets an independent vertical scale.
`mirror`, `outline` and `texthex` are timed actions. The last preserves
literal UTF-8 labels containing line breaks, repeated spaces or #.
Use `cleartext ID MS` to remove a label. A `text` action requires words.
The recording keeps at most 8,192 changes and samples up to 512 keys
across 32 tracks. Existing timeline limits apply, including 512 events
and 32 KiB of code. An animation export error leaves the macro available.

Recording state belongs to a running editor session.

## Arrange presentations

Use `presentations` to list decks with their stable keys, names, ordered slide
IDs, bounds and infinite playback settings. The list includes hidden frames.
Playback skips hidden frames. Use `panel` with `"tab":"Presentations"` to show
the navigator. Use `deck` to edit it. The corresponding MCP tools are
`board_presentations` and `board_deck`. CLI clients can start with
`e6paint-cli deck '{"action":{"kind":"create","name":"Travel log"}}'`.

```js
const send = cmd => window.e6paint.command(cmd)
const deck = action => send({op:"deck", action})
const {slide} = await deck({kind:"create", name:"Travel log", origin:{x:800,y:200}})
const next = await deck({kind:"add", slide, placement:"right"})
const detail = await deck({kind:"add", slide:next.slide, placement:"inside"})
await deck({kind:"title", slide:detail.slide, name:"Street view"})
await deck({kind:"infinite", slide, enabled:true})
await deck({kind:"fit", slide})
```

Any member slide identifies its presentation. All indices are zero-based.

| Action kind | Fields and effect |
| --- | --- |
| `create` | Optional `name` and world-space top left `origin`. Creates a 1000 × 562.5 slide. |
| `add` | `slide`, `placement` of `right`, `below`, `inside` or `here`, optional top left `origin`. Returns the added slide ID in `slide`. |
| `rename`, `title` | `slide`, `name`. Change the presentation or slide name respectively. |
| `move` | `slide`, `origin`, optional `whole`. Move the slide with its descendants, or the entire deck when true. A locked member blocks the move. |
| `center`, `fit` | `slide`. Center moves the deck to the view. Fit moves the camera to the deck. |
| `attach`, `detach` | Attach an independent `frame` to a custom deck identified by `slide`. Detach removes `slide` from its deck and keeps its content. |
| `reorder` | `slide`, `index`. Move within the deck's path. |
| `layer` | `slide`, layer `id`, `index` counting from the front. Use toolbar `Panel.ToggleLock` and `Panel.ToggleHidden` with a layer ID to lock or hide it. |
| `infinite` | `slide`, `enabled`. Link the last visible slide of a custom deck back to the first through a zoom transition. |

## Inspect scenes

Use `{"op":"scenes"}`, `e6paint-cli scenes` or the MCP tool `board_scenes` with
`{}` to inspect the whole board, including other decks. Open the visual panel
with `{"op":"panel","tab":"Scenes"}`. The query is read-only and available to
viewers. It returns counts and a single `entries` array. The counts overlap.

- `scenes` counts all frames. A visible frame has a zero-based `index` in the
  board-wide playback order. Use it with toolbar `BeginPresentation` from the board.
- `triggers` counts objects with a saved action. A frame runs it on `enter`.
  A button runs it on `click` via `activate_button` with the entry's `id`.
  `source_frame` identifies where the button lives. `targets` lists camera
  destinations in order or the stage of a script.
- `scripts` counts scripted entries. Inspect `duration_ms`, `keys`, `tracks`,
  `objects`, `mode` and the optional automatic handoff `next`. Match the
  entry's `id` against `read.elements` for source code or detailed camera steps.
- `issues` counts entries with a validation error in `issue`. Hidden sources
  remain listed. Hidden targets cannot play. Use `read.presentation` to track
  the active deck and playhead while rehearsing.

The scene template IDs are `OceanExplorer`, `StageCues`, `LaunchSequence`
and `Storyboard`. Query `templates` with `"query":"scenes"` for this category.

## Templates and camera buttons

For [Planets: Extended Edition](docs/planets.md), send
`{"op":"insert_template","template":"Planets","present":true}`.
Use toolbar `{"BeginPresentation":4}` within this deck for Venus, then
`{"Animation":{"time_ms":88000,"playing":false}}` to pause on the airship.
A viewport screenshot includes the simulated image. The editable document
retains a shaded disc and the script, so playback adds no image data to it.

Use `e6paint-cli call '{"op":"templates"}'` to list layouts, schemes and frame
counts. Add a `query` to match all terms against the layout title, category,
description and task keywords. For example, `{"op":"templates","query":"daily scrum"}`
returns Daily standup. The same operations are available through HTTP, the browser and the
MCP tools `board_templates`, `board_insert_template`, `board_preview_moves`, `board_set_button` and
`board_activate_button`. MCP named tools omit the `op` field.

```js
const send = body => window.e6paint.command(body)
const {frames} = await send({op:"insert_template", template:"Pitch", scheme:"Coast"})
const {elements} = await send({op:"read"})
const button = elements.find(e => e.button.some(s => s.target === frames[1]))
const steps = [
  {target:frames[1], zoom:1.3, rotation:15, translation:{x:-0.1,y:0}, duration_ms:900, easing:"EaseIn"},
  {target:frames[1], zoom:1, rotation:0, translation:{x:0,y:0}, duration_ms:500, easing:"EaseOut"}
]
await send({op:"preview_moves", steps})
// After rehearsal, return to editing and commit the sequence.
await send({op:"toolbar", command:"ExitPresentation"})
await send({op:"set_button", id:button.id, steps})
await send({op:"activate_button", id:button.id})
```

Insertion returns frame IDs in path order and selects the first. Scheme defaults
to `Iris`. Add `present:true` to launch a presentation. Each inserted pitch,
topic map, ultrazoom or art path is independent. Select ordinary frame IDs and
send toolbar `CreatePresentation` or `ReleasePresentation` to group or detach
custom frames. Toolbar `Present` uses the selected frame. Starting on an
independent frame opens the whole board's visible frame list. Starting on
a deck slide opens just that deck. Next, Previous, jumps and slide scripts
keep the whole-board path even while visiting a slide that belongs to a deck.
Exit playback and start on that slide to present its deck separately.
`read.presentation.path` and its zero-based `index` refer to the current path.
`parent` is the enclosing frame index, or null. `laps` counts zoom wraps.
`rotation` is in degrees. `steps_remaining` counts queued moves after the
current one. Check `view.transitioning` for motion in progress.
`presentation.scripted_history` counts previous poses available to Back.
Toolbar `PreviousSlide` interrupts the current script and rewinds one move,
then steps through slides once that history is empty. Toolbar `BackToMain`
returns to the gallery in the temporary demo and to the board elsewhere.
Toolbar `ExitPresentation` always returns to the board.

`preview_moves` requires at least one move and leaves the document unchanged.
With a frame ID, `set_button` defines the slide's arrival sequence during path
navigation. Each move must target that same frame. A shape button has its own
sequence and can travel across frames and presentations. `activate_button`
plays a shape's explicit route without chaining destination tracks. The
optional `easing` field accepts `Smooth` (default), `Linear`, `EaseIn` or `EaseOut`.

Steps are absolute target poses. Zoom is 0.01–64 times the target fit, bounded
by the board camera. Optional `shear` is a horizontal displacement ratio from
−2 to 2 applied after rotation around the view center. Zero preserves vertical
lines. Read the current value in `read.presentation.shear` or screenshot
metadata. Rotation is clockwise from −720 to 720 degrees. The camera
center moves by fractions of frame width and height from −2 to 2 along each
axis. Each move lasts 0–10,000 ms. Zero duration and reduced motion apply the
pose immediately. Up to 32 moves are allowed. An empty array clears a button.
Targets must be visible frames. A removed target causes activation to fail.
Use `screenshot` with scope `editor` on a live host for the settled scripted
pose or a sample of autoplay. Scope `viewport` samples the current clean view.

## Interactive lessons

Use the `tutorial` operation, the `board_tutorial` MCP tool or the
`e6paint-cli tutorial` CLI subcommand with the same action object. Select a lesson
by its one-based number. Keep requests on the same host. The browser bridge
shows live playback and supports editor screenshots.

```json
{"op":"tutorial","action":{"kind":"select","lesson":1}}
```

| Action kind | Extra fields and result |
| --- | --- |
| `read` | Get instructions, the required building step, elements, current frame ID, draft, completion flags and animation. Once the scene is ready, `example` and `edit` use the practice objects’ current `@name` references. The response includes the argument pattern in `syntax`, instructions in `task` and the line number in `location`. |
| `open`, `close` | Open or resume the active workshop lesson, or return to the board. |
| `home` | Open the tutorial category chooser. |
| `category` | Choose `shapes`, `agile`, `animations` or `shaders`. The shader gallery lists its six entries in `lessons`. |
| `select` | Select `lesson` 1–18 for animation or 19–24 for shaders. The draft stays editable and runs on request. |
| `start_shader` | Choose a shader `lesson` (19–24). Run its draft or start with its example. Reuse the practice artwork, adding a frame and an unlabelled rectangle only as needed. |
| `tour` | Start the visual board tour in the editor. |
| `frame` | Choose an opaque ARGB `fill` to create a 960 × 540 frame. The practice canvas holds up to two frames. |
| `build` | Edit the first or second frame by ordinal `frame` (1 or 2). |
| `draw` | Supply `shape` (ellipse, rect, triangle or label), `fill`, `x`, `y`, `width` and `height`. For labels also supply `text`. |
| `move` | Move an object by `id` to `x`, `y`. Drawing and moving use the top left corner relative to the active frame. Returned bounds use board coordinates. |
| `example_target` | Supply a shape `id` from the first practice frame. Changes the example and suggested edit while preserving your draft. |
| `position` | Pause or seek, then send a practice element `id` and absolute offsets `x` and `y` in frame widths and heights. Updates `source` at the playhead. A group shares its pivot’s offset. |
| `undo_drag` | Restore the previous paused draft. Check `can_undo_drag` first. |
| `rename` | Supply `id` and `name` to update the practice object's reference and lesson drafts. |
| `undo` | Undo the last practice drawing change or rename. |
| `write` | Open the editor once the required objects exist. |
| `run` | Supply `source` to preview and check the goal. Errors keep the draft available for correction. |
| `reset` | Clear the draft. Use `read` to retrieve the example. |
| `play`, `pause`, `replay` | Resume, pause or restart the last valid run. |
| `seek` | `time_ms` samples the active scene and pauses it. |
| `follow` | Open the linked frame, including when reduced motion prevents automatic advance. |
| `keep` | Insert a copy of the scene and current previewed script on your board as one undoable edit. Requires write access. |

For example, open the glow exercise with
`{"op":"tutorial","action":{"kind":"start_shader","lesson":21}}`.
The result includes the ordered `steps`, each with `code` and `explanation`.
The `gallery` flag indicates whether the lesson chooser is visible.
Lesson IDs are global. The shader menu numbers these lessons 1–6.

After selecting lesson one on an empty practice canvas, send these commands
one at a time. Use the returned `elements[].reference` for script targets.

```jsonl
{"op":"tutorial","action":{"kind":"frame","fill":4280624723}}
{"op":"tutorial","action":{"kind":"draw","shape":"ellipse","x":400,"y":320,"width":120,"height":120,"fill":4294950212}}
{"op":"tutorial","action":{"kind":"write"}}
{"op":"tutorial","action":{"kind":"run","source":"frame id=@frame1\nobject id=@circle1\nafter ms=1800 y=-0.3"}}
```

To edit the preview, send `{"op":"tutorial","action":{"kind":"seek","time_ms":900}}`,
then `{"op":"tutorial","action":{"kind":"position","id":2,"x":0.1,"y":-0.2}}`.
Replace `2` with the numeric ID returned for the circle. The response includes
the revised `source`. [Try the drag lesson](TUTORIAL.md#move-an-object-while-paused).

To try the same exercise through an integration, send the returned
`example` as `run.source`. It plays and leaves `solved` false. Apply
your own change and run again. For a concrete suggestion, `replace` is a
zero-based half-open range of lines in the example. Replace that range
with the lines of `edit`. Equal endpoints mean insert at that position.
For instance, `[2,3]` replaces line three and `[2,2]` adds after line two.

Only `keep` copies your work onto the board. Closing a lesson retains
practice artwork, drafts and progress in memory. A new host starts fresh.

## Edit a running presentation

Use `scenes`, `presentations`, or `read` to find the slides, buttons and
shapes. The following operations also have CLI subcommands and corresponding
named MCP tools, such as `e6paint-cli edit_presentation` and
`board_edit_presentation`.

| Operation | Fields and behavior |
| --- | --- |
| `edit_presentation` | Optional `id` and `editor`. Omit the ID to use the active slide or sole selection. Choose `slide` (default), `code`, `motion`, or `fill`. Leaves playback, focuses the object on the board and opens the requested editor on a live host. |
| `get_appearance` | `id` of a shape. Returns its saved `appearance` and its current playback `rehearsal`. |
| `rehearse_appearance` | Shape `id` and an `appearance`. Evaluates and replaces the temporary fill on the active slide. |
| `rehearse_script` | `source` to run on the active animated slide at its paused playhead. The frame must match the running script's frame. |
| `keep_demo_copy` | Creates a separate browser-local copy of the temporary demo and updates its URL. Call it again to retry a failed write to that copy. |

Use `set_script`, `set_button`, `set_appearance`, `deck`, and the ordinary
board commands to save edits. To turn a rehearsal into a saved edit, pass
the desired source or appearance explicitly to the corresponding setter.
`read.authoring` reports edit access, demo copy status, the running source
and its owner, and the open editor. `fill_draft` holds the contents of an open
fill editor. A successful rehearsal command also updates that editor's draft
when it targets the same source. `copy_saving` tracks pending writes and
`copy_save_error` reports a failed write. `edit_presentation` creates a local
copy when used on a temporary browser demo. Keep that copy's URL to reopen it
in the same browser.

## Animation programs

`grow ID BIRTH DURATION WIND` animates a path or rectangle from the bottom
of its local vertical axis, or an ellipse from its center. Times are in
milliseconds. Use birth and duration zero for mature geometry. A common
12-second wind field bends connected stems at shared points. Use a single
growth instruction per part.

Use `{"op":"get_workspace_source"}` to enumerate the whole workspace, including
hidden frames, triggers and timeline, fill and line shaders. Each entry has
`name`, `source` and an `attachment` with the owner and target element IDs,
kind, visibility, description, optional play index and optional compiled
WGSL fragment module (`gpu`). Choose `{"op":"toolbar","command":"WorkspaceSource"}`
to open the interactive navigator. `get_source` stays scoped to the current
presentation or requested object.

The Mandelbrot demo defines the orbit, zoom and palette in
[editable WGSL](crates/editor/src/animation/mandelbrot.wgsl).
Use `{"op":"create_mandelbrot"}` to insert it. The original shipped fragment
is upgraded on compilation. Custom formulas using the retired intrinsic
need a function definition. Replace old REPL calls with
`command({"op":"create_mandelbrot"})`.

To inspect an animated shader, send
`{"op":"insert_template","template":"ShaderLab","present":true}`.
Choose an ID in `frames` and use `get_script` to edit its `named_script`.
The fifth frame (`frames[4]`) is the Ink fluid simulation. Change
`dyeA(x, y)` to `dyeA(1.0 - x, y)` to mirror the first dye horizontally.
Pass the edited source to `check_script`, then `preview_script`
with `time_ms: 3800`. Capture the result with
`{"op":"screenshot","scope":"viewport"}`. Checking validates syntax and
targets. Rendering also checks the arithmetic at the sampled time. Use
`set_script` to save. See [shader inputs and examples](ANIMATION.md#fragment-shaders).

Use the [animation language](ANIMATION.md) for a single scene and write
general board automation in your own client. The following example uses
JavaScript to insert a Kanban board, find a card by its text and animate it
and the camera independently. Run it in the browser app.

```js
const send = request => window.e6paint.command(request)
const {frames: [stage]} = await send({op: "insert_template", template: "Kanban"})
const state = await send({op: "read"})
const card = state.elements.find(e =>
  e.frame === "el_" + stage && e.text === "Filter by owner")
if (!card) throw Error("Missing card")
const source = [
  "frame id=" + state.elements.find(e => e.id === stage).reference,
  "loop mode=pingpong",
  "camera",
  "at ms=0",
  "at ms=1800 scale=1.15 x=0.1",
  "object id=" + card.reference,
  "at ms=0",
  "at ms=900 scale=1.1 turn=-6 x=0.11 y=0.05",
  "at ms=1800 x=0.234 y=0.19 curve=out"
].join("\n")
await send({op: "check_script", id: stage, source})
await send({op: "set_script", id: stage, source})
await send({op: "toolbar", command: "Present"})
await send({op: "toolbar", command: {Animation: {time_ms: 900, playing: false}}})
```

| Operation | Fields and behavior |
| --- | --- |
| `get_source` | Returns `slides` in presentation order. Each has a title and a complete source listing. Pass the `id` of a scene or one of its objects to scope to that presentation. Omit it for the current playback path or all visible frames on the canvas. |
| `get_script` | Pass a numeric ID or `@name` in the `id` field. Returns the ID, reference, numeric `script`, `named_script` and simple `button` steps. |
| `name_element` | `id`, `name`. Set a unique script name like `@sun`. The leading @ is optional here. Saved scripts keep their targets. |
| `check_script` | `source`, optional owner `id`. Returns duration in `duration_ms`, number of `tracks`, total `events`, ordered `cues` and expanded `source` and `named_source`. Keep the original text to retain expressions. |
| `preview_script` | `source`, optional `time_ms` to open paused. Preview leaves the document intact. Use `ExitPresentation` to return. |
| `set_script` | `id`, `source`. Save an action on a frame or button. Empty source removes its action. A script and simple moves replace each other. |
| `activate_button` | `id` of a button with a script or simple moves. Start frame scripts through the presentation path. |
| `toolbar` | `{"command":{"Animation":{"playing":true}}}` resumes the clip. Include `time_ms` to seek. `playing:false` pauses. |

Use the same fields with the CLI subcommands or the named MCP tools
`board_name_element`, `board_check_script`, `board_preview_script`, `board_set_script` and
`board_toolbar`. A viewer can check, rehearse and seek. Only an editor can
save. `read.elements[].reference` gives the current `@name`. Use `named_script`
to edit a script by name or `script` to access the same program with stable
numeric IDs. The API accepts either form, including mixed scripts. Inspect
`read.presentation.animation` for the stage, time, duration, mode, next
frame and running state. It is null outside an animation. Slide autoplay
has its own `presentation.playing` flag. For a reproducible screenshot,
seek to a paused time before calling `board_screenshot`.

Each entry in `presentation.animation.cues` contains
`label` and `time_ms`. The current `cue` is the latest label at or before
the playhead, or null before the first cue. The sampled `caption` holds
the current subtitle, or null during a gap. The `locator` boolean indicates
whether the script requests a scene inset at the playhead. To inspect a named moment on a
fresh board, use the same commands as the player.

```js
const send = request => window.e6paint.command(request)
await send({op: "settings", reduced_motion: true})
await send({op: "insert_template", template: "LaunchSequence", present: true})
const {presentation} = await send({op: "read"})
const stop = presentation.animation.cues.find(c => c.label === "Merlin bells")
if (!stop) throw new Error("Missing engine close-up")
await send({op: "toolbar", command: {Animation: {time_ms: stop.time_ms, playing: false}}})
const photo = await send({op: "screenshot", scope: "viewport"})
console.log(photo.width, photo.height, photo.mimeType)
```

The PNG is in `photo.base64`. To include playback controls, use `scope: "editor"`
in a visible, running editor. If a browser capture times out, bring the tab
to the foreground or use `viewport` for the artwork alone.

This example changes the host’s reduced-motion preference. Restore the prior
setting when finished. Events change display copies only, so the authored
labels in `read.elements` stay intact.

## Browser destinations

The browser preserves the page path and query string. Use the template
`slug` from `templates` and a lower-case scheme in a demo URL. For example,
`?demo=1#demo/pitch/midnight/slide/2` opens the second slide paused.
`element/N` uses the one-based object number in the original example and
`overview/N` shows the path around slide N. The optional slide suffix
`/at/x/y/scale/degrees` expresses the center relative to the frame center in
frame widths and heights, scale relative to frame fit, and clockwise rotation.

Paused slide animations use `/time/MILLISECONDS` after the slide number.
For example, `?demo=1#demo/linked-animation/iris/slide/2/time/1200` opens
the second scene at 1.2 seconds. For a closer look, use `pan`, `zoom` or
`view`. The app pauses the scene, sets `presentation.animation.inspecting`
and appends the relative `/at/…` camera after the paused time. Seek or
resume to return to the authored track.

During a presentation, `{"op":"toolbar","command":"TogglePresentationControls"}`
toggles both sets of controls. Check `presentation.controls_hidden` in
`read`. This setting resets on exit.

A room link from `room_link` uses `#board/element/ID`, `#board/slide/ID` or
`#board/overview/ID` with document IDs. Access still depends on the token in
the query. Treat the whole URL as a credential. Catalog URLs carry no document
changes. Use a room link for a collaborator to see custom content.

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
Shape `fill_style` accepts `Solid`, `Hatch`, `Crosshatch`, `Cylinder`, `Shade`,
`Glow` or `Fade`. Cylinder shades across the shape and Shade runs from
top to bottom. Glow fades outward from the centre and Fade becomes
transparent at the bottom. The gradients rotate with the shape. Stroke `pattern`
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
the tools. To change one tool, set a top-level field such as `pen`.

```jsonl
{"op":"settings","pen":{"width":6,"color":4280189440}}
{"op":"settings","defaults":{}}
```

The `pins` array under `settings.defaults` accepts unique shape objects such
as `{"Shape":"Diamond"}` and the strings `Line`, `Arrow`, `Elbow` and `Curve`.
The toolbar displays pins in palette order. The board menu’s Reset drawing
defaults preserves pins. Passing `defaults: {}` through the API clears them.
The minimap is a separate session setting. Toggle it through the toolbar
or set visibility explicitly.

```jsonl
{"op":"settings","minimap":true}
{"op":"toolbar","command":"ToggleMinimap"}
```

The six `settings.widths` presets are 1, 2, 3, 4, 6 and 10 px. The third is
the initial pen width. Explicit widths, including custom values, persist.
Use `{"op":"settings","dark":true}` to set the theme, or `ToggleTheme` on
the toolbar to switch. `{"op":"reset_defaults"}` keeps the theme and pins.
Dark mode changes the editor and paper. It preserves painted frame backgrounds,
filled shape outlines, custom line colors and alpha. Default ink on bare dark
paper adapts for contrast. This display adjustment leaves saved colors and
artwork exports unchanged.

**Clearing local data is irreversible.** Only `{"op":"reset_local","confirm":true}`
performs the top-right trash action. This replaces the local board with a
blank snapshot and resets undo history, the board clipboard, pins, drawing
styles and theme. It leaves exported files alone. Shared rooms reject this
operation and the separate `Reset` toolbar action that restores the starter board.

Preferences live in browser local storage or in `drawing.json` beside the
native snapshot. Headless servers keep preferences in memory unless
`E6PAINT_BOARD_DIR` is set. Collaborators keep their own preferences.

## Connect a local web board

Run the web app locally and start `e6paint-cli bridge` with a secret token. In the
trusted app tab at a loopback HTTP origin, enter the following in the console.

```js
const disconnect = await window.e6paint.attach(7456, prompt("API token"))
```

The CLI, HTTP and MCP target the attached tab. Only one tab can attach. Call
`disconnect()` to end the connection. Closing the tab also disconnects it.
The bridge grants clients the tab's board access, including any invitation
permissions available to its role. Protect the token like a room credential.
The web relay handles collaboration. Use `{"op":"toolbar","command":"ShareEdit"}`
to start sharing and wait for `read.room` to report the current role.

| Operation | Behavior |
| --- | --- |
| `{"op":"room_profile","name":"Ada"}` | Saves the browser's display name and updates the live roster. |
| `{"op":"room_invite","role":"viewer"}` | Returns an invitation URL. Owners and admins can request viewer or editor links. Only owners can request admin links. |
| `{"op":"room_link","view":true}` | Requests a viewer link. Use `view:false` for an editor link. |
| `{"op":"room_locate","peer":"…"}` | Centers the current board view on a visible pointer from `read.room.pointers`. |

`read.room.participants` lists connected people with their relay-assigned
connection IDs, names, and roles. `read.room.pointers` contains current
world coordinates. Display name and pointer state stay outside the board
document. Opening the owner address on the originating browser uses its
stored owner credential. The shared API never returns that credential.

## Stateless MCP

Use [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)
at `http://127.0.0.1:7456/mcp`. Each POST carries one JSON-RPC message with
its protocol version and client capabilities. Client information is optional.
Modern requests need no initialization handshake or MCP session ID. The server
supports `server/discover`, `ping`, `tools/list`, `tools/call`, `resources/list`,
`resources/read` and `resources/templates/list`. Discovery and documentation
responses include private cache metadata. Older clients can send `initialize`
and use the negotiated 2025-06-18 or 2025-11-25 version in the HTTP header.
See [MCP setup](MCP.md) for stdio and HTTP configuration.

Each command has a named tool, such as `board_select`,
`board_settings` or `board_screenshot`. Supply just its fields as arguments.
The compatible `board_command` accepts the full command including `op`.
Keep the `Mcp-Name` header equal to the requested tool name or resource URI
for modern HTTP calls. Add the bearer header shown above on authenticated hosts.

Screenshot and PNG export tools return an MCP image content block with
`mimeType: "image/png"` and base64 pixels in `data`. Camera metadata is in
`structuredContent`. Other results include structured content and text.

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

## Hosted administration

The admin panel reads `GET /api/account/admin` through the same Shauth
gateway as the account board. Send `E6Paint-Account-Subject` matching the
current session. The response includes `users`, `workspaces`, `observed_at`,
`active_seconds` and `guests_reported`. Each row includes an `active` flag
and a Unix timestamp `last_seen` when known. A room's timestamp is its
stored update time. Live connections determine its active flag.
[Deployment and access rules](deploy/README.md#site-administration)
