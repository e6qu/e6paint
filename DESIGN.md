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
| D12 | `.e6p` snapshots | Full snapshots are editable files. SVG, PNG and JSON serve as exports. |
| D13 | Typed diagram families | [BlockKind](crates/dsl/src/ast.rs) defines the supported set. |
| D14 | Direct manipulation | Tools, inspector actions and remote commands share an editor. |
| D15 | [AGPL-3.0-or-later](LICENSE) | Bundled assets must have compatible licenses and pinned sources. |
| D16 | Self-hosted relay | A separate process serves room traffic and journals committed room updates and checkpoints in SQLite. |
| D18 | Arrows and blocks | Diagram families share a lexer and statement syntax. |

## 3. Boundaries

The relay grants access with room links. Account management and a public
room directory are outside its scope. Projection sends rendered views to
an audience. A local automation host exposes commands to trusted clients.
Each of these interfaces has a [different trust boundary](SECURITY.md).

## 4. System architecture

Core crates return data and errors. The shell handles input, storage, network
access, GPU submission and error reporting. The relay shares a wire protocol
with the app and builds independently. See the [dependency rules](AGENTS.md#workspace-dag).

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
| [render-worker](crates/render-worker) | Shell | WebAssembly worker for browser PNG export |
| [relay](crates/relay/src/lib.rs) | Shell | Room access, WebSocket messages, durable update journal and checkpoints |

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
- New PNG and JPEG assets retain at most 2,048 pixels on their longest side.
  The document stores the resized bytes and loads its preview from those
  bytes so it renders consistently after reopening. Existing image assets
  are decoded at their saved resolution.

## 6. Scene and rendering pipeline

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
applies geometry and scaled text in one transaction. Uniform scaling preserves
rotation for mixed-angle selections. Auto-fit labels are still measured in world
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
to an existing loopback host using the CLI client. Only the owner resolves
top-level `@name` references against live elements, after checking write permissions.
See [API.md](API.md) for wire examples.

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
slide filter. Theme colors apply to display copies only. Reset replaces local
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
  The rasterizer loads the same Ubuntu Light font bundled with egui. JSON is a lossy scene dump for inspection (D12).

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
Editable Boolean geometry and saved shader fill stacks live in an optional
shape appearance record. A binary tree stores each operand's affine transform,
form and paint in its parent's coordinates. Union, intersection, subtraction
and symmetric difference share a geometry predicate for picking and sampling.
Each operand retains its fill style and outline on surviving regions. The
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
interpreter processes strips of pixels on the CPU. Board authors cannot
submit code to graphics drivers. Native and web hosts pass the same RGBA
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

The tutorial embeds runnable examples, syntax and suggested edits in
[TUTORIAL.md](TUTORIAL.md). A separate local controller owns an initially empty
document, camera, playhead and per-lesson drafts. The editor identifies
the elements needed for each lesson, remaps both examples and edits to
learner artwork and checks motion, events and language constructs. The host
only offers to load a starting example into an empty draft. The host uses
the same document operations, compiler, validation, playback and renderer
as a presentation. Only an explicit Keep command copies a checked scene
to the board. It goes through template placement and handle remapping as
one undoable edit. The URL carries the lesson number. Drafts, practice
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

## 8. Rendering backends

Native startup requires a wgpu surface and compatible adapter. The browser
requires a WebGL 2 context. The startup panel reports load and graphics
failures and offers a reload action.
Offscreen viewport capture and PNG export use the SVG rasterizer. A headless
host can render a viewport without an editor surface. See the
[screenshot scopes](API.md#see-the-current-board).

## 9. Collaboration

The web app connects to [e6-relay](crates/relay/src/lib.rs) over WebSocket.
Binary frames carry document updates and snapshots. Presence messages carry
temporary cursor and participant information outside the document.

- Creating a room gives the browser a private owner credential and creates
  separate viewer, editor and admin invitations. The relay persists these
  grants in SQLite and derives each connection's role from its credential.
  Viewers can read and use presence. Editors can also write. Admins can
  distribute editor and viewer links, and owners can also distribute admin
  links. The creator's browser stores the owner credential and presents it
  to the relay when opening the owner address. Copied invitations carry
  their own credentials. The owner address uses `?room=…&manage=1` to
  reopen the document using that credential. The relay saves the owner's
  display name so other connections can see ownership while the owner is away.
- Existing rooms keep their edit and view credentials. Rooms created before
  the owner and admin roles have no owner or admin credential.
- The browser enables sync only after it applies a
  full snapshot and receives a write grant on that connection. A participant who
  already had write access can keep editing in the current tab while offline.
  Only the initial room join fits the working camera.
- Opening a room bypasses local restore, the starter board and local autosave.
  Reset is restricted to local boards. Failed local restore pauses autosave
  until reset or a successful reload.
- A writer sends full Loro history on its first push after joining or
  reconnecting. A relay that advertises `commit_acks` echoes the eight-byte ID
  of a tracked update after the actor accepts it durably. A writer keeps one
  tracked update in flight. A matching receipt confirms the local revision
  covered by the batch and advances the cursor used for ordered updates.
  Newer edits remain pending. A reconnect drops the in-flight cursor and
  sends full history. Duplicate batches receive a receipt for their new ID.
  Legacy relays still use the existing batch format, and the browser displays
  that their saves cannot be confirmed.
- The browser journals pending changes in IndexedDB by relay and room.
  Each entry has an immutable author-and-revision key. A writer restores
  complete local changes after applying the relay snapshot and receiving a new
  write grant. Restore preflights all local records together before applying them.
  Once a matching receipt covers a batch, the browser deletes the exact entries
  captured when it sent that batch. A concurrent tab can add later entries
  independently. Initial room creation journals the full board. Later writes
  journal only the local author's new operations.
- The browser shows when edits are saved locally and warns before leaving while
  changes have neither a local commit nor a relay receipt. The first receipt
  releases automatic link copying for a new room. Failed local storage is
  surfaced, and a connected relay can still save the edit. The browser uses
  strict IndexedDB transactions and treats the completion event as its device
  save boundary. Clearing or evicting site data can discard a local draft.
  A connection times out if the handshake stalls, a commit receipt is missing,
  or a heartbeat goes unanswered. Cursor presence expires after 15 seconds
  without an update.
- Concurrent moves resolve per field for ordinary elements and per shape
  state for elements that use the compound register.
- A room actor applies and commits each complete update to the SQLite journal
  before publishing it. A failed import or journal write forces recovery from
  disk before the actor serves another request. Each checkpoint captures a
  committed journal sequence. It publishes the full snapshot and prunes only
  that room's entries through the captured sequence in one transaction.
  Later edits remain in the journal. An older checkpoint cannot replace a
  newer one. A failed transaction leaves the journal available for replay.
  Recovery refuses joins if the checkpoint or journal cannot be read and replayed.
- SQLite uses WAL with `synchronous=FULL`. Each restore streams its checkpoint
  and journal in one read-only transaction. Room access uses a separate reader.
  Writers queue asynchronously for the single write connection, and recovery
  can replay a pinned view while another room commits. Appends allocate
  sequences above both the retained journal and published checkpoints.
  SQLite still serializes writes. A long-running read can retain WAL pages
  until its transaction ends.
- Loro import, replay, and snapshot encoding run on bounded blocking workers.
  The pool uses the relay's available parallelism with a minimum of four
  slots. Checkpoint preparation leaves room for recovery. Checkpoints and
  restores together leave room for join snapshots, and all three leave room
  for edits. A room actor waits for edits and join snapshots on its live
  document. Checkpoint preparation runs independently on a bounded worker
  using a cached frame for that sequence or replaying the durable prefix
  into a separate document. The room continues accepting edits during
  preparation. Each room actor keeps at most one checkpoint in flight.
- The actor captures the join snapshot and starts its edit subscription in
  the same turn. The socket receives the snapshot, its access grant, and
  subsequent commits in order. A subscriber that misses a committed change
  reconnects for a fresh snapshot.
- The relay assigns the connection ID and role used by the roster. This ID
  has a separate lifetime from the browser's CRDT author ID. A browser
  profile supplies its display name. Names are chosen by participants. The
  roster contains idle connections and removes a person when their connection
  closes. Clients with `people=true` receive the latest roster and can update
  their own display name. Clients receive pointer positions in world coordinates
  with connection identity supplied by the relay.
- Cursor messages bypass the room actor and travel through a separate bounded
  queue. The socket sends ready edits and connection replies before cursors.
  A lagging cursor subscriber skips expired frames and continues. All socket
  writes have a 30-second deadline so a stalled connection releases its room
  handle. The relay prepares each broadcast frame once and shares its bytes
  across subscribers.

The [relay binary](crates/relay/src/main.rs) reads `E6PAINT_RELAY_ADDR`
(default `127.0.0.1:8480`), `E6PAINT_RELAY_DB` (default `./e6paint-relay.db`)
and `E6PAINT_COMPACT_EVERY` (default 500 committed batches). The actor also
checks for pending checkpoints and idle rooms every 30 seconds. Use one relay
process per SQLite database on a local filesystem. The relay holds a lock on
the adjacent `.relay-lock` file for as long as it uses the database. Leave
that file in place while serving rooms. Keep SQLite's `-wal` and `-shm`
sidecars alongside the active database. `e6-relay backup` stages a standalone
SQLite snapshot of committed room data. `e6-relay restore` uses the relay's
database lock, applies migrations to a staged copy, and checks SQLite integrity
and production room replay before installation. Both publish only completed
files and refuse to overwrite existing files. SQLite manages its WAL
checkpoints separately from `E6PAINT_COMPACT_EVERY`.
The relay adds checkpoint sequences to existing databases at startup.
Take a backup before upgrading. An older relay can reuse journal IDs that
the current relay has already compacted. If rolling back the binary, restore
the pre-upgrade backup before opening it with that binary.
Configure a hosted relay with `?relay=https://…` and terminate TLS at a
trusted proxy. [Backup and restore commands](deploy/README.md#back-up-and-verify),
[SQLite WAL](https://www.sqlite.org/wal.html),
[SQLite online snapshots](https://www.sqlite.org/lang_vacuum.html#vacuuminto)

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
