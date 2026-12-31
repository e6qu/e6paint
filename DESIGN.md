# e6paint architecture

[Contributing](CONTRIBUTING.md) · [Engineering rules](AGENTS.md) · [Terminology](docs/terminology.md) · [Board API](API.md)

## 1. Document model

A board is one editable scene. Drawings, generated diagrams, frames and
presentation actions share a Loro document. Local boards work offline. The
web app can open a separate room document synchronized through a relay.

## 2. Design decisions

| ID | Choice | Consequence |
| --- | --- | --- |
| D1 | Canvas as source of truth | All tools edit the same objects. |
| D2 | Zoomable frames | Frames serve as presentation stops at different scales. |
| D3 | mol and importers | Supported Mermaid and DOT inputs translate to mol. |
| D4 | Web, desktop and headless hosts | The static web app supports live rooms. The native binary also hosts local automation. |
| D5 | Loro | The document encapsulates replication, snapshots and undo. |
| D6 | One-way diagram expansion | Reapplying source regenerates elements. Canvas edits do not rewrite source. |
| D7 | 10,000-element performance target | Measure rendering separately from layout and GPU time. |
| D8 | Local storage and optional rooms | Opening a room isolates its data from the local board. |
| D9 | Native Vello on wgpu, web egui meshes on WebGL 2 | Each target has one renderer. |
| D10 | egui controls | The UI and board share a GPU surface. |
| D11 | Rust layout | The layout provider consumes parsed diagram data. |
| D12 | Editable board files | `.e6p` stores the native snapshot. JSON stores the complete editable board in a portable text format. |
| D13 | Typed diagram families | [BlockKind](crates/dsl/src/ast.rs) defines the supported set. |
| D14 | Direct manipulation | Tools, inspector actions and remote commands share an editor. |
| D15 | [AGPL-3.0-or-later](LICENSE) | Bundled assets must have compatible licenses and pinned sources. |
| D16 | Self-hosted relay | A separate process serves room traffic and journals committed room updates and checkpoints in SQLite. |
| D18 | Arrows and blocks | Diagram families share a lexer and statement syntax. |

On Linux, eframe uses the [NexAccess 0.3.11 Unix adapter](https://github.com/thirawat27/nexaccess/tree/c12b67cec6bc5ab9121b8c52950e6c9d2455cb44/shim/accesskit_unix)
through the existing AccessKit interface. This pinned fork keeps AT-SPI
support on the patched zbus 6 line while the upstream adapter requires
zbus 5 ([RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0724.html)).
Remove the Cargo patch once the upstream stack supports a fixed release.

## 3. Boundaries

The relay grants access with room links. Account management and a public
room directory are outside its scope. Projection sends rendered views to
an audience. A local automation host exposes commands to trusted clients.
Each of these interfaces has a [different trust boundary](SECURITY.md).

## 4. System architecture

Core crates return data and errors. The shell handles input, storage, network
access, GPU submission and error reporting. The relay shares a wire protocol
with the app and builds independently. The desktop editor uses eframe and
egui with Vello rendering. See the [dependency rules](AGENTS.md#workspace-dag).

```mermaid
flowchart LR
    accTitle: E6Paint hosts and shared components
    accDescr: Desktop and browser inputs use the same local board code. The optional relay syncs browser rooms. Automation clients use a private MCP host or connect to a running loopback host.
    Browser["Browser editor"] --> Core["Board commands, Loro document and scene"]
    Native["Desktop editor"] --> Core
    Browser -->|WebSocket room sync| Relay["Room relay"]
    Relay --> DB[("SQLite journal and checkpoints")]
    CLI["CLI or MCP client"] -->|Loopback HTTP| Host["Desktop API, headless host or browser bridge"]
    CLI -->|Streamable HTTP with OAuth| Account["Saved account board"]
    CLI -->|MCP stdio| Private["Private board host"]
    Host --> Core
    Private --> Core
    Core --> Render["Editor renderer, projection and exports"]
```

The browser bridge forwards commands to the explicitly attached tab.
A private MCP process owns its board. [Board hosts and connection modes](API.md#choose-a-host) ·
[Deployment diagram](deploy/README.md#relay-topology-and-storage)

### Crate map

| Crate | Kind | Responsibility |
| --- | --- | --- |
| [scene](crates/scene/src/lib.rs) | Core | Elements, IDs, camera, geometry and spatial queries |
| [doc](crates/doc/src/lib.rs) | Core | Loro mapping, transactions, undo, snapshots and materialized board state |
| [dsl](crates/dsl/src/lib.rs) | Core | mol parser, printer, importers and diagram expansion |
| [layout](crates/layout/src/lib.rs) | Core | Layout algorithms and provider interface |
| [render](crates/render/src/lib.rs) | Core | Vello display list, label layout, sketch strokes, SVG and PNG |
| [editor](crates/editor/src/lib.rs) | Core | Gestures, selection, templates, animation and tutorial logic |
| [collab](crates/collab/src/lib.rs) | Core | Presence, throttling, room links and transport interface |
| [ui](crates/ui/src/lib.rs) | Shell | egui controls, panels, overlays and dialogs |
| [app](crates/app/src) | Shell | Board API, web and native hosts, presentation, persistence, CLI and MCP |
| [diagrams](crates/diagrams) | Shell | Source diagram parsing and projection into scene records, loaded on demand on the web |
| [render-worker](crates/render-worker) | Shell | WebAssembly worker for browser PNG export |
| [relay](crates/relay/src/lib.rs) | Shell | Room access, WebSocket messages, durable update journal and checkpoints |
| [server](crates/server/src/main.rs) | Shell | Embedded website, authenticated automation, SQLite automation snapshots and relay wiring |
| [release-info](crates/release-info/src/lib.rs) | Build metadata | Shared version, build revision, release tag and platform fields |

### Packaged server

```mermaid
flowchart LR
    Browser["Browser editor"] -->|Static assets| Web["Embedded web build"]
    Browser -->|WebSocket room| Relay["Room relay"]
    Relay --> DB[("Server SQLite database")]
    Tools["CLI, HTTP API, MCP"] -->|Bearer token| Router["Automation router"]
    Router -->|Default| Board["Headless board owner"]
    Board -->|Committed snapshot| DB
    Router -->|Browser-board mode| Browser
```

The packaged server composes the existing board and relay routers on one
loopback listener. In default mode it serializes commands on a dedicated
board thread. Commands acknowledge document changes only after the snapshot
commits. A failed commit shuts down the automation host so later requests
cannot observe uncommitted board changes. Browser-board mode delegates to
one authenticated same-origin socket. The tab retains ownership of its board
and collaboration grants. [Single-binary deployment](deploy/README.md#single-binary-server)

## 5. Data model

Each board owns one `LoroDoc`. The [document crate](crates/doc/src/lib.rs)
maps three root containers to a materialized `BoardState`.

| Container | Type | Contents |
| --- | --- | --- |
| `meta` | Map | Title, local ID sequence, sketch setting and presentation metadata |
| `elements` | Map of element maps | Kind, geometry, style, text, frame and group references, diagram metadata, provenance and actions |
| `zorder` | Movable list | Element keys in paint order |

- Local boards mint sequential IDs. Shared boards derive 64-bit keys from the Loro peer ID
  and a per-instance sequence. Their high bit separates them from local IDs. The actual
  keys travel in the document as `el_*` and `grp_*` strings. A joining browser starts
  with an empty replica so local defaults cannot overwrite the shared title.
- Elements use absolute coordinates. Changes to bounds move or scale path
  points. Frame and group membership are fields on the element.
- The read model takes the first paint-order entry for each live element and
  appends unlisted elements in ID order. A layer edit persists this order
  while retaining the surviving list entries for concurrent moves.
- The caller commits a gesture once so undo reverses its changes together.
  Local mutations update the read model incrementally. Undo, redo and
  snapshot import refresh the model.
- Labels and comments are strings. Concurrent edits resolve per field.
- Browsers keep local snapshots in the origin private file system (OPFS).
  Native hosts can use a dedicated directory. [Storage options](API.md#choose-a-host)
  Native snapshot writes stage and sync the bytes before replacing the prior
  file. The GUI recovery gate blocks automatic persistence after a failed
  restore until an explicit reset. The browser only treats a missing
  primary file as a first run. Lean and TLC check the recovery policy against
  the compiled Rust decisions. [Formal check scope and assumptions](CONTRIBUTING.md#formal-verification-for-recovery-and-data-integrity)
- The portable board file uses the full snapshot format. Opening a file
  validates it into a new document before replacing the current local board.
  GUI and API confirmation guard the replacement. Room sessions can save
  snapshots to files and open them from a local board.
- The [editable JSON format](API.md#board-json) describes the board in paint
  order, including encoded images and presentation settings. Import builds a
  fresh Loro document using the same element fields as native editing and
  validates the read model before replacing the active board.
- New PNG and JPEG assets retain at most 2,048 pixels on their longest side.
  The document stores the resized bytes and loads its preview from those
  bytes so it renders consistently after reopening. Existing image assets
  are decoded at their saved resolution.

## 6. Scene and rendering pipeline

The shell owns canvas view bookmarks and suspended editor drafts keyed by
local tab ID. Every view uses the same document. Switching resolves the
saved IDs against visible elements and current groups. Console scopes use
their own tab IDs. Replacing a board clears both sets of session state.

The workspace inspector reads the portable board JSON on demand. A draft
keeps its starting document revision. Applying it checks that revision and
uses the existing board file validator and replacement path. Script and
paint sources open their own editors. A separate bounded local action log
observes successful outer commands, combines pointer samples at release
and renders scene expressions. The UI only reflects input-driven frames.
Only window drags and explicit layout commands record geometry changes.
Inbox commands are handled independently of UI input. The log owns no
interpreter and supplies no input or history to REPLs. Board reads
expose only log metadata.

REPL workspace commands share tab and window operations with the UI.
The interpreter parses the entire submission before acting. Explicit
top-level history calls use the live document because its undo manager
is local. Each block between them is checked on a fresh snapshot of the
board at that point. A later error preserves earlier history operations.

The editor expands bounded L-systems to editable paths and seekable growth
events. The preview and inserted scenes share geometry and a wind field
evaluated from the playhead. The Mandelbrot scene defines its orbit and camera in editable WGSL. Boolean
outlines use bounded joins in web and preview meshes after projection.

For background on bracketed branching and growth, see
[The Algorithmic Beauty of Plants](https://www.algorithmicbotany.org/papers/abop/abop.lowquality.pdf).
The species rules in the editor are original approximations.

### Board command boundary

`app::BoardApi` owns the document, selection, gestures, camera, tool options,
clipboard and presentation. The UI collects input and submits typed `BoardCommand`
values to an in-process dispatcher. The editor reduces pointer events into document
operations. The native and web hosts own rendering, storage, platform dialogs and
external transport. This keeps pointer input local even when no network is available.
The web host aligns the canvas backing store with its CSS dimensions and
device pixel ratio. The editor uses the resulting logical viewport to lay out
controls and interpret pointer coordinates.

Each resize captures the original bounds and type size per member. The document
applies geometry and scaled text in one transaction. Shift constrains proportions. Free scaling
maps centers through the selection rectangle and scales each local dimension
by the length of its transformed unit axis. This preserves orientation without
shearing the rectangle. It is exact for axis-aligned and quarter-turned members. Auto-fit labels are still measured in world
space by the renderer. Personal drawing defaults belong to the controller and
are persisted by the host separately from snapshots and collaboration updates.

The CLI, HTTP and MCP adapters deserialize the same commands. Native JSON Schema
comes from the Rust types. A bounded queue serializes remote calls on the board
owner's thread. Headless mode runs the controller without eframe or a GPU. The
optional browser bridge delegates the queue to one authenticated local tab. Web
room permissions are checked in that tab. The board remains a shared resource
across independent MCP requests. Named MCP tools derive their descriptions,
argument schemas and references from the command enum. The CLI supplies the
same operation tags. Both MCP transports share request validation, discovery,
bundled Markdown resources and tool results. Modern requests carry their
own version and capabilities. The stdio adapter also understands a legacy
handshake for the life of its process. HTTP uses the negotiated version
header and holds no session. A private stdio host advances its headless
controller while waiting on a bounded input queue. Connected stdio delegates
to a loopback host or a named remote profile using the CLI client. The
public profile selects the account server explicitly and reuses the CLI
credential store. Account commands load and save by authenticated subject
and revision. An optional HTTP MCP account endpoint advertises the configured
issuer and requires its own client, endpoint URL audience and scope.
The MCP client owns the authorization link, PKCE exchange and token storage.
The browser checks the saved revision without replacing the open canvas. The local automation
bearer and the account access token are separate. Only the owner resolves
top-level `@name` references against live elements, after checking write permissions.
See [API.md](API.md) for wire examples.

Guest mode uses a separate database and no account credentials. A random
version 4 UUID identifies one board. The browser keeps it in the URL fragment
and the MCP client uses a dedicated URL for that board. The guest endpoint
stores only a digest of the UUID alongside the snapshot, revision and last
activity. SQLite serializes admission for new and returning guests. Up to
100 boards persist until deleted. At most ten are active in a rolling
15-minute window. Each request releases its editor on completion. Browser
and MCP saves compare revisions to prevent lost updates. A static deployment
uses IndexedDB transactions in that browser and exposes no remote guest API.

Camera actions are bounded lists of declarative poses on scene elements.
Slide arrivals target the frame itself. Node actions can visit several frames.
The editor keeps its draft outside the document. Preview and playback use
the same controller and record prior camera poses for Back. Saving commits
the sequence once. Each step stores its easing with a smooth default for
older snapshots.

The browser shell maps template ordinals to document handles on insertion.
Fragments for examples use catalog slugs and ordinals so a different tab can
reconstruct a single example without the author's board. Browser history
retains local handles for reloads. Room routes wait for initial sync and
use shared document IDs. Explicit navigation creates history entries while
camera adjustments and autoplay replace the current entry.

Live screenshots are asynchronous requests on the board host. It waits for the
camera and editor layout, submits an egui viewport capture, then encodes the
application surface as PNG. Clean screenshots use the SVG rasterizer with the
camera’s world bounds and physical output dimensions. Both paths use the same
slide filter. Theme colors apply to display copies only. On bare paper the
renderer recognizes the two opaque default ink values. Painted frames and
filled artwork retain their colors, including compound outlines. A board-wide
presentation has an active frame index and no deck key. Navigation preserves
that scope through slide scripts and camera steps so the counter, jump list
and Back command agree. Reset replaces local
board and preference state while retaining host connections and storage queues.

When the sender tab is hidden, a dedicated worker requests one tick at a time
until visibility returns or projection ends. The sender advances the same
playhead and encodes the themed viewport without waiting for a GPU repaint.
Browser projection takes the sampled, themed display list before the editor
overlays. The sender renders the viewport SVG as an image. Only the pixels
and current caption go to the display. For a local window the sender draws
into a same-origin canvas. For a [Presentation API](https://www.w3.org/TR/presentation-api/)
receiver, the sender splits JPEG frames into 32 KiB messages. One frame
can be outstanding. The receiver acknowledges it after painting. A slow
display skips intermediate animation poses and leaves the presenter’s
clock in charge. The browser owns destination selection. The presentation
path, room links and document never store a display target. The receiver
displays the projected SVG without an editor instance.

Both targets cull scene objects against the camera and share shape geometry,
line markers, hatch clipping and label layout. Native composes the Vello and
egui passes on one wgpu surface. The [web renderer](crates/ui/src/web_renderer.rs)
submits the scene and controls together through egui and WebGL 2. It clips
dashed paths before expanding them and caches uploaded image textures.

Animation, camera motion and pending screenshots request successive frames.
At rest, a 150 ms poll handles external changes such as room traffic or a
changed URL. Browser API calls wake the editor when commands arrive.

- **Canvas viewport** — the camera uses physical pixels relative to the canvas. The shell
  rounds the canvas edges to match the GPU callback and uses that viewport for pointer
  input, zoom anchors, and egui overlays. Floating controls and inspectors share a fixed
  full-window viewport. Opening them never moves the origin. Zoom readouts and handle
  hit zones are in logical points. Wheel motion belongs to the surface that received it.
- **Presentation** saves the working camera and follows visible frames by optional
  diagram order with paint order as a stable tiebreaker. Center interpolation and a
  travel-dependent zoom arc preserve spatial context. At rest the active frame shows
  objects whose centers are within it. Overview shows all frames. Reduced motion skips
  the tween. Relay and storage processing continue while presenting.
- **Diagram geometry** lives in `scene`. The optional Loro element field `diagram`
  stores the form, line pattern, route, tips, anchor references, label style and
  frame order as JSON. Older elements derive defaults from their kind. The two
  endpoints of a connection are resolved against node ports after moves, resizes,
  rotations and document refresh. Deleting a target freezes the detached endpoint.
  Routing, text placement, picking, the minimap and export share scene geometry.
  Plain lines use connectors with both tips disabled. Two-point strokes remain editable.
  A comment is an editable board element. Zero-alpha fill is transparent.
- **Label layout** in `render::label` measures embedded Ubuntu and Hack advances in
  world units. The canvas caches layout by text, dimensions, shape and typography.
  SVG and the PNG worker use the same wrap decisions. Font parsing errors reach
  the shell through `Result`. The document stores manual size and a separate
  auto-fit flag. A selection change patches only the requested text property.
  Hatch segments are clipped to convex shapes and shared with SVG.
- **Shape lighting** in `render::lighting` maps the fill color to five
  object-relative gradient stops. Vello, SVG and the web and gallery meshes share
  these stops. PNG export rasterizes the SVG.
- **Scene inset** uses the sampled slide before the camera rotation and
  shear. The UI projects the inverse viewport corners over a clipped
  preview. A timed locator event controls visibility on seek and replay.
- **Diagram templates** in `editor::templates` supply nodes and edges for both
  previews and insertion. The app creates a frame and resolves anchors to newly
  minted IDs before committing the edit. Playback interval and looping belong
  to the controller and never modify the shared document.
- **Level of detail (D7)** uses the larger projected dimension. Below 2 px
  the renderer skips the element. Below 12 px it draws a placeholder. Larger
  elements receive full detail. See [lod_for](crates/render/src/lib.rs).
- **Sketch mode** perturbs rendered outlines while preserving stored geometry.
- **Text** — egui draws rotated labels above the scene. Text being edited is drawn once by the inline editor.
- **Export** — the SVG writer serializes scene objects. PNG uses resvg in a dedicated web worker or in-process on native.
  The web raster buffer is capped at 256 MiB. SVG embeds uploaded PNG and JPEG data.
  The rasterizer loads the same Ubuntu Light font bundled with egui. See the
  [board JSON contract](API.md#board-json) for editable export and import.

### Templates, paths and camera motion

The editor catalog builds local scene objects from geometry and a palette.
The UI paints thumbnails from those objects. The app translates them into a
free region and remaps local anchors and forward button references to document
IDs before committing the insertion. Generated paths use frame provenance and
the root frame ID. Custom paths store a shared frame ID in diagram metadata.
Order remains independent of paint order. Containment determines a topic's
immediate parent. Ordinary documents without paths retain board-wide playback.

Demos are editable examples of what someone can build from a blank board.
Every script and configurable setting used by a demo needs a path through
the normal authoring controls so users can reproduce it and make variations.
Playback exposes the authored source of the active clip. Running a draft
replaces the runtime clip at the paused playhead. The board editor saves
changes to the scene and its script. Playback can open the same board editor
and transfer a script or fill draft. Opening the board editor from a temporary
demo creates a separate OPFS snapshot slot. The draft URL identifies that
slot and stores board object IDs for navigation.

Animation references use `@name` in the authoring view. A Loro element can
carry a unique `alias`. Unnamed elements derive a reference from their kind
and handle. The editor resolves only reference operands before compiling or
saving. Stored operands retain their numeric IDs across renames and reordering.
The UI and API format them with current names on read. Concurrent naming
conflicts produce a binding error until the user disambiguates the names.

Copy and duplicate expand a selected frame to its members and contained frames.
After allocating all the new IDs the app restores membership, group boundaries,
connector targets and script references in a single document commit.

Counter badges bind to a rectangle by element ID. Templates populate the same
binding users create from a column header. The document derives counts from
visible sticky centers below the header in the same frame. Geometry,
visibility, membership, deletion and snapshot changes invalidate the counts.
Editing a badge clears the binding in the same commit, so undo restores it.

Presentation playback settings persist on a frame in the path. They define
portal position, scale and framing, caption clearance and continuous playback.
Catalog paths author their camera moves with the same steps available to
custom paths. Older snapshots retain their original framing defaults.

Named parameters lower to the same operands as positional animation instructions.
Only reference operands are rewritten, including comma-separated group members.
Paused tutorial drags insert absolute `position` keys after repeat expansion.
The preview uses display copies and commits one reversible draft edit on release.
See the [animation reference](ANIMATION.md#reference).

The optional Loro `script` string stores source with numeric operands. Action edits clear
the other representation in the same commit. The editor compiler expands a
bounded sequence of arithmetic and timed instructions into parallel tracks.
IDs use integer parsing and are remapped independently of expressions during
template insertion and duplication. Rendering samples the same absolute time
for every track. Object groups use the first member's original center as a
pivot. Tracks are disjoint, so no transform depends on traversal order.
The compiler sorts timed actions stably and checks their targets against the
same frame. A seek reapplies actions up to the requested time to fresh display
copies. Cues, timers and event-only scripts share the same bounded clock,
and the transport publishes cue timestamps and the sampled caption to remote
clients. The player draws captions in screen space above the transport.
They do not receive camera transforms or become clickable board objects.
The work area derives decks, animation owners, compiled shader events and
recursive paint paths from the current board. The inspector and command API
use the same analysis. Starters create normal frames, tracks and shapes.
No separate inventory is persisted.

Merge applies polygon clipping in world coordinates. It writes one normalized
path with a list of connected components, each an exterior ring and its holes.
The editor flattens ellipses into 128 segments and traces alpha runs for raster
art and strokes. Sticky paper uses the same five vertices as its renderer.
Native and SVG paths use even-odd fill. Web previews pair edge crossings
between successive vertex heights. Split refits each component around its
transformed center, keeping the local orientation, paint and frame membership.
The path uses the same atomic pose and appearance register as layered shapes.
An explicit empty contour list preserves the union of input bounds for editing
while suppressing paint, hit coverage and connector ports. An absent contour
field keeps the original primitive or layered geometry.

Selection metadata lives on the local Loro undo and redo entries. A group
selects and outlines its visible members as one unit. Macro recording tracks
changes during successful local commands and frames loose artwork on stop.
A bounded expression interpreter in the shell sends typed board commands
through the macro permission check. A private snapshot runs each submission
before the live board. Console bindings and transcript are local. Board
replacement clears them. There is no host code evaluation.

Each recorded edit compares before and after poses. A shared logical clock
assigns matching times to members of a simultaneous edit. The recorder
computes offsets relative to the final board and unwraps turns backwards
from the final angle. Sampled tracks have an optional independent height
scale. The existing frame script takes precedence over attaching a new clip.
Frame creation leaves unrelated objects inside its bounds unparented.

The emoji picker measures bundled font contours after winding normalization.
Both preview and insertion use this fitted geometry. Native applications embed
the subset. The web shell loads it as a separate same-origin font asset.
The document stores only the resulting vector paths.

Flat Boolean operations clip in world coordinates and retain normalized
vector contours with holes and disconnected components. Strokes expand in
local coordinates before reflection and rotation. Text uses bundled glyph
outlines. Only image operands require an alpha trace. Export clips hatching
by pairing crossings across rings and preserves ordinary gradient fills.

Editable Boolean geometry and saved fill and outline shader stacks live in an optional
shape appearance record. In layered mode a binary tree stores each operand's affine transform,
form and paint in its parent's coordinates. Union, intersection, subtraction
and symmetric difference share a geometry predicate for picking and sampling.
Multi-selection builds balanced subtrees in layer order, except that
subtraction uses the bottom shape and a union of cutters. Non-analytic
operands use a bounded run-length sample of local RGBA paint. Picking,
connection ports and shader sampling read the same alpha mask. Shapes
reflect in local coordinates before rotation. One rotation delta applies independently to each
object's saved local pivot or each group's world pivot. The gesture caches
group pivots for the duration of rotation mode. Flips still use the selection
frame. Both operations preflight one batch and resolve links once.
Free pen strokes store the angle and reflection alongside their samples.
An off-center turn translates the local bounds and samples together. Rendering
applies the turn once and picking inverts it. Anchored endpoints retain their
world-space connection rules. A collapsed pen axis gets a finite span for
rotation handles and pivot fractions only.
Each vector operand retains its fill style and outline on surviving regions. The
compound may apply another stack to the combined paint and place its outline
along the resulting boundary. Moving an operand past the sampling domain
rebases the tree into expanded bounds while preserving its world placement.
The document stores a compound's appearance, bounds and rotation in one Loro
register. Concurrent edits resolve to one authored coordinate frame. Existing
snapshots with separate appearance and pose fields are read in their original
format and adopt the register when the compound is edited.
Connection ports use the surviving boundary. If a Boolean edit leaves no
attachable geometry, the connector stays linked and reappears when the
geometry returns. The read model derives endpoints after appearance edits,
reloads and animation sampling. Expanding the sampling bounds preserves the
authored label size.

Stroke geometry retains freehand samples or the four controls of a cubic.
Rendering, picking and contact snapping consume the same sampled path.
The gesture reducer projects onto local segments, then translates the whole
object or its edited endpoint in world coordinates. Bézier handle drags
preview the original object before effect sampling. On release the document
writes all four points and their bounds together. Brush erasure subtracts
the swept disk from the visible geometry, expanding strokes into contours.
It preflights the affected objects together and keeps their identities.
The Actions log updates retained geometry by ID. A cut seals the earlier
declaration so later moves apply to the cut result. Session-local filters
affect display and clipboard output only. Hidden entries still participate
in coalescing, retention and replay dependencies.

Path shaders and shape halos use a distance field around the local centerline
or contour. The padded image exists only in the display list. It occupies the
owner's position in paint order, under its fill and labels. The passes share
a coverage mask, compose straight RGBA and apply stroke opacity once. The
viewport supplies a separate clock for animated halos outside scene playback.
Explicit scene sampling remains deterministic.

A visual gradient is a generated fragment program. A comment describes the
two colors and direction. The editor offers visual controls only when the
whole program matches the generator. Converting to code removes the comment.
Line layers sample the outline color inside the patterned boundary mask,
after fill composition. The display copy suppresses its vector outline while
a sampled outline is active. Each stack counts toward the shared shape budget.

The shader evaluator samples layers in order with the previous pixel as an
optional input. Each layer has a 40 ms grid measured from its own start. The
latest sampled layer time identifies the cached composite at that playhead.
The fill cache shares raster content among shapes with matching paint and
geometry. It retains up to 24 MiB of raster and seed pixels per cache.
Composing the full affine basis through nested operands keeps
shader aspect ratios, rounded corners, and outline widths consistent with
their physical dimensions. Pixels outside the final coverage stay transparent,
and operand outlines are clipped with their paint.
The renderer receives transient RGBA fill passes. PNG and SVG exports embed
the same sampled paint, including transparent Boolean cuts. Snapshots retain
the editable geometry and shader source. Board and rehearsal drafts use the
same evaluator, cache bounds and validation. Slide membership scopes the
clock and fill rehearsal to the slide and its nested slides. The player
samples a scene before projecting copies through a zoom loop. The canvas,
playback code preview, and viewport capture sample fills intersecting the
transformed viewport. The canvas and playback code preview share the same
painted scene during a frame. Board exports sample the complete board. The
locator samples the slide in a separate pass and displays errors in the inset.
A viewport capture reports an error if its active slide disappears.

A [shader action](ANIMATION.md#fragment-shaders) compiles scalar expressions
into a bounded sequence of register operations in the editor crate. The
interpreter processes strips of pixels on the CPU. For function shaders Naga checks WGSL
and the editor lowers the supported expressions and branches to a bounded
scalar register program. The CPU sampler uses wide intermediates, so f32
GPU previews can differ near fractal boundaries. The code navigator offers
an explicit WebGPU preview of the validated fragment with a generated entry
point, uniform buffers and a shared loop guard. No browser script is
generated. The workspace listing includes scenes outside the playback path,
script owners and separate effect targets. Native and web hosts pass the same RGBA
display copies through their image renderers. Only the script and original
shape persist. Timed shaders use the same coverage as saved fills, including
when an author changes the surface's form. Display copies retain the shape's
outline and use its coverage for picking and button activation. Rehearsing
slide code checks the composed scene before adopting the new source or pose.
The board and preview widgets own
separate two-surface caches keyed by program, local time, duration, geometry,
target and color. The last block to start on each surface wins. Invalid
arithmetic returns a render error with the surface name and sample time.

Noise uses a deterministic integer hash with smooth interpolation. The
shader compiler budgets up to 16 field samples per pixel, counting four
octaves per `fbm`. Fluid calls lazily sample a shared 80 × 80 velocity and
dye grid. Each of 250 normalized steps backtraces the velocity and dyes,
injects two moving jets, applies vorticity confinement and projects the
velocity with eight pressure iterations. The cache keeps a checkpoint every
25 steps and the latest grid. Each step starts with zero pressure so
resuming from a checkpoint reproduces forward playback. The solver has no
wall clock, board state or stored image dependency.

Planet views and flight readouts bind to ordinary slide elements with timed
`survey` and `flight` actions. Both use a source interval mapped from the
slide clock and explicit vehicle inputs. The player supplies image decoding
for the bundled observations. Planetary rendering retains only the current
terrain, sampled plate and decoded photograph. Older Planets documents retain
playback of their original instrument bindings.

The [planetary survey](docs/planets.md) uses the same playhead for a
flight model, telemetry and imagery. Provenance tags identify the disc
and readouts on each slide. The editor derives clocks, production and vehicle
mass from absolute clip time and the ordered route. Seeking requires no replay.
It samples geometry at 25 fps and requests archive decoding through the host,
which supplies the document image decoder. Errors reach the interactive or
API boundary. A board caches one terrain atlas, one rendered frame and one
decoded observation. The board document stores the editable elements and
script. Only display copies receive these images and instrument readings,
including in viewport captures.

Display copies receive transforms and updated connector ports
before camera rotation. The document, undo log and collaboration stream stay
unchanged during playback. Repeated zoom projects the stage at nested scales,
with bounded copies and a clock that wraps. A linked scene starts on a later
tick so cycles consume no recursive stack. The player carries overshoot
up to one destination clip duration to avoid accumulating frame delays. Navigation stores at most 32 prior
animation poses. Source errors reach the author before save or preview.

The tutorial groups the board tour and drawing and agile guides alongside the
animation and shader workshops. The tour highlights the measured bounds of
live editor controls. The workshops embed runnable examples, syntax and suggested edits in
[TUTORIAL.md](TUTORIAL.md). A separate local controller owns an initially empty
document, camera, playhead and per-lesson drafts. The editor identifies
the elements needed for each lesson, remaps both examples and edits to
learner artwork and checks motion, events and language constructs.
Shader lessons pair each expression with a numbered explanation. The gallery
samples the suggested edits through the timeline renderer. Goal checks follow
dependencies from compiled expressions to the returned color channels.
The pixel inspector reads the same sampled texture before camera projection.
The host
only offers to load a starting example into an empty draft. The host uses
the same document operations, compiler, validation, playback and renderer
as a presentation. Only an explicit Keep command copies a checked scene
to the board. It goes through template placement and handle remapping as
one undoable edit. The URL carries the category or lesson number. Drafts, practice
artwork and progress last for the current session.

Presentation membership lives on frames. The navigator and the API derive
the same list from stable custom membership IDs and template provenance.
The Loro metadata keys `deck.name.<key>` and `deck.infinite.<key>` persist a
name and an opt-in zoom loop independently of frame titles. Geometry determines
nesting within a deck. A map drag commits a single move of its slide, nested
slides and attached layers. Layer order and presentation order stay independent.

The optional Loro `button` field stores a validated JSON array of camera poses.
Legacy objects without this field have no action. The shell interpolates zoom
logarithmically and applies rotation to display copies about the viewport pivot.
Camera steps and timeline keys optionally apply a horizontal shear after
rotation. Vector rendering expands the culling region for the inverse skew.
The text overlay transforms private copies of glyph meshes. Picking, panning
and zoom anchors undo the shear before rotation. SVG viewport capture applies
the same affine transform. Camera motion and the selected presentation stay local.

Nested loops render a projected copy of the active deck inside the final
frame. At the end of the dive the camera switches to the equivalent projection
of the original root. This repeats without shrinking stored geometry or
increasing the global zoom limit. The art loop also projects the outer petals
across the boundary and uses constant log-zoom speed. The built-in art and ultrazoom paths require strict nesting. A custom deck
can project its opening slide inside the final slide across arbitrary layouts.
The finite board camera supports up to 65,536 pixels per world unit. Repeated
dives rebase each lap to keep playback independent of this limit.

## 7. Diagram language and importers

The mol parser supports `flow`, `state`, `mind`, `seq`, `er`, `class`, `git`,
`timeline`, `pie` and `gantt` blocks. The [diagram example](UX.md#diagrams-and-templates)
shows how to declare a flow with a labeled edge.

The [dsl crate](crates/dsl/src/lib.rs) parses source and reports located
errors. Mermaid and DOT importers translate supported constructs into mol.
Expansion uses layout output to create board elements and records their
provenance for reapplication. [Animation scripts](ANIMATION.md) use a separate
compiler and operate on existing objects.

Managed projects use a frame with a single `project` register for the source,
generated coordinates and schedule. Ordinary child elements carry frame-scoped
`part:` provenance. Regeneration matches those keys and reapplies manual offsets
relative to the old layout. Moving a bound connector sets its midpoint offset.
Agile counts and membership derive from live card geometry. A separate
WebAssembly module loads the diagram engine on demand. Native and browser
clients consume the same drawing records. The engine uses Oxmaid for Mermaid
parsing and chart rendering and roxmltree for BPMN XML. The process projection
is a visual editor with partial BPMN notation coverage.

The shell records a subset of typed board operations as editable JSON Lines.
Replay resolves newly allocated IDs in creation order, checks commands on a
private snapshot and applies them through the board API. Local macro libraries
are device preferences. Recording state stays outside the replicated document.

## 8. Rendering backends

Native startup requires a wgpu surface and compatible adapter. The browser
requires a WebGL 2 context. The startup panel reports load and graphics
failures and offers a reload action.
Offscreen viewport capture and PNG export use the SVG rasterizer. A headless
host can render a viewport without an editor surface. See the
[screenshot scopes](API.md#see-the-current-board).

The Planets survey samples [WGSL optical curves](docs/planets.md#light-and-weather)
once per active world. The atlas caches terrain and weather separately. The host decoder supplies
[projected maps](docs/flight-images.md#rotating-globe-maps) on world changes.
The editor samples surface normals and cloud shells independently. Cloud
motion derives from the playhead so seeking needs no simulation history.

Projection skips identical scenes before SVG generation. It rasterizes at
the source viewport size up to 2560 pixels on the longest edge for an
audience window or 1920 for a Presentation API receiver. The receiver
acknowledges each frame after drawing it, so a slow link cannot accumulate
frames. Chrome mirrors the audience window to Chromecast. The hidden-tab
clock charges render time to each period and skips missed deadlines. Slow
frames reduce the decode resolution in steps. Sustained headroom restores it.
[Display setup](UX.md#project-to-a-tv-or-second-display)

## 9. Collaboration

Browser tabs edit local copies of a Loro document and sync batches over
WebSocket. One relay serves many rooms. Each room actor owns its live board,
and all rooms in that relay share one SQLite database.

A public editor can use the first-party Shauth gateway. Guests edit and save
on the device, and the gateway authenticates room creation and WebSockets.
The relay accepts the asserted subject only on the gateway's loopback
listener. Account boards are private snapshots keyed by that subject in the
same SQLite database, with a revision precondition on replacement. The
gateway closes upgraded connections when their session ends.

### Edit queues and commit order

```mermaid
flowchart TB
    accTitle: Edit queues in one relay
    accDescr: Every room has its own actor queue. The room actors share one SQLite writer and publish updates only after commit.
    A["Room A browsers"] --> QA["Room A queue"]
    B["Room B browsers"] --> QB["Room B queue"]
    QA --> RA["Room A actor"]
    QB --> RB["Room B actor"]
    RA --> W["Shared writer queue"]
    RB --> W
    W --> DB[("SQLite WAL")]
```

- **Room queue.** A bounded mailbox holds edit batches and join snapshot
  requests. The actor handles one request at a time and waits for each new
  batch to commit before publishing it. Actors in different rooms can run
  concurrently. Loro resolves concurrent edits per field for ordinary
  elements and per shape state for compounds. [Room actor](crates/relay/src/room.rs)
- **Shared writer queue.** Room actors and other database writes wait
  asynchronously for one write connection. WAL with `synchronous=FULL`
  allows readers to continue while writes commit. Sustained write load across
  rooms can increase commit latency. [Database connections](crates/relay/src/store.rs) ·
  [SQLite WAL concurrency](https://www.sqlite.org/wal.html#concurrency)

```mermaid
---
config:
  sequence:
    actorMargin: 24
    width: 120
    mirrorActors: false
---
sequenceDiagram
    accTitle: Tracked edit from browser to durable relay
    accDescr: The room actor imports a batch and waits for SQLite to commit before making the update available to peers and accepting the batch for a receipt.
    participant A as Browser
    participant S as Relay socket
    participant R as Room actor
    participant D as SQLite writer
    participant P as Peer sockets
    A->>A: Apply edit locally
    A->>S: Send batch with ID
    S->>R: Check permission and enqueue batch
    R->>R: Import Loro update
    R->>D: Queue journal append
    D-->>R: Commit succeeds
    R-->>P: Queue committed update
    R-->>S: Accept batch
    S-->>A: Send receipt with batch ID
```

- The diagram shows a batch with new history. An already-applied batch can
  receive a receipt without another journal append. A failed import or write
  closes the submitting connection. The actor reloads its durable state before
  serving more requests and closes the room if replay fails. [Batch handling](crates/relay/src/room.rs) ·
  [Socket handling](crates/relay/src/lib.rs)
- Peers receive committed updates through a bounded broadcast channel. If a
  socket misses an edit it must rejoin for a fresh snapshot. Receipts confirm
  durability at the relay. Each peer receives updates on its own socket.
  [Outbound writer](crates/relay/src/outbound.rs)

### Join and reconnect

```mermaid
sequenceDiagram
    accTitle: Multiplayer join and recovery
    accDescr: The relay sends the snapshot before granting write access. On reconnect the browser reapplies saved edits after a fresh snapshot and grant, and removes only the edits acknowledged by the relay.
    participant B as Browser
    participant O as IndexedDB outbox
    participant R as Relay room
    B->>R: Join or reconnect with room credential
    R-->>B: Send snapshot
    B->>B: Apply snapshot
    R-->>B: Send room grant
    opt Grant permits writing
        B->>O: Read pending room edits
        B->>B: Validate and replay saved history
        B->>R: Send tracked batch
        R-->>B: Send matching receipt after commit
        B->>O: Delete entries captured for that batch
    end
```

- The actor captures the join snapshot and subscribes the socket to later
  commits in the same turn. The socket sends the snapshot before the access
  grant. Viewers receive updates. The browser enables sending after applying
  the snapshot and receiving a grant that permits writing.
- The first push after joining or reconnecting sends full Loro history. With
  `commit_acks`, a browser keeps one tracked batch in flight. A matching
  eight-byte receipt advances the send cursor and confirms the revision and
  outbox entries captured at send time. Later edits remain pending. A legacy
  relay without receipts leaves the browser unable to confirm relay saves.
- A browser can keep editing offline after receiving write access. IndexedDB
  stores pending changes by relay, room, author, and revision. Room creation
  journals the initial board. Later entries contain the local author's new
  operations. After a successful snapshot and fresh write grant, the browser
  checks the saved history before applying it. A matching receipt deletes
  only the entries captured for that batch.
- A completed device save and a matching relay receipt are separate save
  boundaries. The browser warns before leaving with changes that crossed
  neither boundary. New room links are copied after the first receipt on a
  relay that supports receipts. Handshake, receipt, and heartbeat timeouts
  trigger reconnect. Room boards use the room journal in place of local
  board restore and autosave.

[Browser sync](crates/app/src/app.rs) · [Room outbox](crates/app/src/room_outbox.rs) ·
[Tests and proof boundaries](CONTRIBUTING.md#multiplayer-handshake-and-relay-recovery)

### Roles and presence

- SQLite stores room grants. The relay maps each credential to viewer,
  editor, admin, or owner. Admins can issue viewer and editor links, and
  owners can issue admin links. An owner reopens a room with
  `?room=…&manage=1` and the private credential held by the creating browser.
  Older rooms keep their existing viewer and editor credentials.
- The roster carries relay-assigned connection IDs and roles, including idle
  connections. CRDT author IDs have a separate lifetime. With `people=true`,
  participants receive the latest roster and can update their display name.
  The relay persists the owner's name separately from the board.
- Cursor positions use world coordinates and travel through a separate
  bounded presence channel that bypasses the actor and SQLite. Stale pointer
  updates can be skipped. Ready board updates and connection replies take
  priority, and each socket write has a 30-second deadline. A cursor expires
  after 15 seconds without an update.

[Room permissions](crates/relay/src/access.rs) · [People and pointers](crates/relay/src/people.rs)

### Checkpoints and recovery

- A room checkpoint captures a committed journal sequence. A worker prepares
  its full Loro snapshot independently while the room continues to accept
  edits. Each room runs at most one checkpoint job at a time.
- Publication replaces the snapshot and prunes that room's entries through
  the captured sequence in one transaction. Later edits stay in the journal,
  and a stale checkpoint cannot replace a newer one. New journal sequence
  numbers are above all retained entries and checkpoint sequences.
- Recovery reads the checkpoint and its journal tail in one pinned WAL read
  transaction. Other rooms can commit during replay. Long reads can keep WAL
  pages alive. Credential lookup uses a separate reader.
- Bounded blocking workers run Loro import, replay, and snapshot encoding.
  Checkpoint, restore, and join snapshot work each leave capacity for work
  that needs priority. The relay reuses the encoded join frame until a commit
  or recovery replaces its live state.

[Checkpoint and replay storage](crates/relay/src/store.rs) ·
[Blocking worker limits](crates/relay/src/room_work.rs)

### Relay operation

Run one active relay process per SQLite database on persistent local storage.
The relay holds an exclusive lock on the adjacent `.relay-lock` file. Clients
of the same room must reach that relay because its room actor and broadcast
channels are held in memory. The web frontend can run separate replicas.

`E6PAINT_COMPACT_EVERY` sets the room checkpoint threshold. The actor also
checks for pending checkpoints and idle rooms every 30 seconds. SQLite
checkpoints its WAL independently. Keep the database, sidecars, and lease file
together. Use a pre-upgrade backup when rolling back to a binary that predates
checkpoint sequences.

[Relay settings and deployment topology](deploy/README.md#relay-topology-and-storage) ·
[Backup and restore](deploy/README.md#back-up-and-verify)

### Animated exports and native server connections

- GIF export samples an isolated snapshot using the scene clock and camera. The render crate flattens SVG frames, coalesces holds and LZW-encodes changed rectangles. Web builds run this encoding in the raster worker.
- Native server profiles use the CLI origin and OAuth validation. Connect checks access without uploading the local document. Explicit sync sends a full CRDT snapshot and imports the resulting server history only if the local board is still open. The receiver checks Loro container identity, allocation history and pairing before importing a staged merge. Both sides persist peer-based ID allocation. Protocol 1 fails closed with legacy sync clients. Network requests run off the UI thread.
- Stateless MCP activity is tracked separately from sync. The desktop reports recent requests, with no inference about how many clients remain connected.

## 10. Performance targets

Aim for 60 fps pan and zoom with 10,000 elements, gestures within 100 ms
for a 1,000-element selection and a warm board load within 1.5 seconds.
These are targets. The [display-list benchmark](crates/render/benches/display_list.rs)
measures CPU encoding separately from GPU time.

```sh
cargo bench -p e6-render --bench display_list
```

Geometry edits from one pointer event share an endpoint resolution pass.
Undo still groups the updates for the entire gesture. Layout, import and
expansion run on the main thread. Browser PNG rasterization
runs in a dedicated worker. [CI](.github/workflows/ci.yml) enforces separate
gzip budgets of 5 MiB for the app and 2 MiB for the worker.

## 11. Distribution

[GitHub Pages](.github/workflows/pages.yml) hosts the static app under
`/e6paint/`. The relay and automation hosts run separately.
[Build and deployment instructions](CONTRIBUTING.md#publishing-the-demo)

The [deployment packages](deploy/README.md) keep the stateless web server
separate from the relay's local filesystem. The web image supplies its
relay origin through `deployment.js` at startup. The existing `?relay=`
query applies when supplied. Managed services without persistent local
storage host the web editor, with collaboration served by a separate relay.

## 12. Engineering contract

[AGENTS.md](AGENTS.md) defines project rules. [Contributing](CONTRIBUTING.md)
covers the build, test gates and review process.

## 13. Compatibility

Persisted actions refer to stable element IDs. Named references are an
authoring interface. Preserve older snapshots when adding optional fields.
Check compatibility across [API hosts](API.md#choose-a-host) and supported
[MCP transports](MCP.md#protocol-and-documentation).

## 14. Verification boundaries

- Keyboard actions and browser announcements cover common board and selection
  changes. Individual canvas objects have limited accessibility coverage.
- Test timeout detection in the collaboration crate. Browser offline emulation
  alone does not reliably sever an established loopback WebSocket.
- Measure import and layout latency on representative boards before moving
  work to another worker. Record platform and input size with measurements.

## Source inspection and site activity

The source viewer groups authored elements by frame membership and presentation
order before playback creates display copies. A read-only listing includes
each timeline, camera steps, declarative object data and the shader programs
of nested operands. The current draft remains in its editor. API reads return
saved source.

The relay authorizes site administration with the trusted gateway session.
Account activity is stored by subject. The room registry supplies participant
counts. Guest storage supplies a short-lived metadata report over the private
relay connection. The admin view has no snapshot, invitation or guest-link
access. The static editor operates without this service.
