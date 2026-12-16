# e6paint — Design

*A canvas-first, multiplayer, deeply-zoomable whiteboard where code-drawn diagrams are first-class citizens.*
Rust core, compiled to WebAssembly, web-only at launch. Clean-sheet successor to
[mermollusc](https://github.com/e6qu/mermollusc) (reference copy: `reference/mermollusc`, read-only, not part of this repo).

Repo: `github.com/e6qu/e6paint` · License: **AGPL-3.0-or-later** · Status: design phase

---

## 1. Vision

One infinite canvas is the document. Freehand strokes, shapes, sticky notes, images, frames,
and **code-defined diagrams** (typed in a native DSL, auto-laid-out, expanded to live elements)
coexist as first-class scene objects. Boards are local-first CRDT documents that optionally go
multiplayer through a lightweight relay. Deep zoom (Prezi-style frames + present mode) makes a
board navigable at scales from a sticky note to a whole system map.

**What mermollusc DNA we keep:** the pure-core/imperative-shell discipline, fail-loud error
philosophy, layout-IR cleanliness, the icon/theme/export thinking, the one-branch engineering
contract. **What we discard:** text-as-source-of-truth, two-way source patching, the 15 ad-hoc
grammars, Canvas2D rendering, TypeScript.

## 2. Decision log (interview results, 2026-10-17)

| # | Decision | Choice | Rationale / notes |
|---|----------|--------|-------------------|
| D1 | Core paradigm | **Canvas-first, code inside** | One CRDT scene graph is the document; DSL text is an input that expands to elements. No invisible two-way sync — the complexity that rotted mermollusc does not exist here. |
| D2 | Zoom model | **Deep zoom** (Prezi-style frames, present mode, LOD) | "Large levels of zoom in/out" confirmed. Frames are narrative waypoints; LOD keeps huge sheets fluid. |
| D3 | Syntax stance | **Native DSL + Mermaid import** | A small clean grammar (hybrid arrows + blocks); Mermaid/DOT import via translators, pragmatic subset grown against fixtures (mermollusc's proven approach). |
| D4 | Runtimes | **Web-only** at launch | Pure static WASM app (GitHub Pages–hostable); the only server component is the collab relay. Native shells are explicitly out of scope for v1.0. |
| D5 | CRDT engine | **Loro** | Rust-native, rich containers (map, movable-list, tree, text) that map 1:1 onto a scene graph. First-class Rust API, WASM target. |
| D6 | DSL ↔ canvas | **Expand-to-elements** | Typing DSL produces live, individually-editable elements (one-way). Re-apply regenerates. Optional pinning of user-adjusted positions. |
| D7 | Performance target | **10k elements fluid** (60fps pan/zoom) | Calibrates LOD, culling, display-list caching. Not Miro-class 100k — that's a post-1.0 LOD-tier project. |
| D8 | Collab MVP | **Local-first + live rooms** | Boards live in OPFS/IndexedDB; "share" spins up a room: live presence, cursors, CRDT sync, periodic server snapshots. No accounts. |
| D9 | Renderer | **wgpu + Vello** | GPU vector rendering, zoom-independent quality. Text: cosmic-text/parley. Fallback path for non-WebGPU browsers is a designed milestone (see §8, R3). |
| D10 | UI chrome | **egui** (egui_wgpu) | Immediate mode, WASM-ready, coexists with Vello via render callbacks. Scene and chrome are separate render paths. |
| D11 | Auto-layout | **Pure-Rust layout engine** | No ELK/elkjs. Staged engines: layered (sugiyama) + tree/radial + lane/slab + grid; orthogonal router as its own milestone. Biggest engineering risk (R3). |
| D12 | Board file | **CRDT-native `.e6p` + exports** | Native = Loro snapshot, autosaved to OPFS. Exports: SVG, PNG, JSON dump. Git-versioning happens via exports, not the native file. |
| D13 | Launch families | **All 15 mermollusc families + DOT import** | Flowchart, sequence, C4, block, network, cloud, state, ER, class, requirement, gitGraph, timeline, mindmap, pie, gantt. Destination scope, sequenced in DSL waves (§11). |
| D14 | Board tools v1 | **All four bundles** | Core drawing kit (pen/shapes/connectors/text/sticky/image) + sketch theme + frames/present + library/layers/minimap. |
| D15 | License | **AGPL-3.0-or-later** | Parity with mermollusc. Icon packs: only AGPL-compatible licenses bundled; vendor cloud packs user-loaded, never redistributed. |
| D16 | Backend v1 | **Relay + snapshots** | Single self-hostable Rust binary (axum + SQLite): WS rooms, token room-auth, Loro snapshot persistence, history GC. App stays static. |
| D17 | Release strategy | **Big-bang v1.0** | No public release until the full scope lands. Internal milestones (§11) keep progress reviewable; risk acknowledged (R5). |
| D18 | DSL flavor | **Hybrid: arrows + blocks** | Mermaid-familiar edges (`a --> b`, `a -->\|yes\| b`) + D2-style blocks for nesting/containers/frames. |

## 3. Non-goals for v1.0

- Native desktop/mobile shells (the Rust core keeps them cheap to add later).
- Accounts, SSO, per-board permission tiers (tokens only; auth lives behind the relay seam).
- 100k+ element boards (10k target; LOD architecture leaves headroom).
- Any canvas↔text two-way patching. The DSL is an input/expansion mechanism, period.
- IE-grade browser support; we target evergreen Chrome/Edge/Firefox/Safari with a defined
  degradation ladder (§8).

## 4. System architecture

Cargo workspace. The core/shell purity rule is inherited from mermollusc's contract:
**core crates are pure** (no IO, no logging, no panic outside exhaustive-match asserts; errors
are `Result` values), **shell crates own all impurity** (GPU, DOM, network, storage, logging).

```
                         ┌──────────────────────────── shell ────────────────────────────┐
                         │  app (UI, API, CLI, MCP)   relay (axum, native bin)           │
                         │  winit·wgpu·egui·Vello     rooms·tokens·snapshots             │
                         └───────▲──────────────────────────────▲───────────────────────┘
                                 │ display-list / events        │ WS: updates + presence
┌────────────────────────────────┴──────────────────────────────┴───────────────────────┐
│ editor   tools state machine · hit-test · transforms · selection · connections        │
├───────────────────────────────────────────────────────────────────────────────────────┤
│ ui (egui chrome)      render (Vello display list, LOD, sketch)      collab (sync glue)│
├───────────────────────────────────────────────────────────────────────────────────────┤
│ dsl (native parser + mermaid/DOT import)   layout (layered·tree·lane·grid·router)     │
├───────────────────────────────────────────────────────────────────────────────────────┤
│ doc (Loro document mapping, undo)          scene (elements, geometry, spatial index)  │
└───────────────────────────────────────────────────────────────────────────────────────┘
```

Dependency rule: arrows point downward only; no core crate imports a shell crate. Enforced by
review + a CI `cargo-modules`/`cargo-deny` check where practical.

### Crate map

| Crate | Kind | Owns |
|-------|------|------|
| `scene` | core | Element model (closed enum of kinds), geometry, typed IDs, z-order, spatial index (quadtree), LOD tier definitions, hit-test primitives |
| `doc` | core | The Loro mapping: containers ↔ scene operations, transactions, undo integration, snapshot import/export, JSON dump |
| `dsl` | core | Native DSL lexer/parser (spanned errors, recovery), printer, Mermaid→DSL translators (family by family), DOT importer |
| `layout` | core | Pure layout engines: layered (sugiyama), tree/radial, lane/slab (sequence, gitGraph, timeline), grid (block, gantt), chart (pie), orthogonal router; deterministic, seeded, property-tested |
| `render` | core | Scene → cached Vello display list: styles, sketch-mode stroke roughening (seeded, cache-only — never stored), text shaping cache hooks, SVG writer, SVG→PNG rasterization (resvg), LOD tier application, viewport culling |
| `editor` | core | Tools state machine (select/pen/eraser/shape/line/connector/text/sticky/comment/image/frame/pan), selection model, connection gestures, alignment and distribution |
| `collab` | core+shell-traits | Sync glue: Loro update batching/throttling, presence model, reconnect/backoff policy, room token handling (transport injected via trait) |
| `ui` | shell | egui panels: toolbar, outline, layers, inspector, library, dialogs, menus, theme (light/dark/sketch preview) |
| `app` | shell, native and wasm | Board API, CLI, MCP, browser bridge, eframe rendering, presentation, clipboard and persistence |
| `render-worker` | shell, wasm | dedicated PNG rasterization worker (resvg off the main thread) |
| `relay` | shell, native | axum server: WS rooms, token auth, SQLite (rooms/snapshots/GC), rate limits, single-binary deploy + Dockerfile |

Build/dev tooling: `trunk` for the web app, `wasm-pack`-compatible wasm32 target, `cargo` + a
root `Makefile` fan-out (`make check` runs fmt, Clippy and tests, `make build-web` runs Trunk)
mirroring mermollusc's uniform-targets discipline.

## 5. Data model (the Loro mapping)

One Loro `LoroDoc` per board. Containers:

| Container | Type | Holds |
|-----------|------|-------|
| `meta` | map | title, theme, created-at, settings |
| `elements` | map (id → sub-map) | per-element fields: `kind`, geometry (`x,y,w,h,rot`), style (`fill,stroke,stroke_width,sketch_seed`), text (for text elements), payload refs |
| `zorder` | movable list | element IDs in paint order — index = z |
| `tree` | tree | logical membership: frames ⊃ groups ⊃ elements (membership is logical, *not* spatial nesting) |
| `dsl_blocks` | map (id → text) | DSL source of diagram blocks; expansion output carries provenance `(block_id, node_key)` |

- Local boards mint sequential IDs. Shared boards derive 64-bit keys from the Loro peer ID
  and a per-instance sequence. Their high bit separates them from local IDs. The actual
  keys travel in the document as `el_*` and `grp_*` strings. A joining browser starts
  with an empty replica so local defaults cannot overwrite the shared title.
- **Coordinates:** absolute board coordinates on every element. Frame/group moves propagate to
  members as explicit transactions (move-together), which keeps the renderer and hit-tester
  trivially simple. Revisit only if move-together churn proves costly under collab.
- **Freehand strokes:** quantized delta-compressed point arrays (`i32` lists); smoothing and
  roughening are render-time, derived, never stored.
- **Undo/redo:** Loro's undo manager scoped per participant; one gesture = one transaction.
- **Snapshots:** `doc.export(.snapshot())` → `.e6p`; relay and OPFS store snapshots plus tails of
  binary updates for cheap incremental sync.
- Element labels and comments use the element map’s string field. Concurrent edits to a single label resolve at field granularity.

## 6. Scene & rendering pipeline

### Board command boundary

`app::BoardApi` owns the document, selection, gestures, camera, tool options,
clipboard and presentation. The UI collects input and submits typed `BoardCommand`
values to an in-process dispatcher. The editor reduces pointer events into document
operations. The native and web hosts own rendering, storage, platform dialogs and
external transport. This keeps pointer input local even when no network is available.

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
top-level @names against live elements, after checking write permissions.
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
runs without WebGPU or an editor instance.

Per frame: `doc → scene cache → culled, LOD-filtered display list → Vello pass` composed with
the egui pass on one shared wgpu surface.

- **Canvas viewport:** the camera uses physical pixels relative to the canvas. The shell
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
- **Shape lighting** in `render::lighting` maps the fill colour to five
  object-relative gradient stops. Vello, SVG and the gallery mesh share
  these stops. PNG export rasterizes the SVG.
- **Scene inset** uses the sampled slide before the camera rotation and
  shear. The UI projects the inverse viewport corners over a clipped
  preview. A timed locator event controls visibility on seek and replay.
- **Diagram templates** in `editor::templates` supply nodes and edges for both
  previews and insertion. The app creates a frame and resolves anchors to newly
  minted IDs before committing the edit. Playback interval and looping belong
  to the controller and never modify the shared document.
- **Spatial index:** loose quadtree over element AABBs, maintained incrementally; queries are
  viewport-cull, hit-test, and marquee.
- **LOD tiers (D7):** t0 full fidelity; t1 (element < ~12px screen) simplified strokes, text
  dropped for rect placeholders; t2 (zoomed way out) frames/chunks render as labeled blocks with
  counts. Tier choice is per-element from the zoom transform.
- **Display-list caching:** display list fragments cached per frame-region with damage tracking;
  panning re-projects, editing invalidates only touched fragments.
- **Sketch theme:** seeded jitter (deterministic per element + zoom bucket) applied when building
  fragments, so it looks hand-drawn without polluting geometry or collaborating as churn.
- **Text:** egui draws a rotated label overlay above Vello. Text being edited is drawn once by the inline editor.
- **Export:** the SVG writer serializes scene objects. PNG uses resvg in a dedicated web worker or in-process on native.
  The web raster buffer is capped at 256 MiB. SVG embeds uploaded PNG and JPEG data.
  The rasterizer loads the same Ubuntu Light font bundled with egui. JSON is a lossy scene dump for grepping (D12).

### Templates, paths and camera motion

The editor catalog builds local scene objects from geometry and a palette.
The UI paints thumbnails from those objects. The app translates them into a
free region and remaps local anchors and forward button references to document
IDs before committing the insertion. Generated paths use frame provenance and
the root frame ID. Custom paths store a shared frame ID in diagram metadata.
Order remains independent of paint order. Containment determines a topic's
immediate parent. Ordinary documents without paths retain board-wide playback.

Animation references use `@name` in the authoring view. A Loro element can
carry a unique `alias`. Unnamed elements derive a reference from their kind
and handle. The editor resolves only reference operands before compiling or
saving. Stored operands retain their numeric IDs across renames and reordering.
The UI and API format them with current names on read. Concurrent naming
conflicts produce a binding error until the user disambiguates the names.

Copy and duplicate expand a selected frame to its members and contained frames.
After allocating all the new IDs the app restores membership, group boundaries,
connector targets and script references in a single document commit.

New Agile layouts pair lane headers and badges by frame and lane ordinal in
generator provenance. The document derives counts in its materialized read
model from visible sticky centers. Geometry, visibility, membership, deletion
and snapshot changes invalidate the counts. Editing a badge clears its
counter role in the same commit, so undo restores the live count.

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
Display copies receive transforms and updated connector ports
before camera rotation. The document, undo log and collaboration stream stay
unchanged during playback. Repeated zoom projects the stage at nested scales,
with bounded copies and a clock that wraps. A linked scene starts on a later
tick so cycles consume no recursive stack. The player carries overshoot
up to one destination clip duration to avoid accumulating frame delays. Navigation stores at most 32 prior
animation poses. Source errors reach the author before save or preview.

The tutorial embeds runnable examples, syntax and suggested edits in
`TUTORIAL.md`. A separate local controller owns an initially empty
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

## 7. The DSL ("mol") and importers

Hybrid arrows + blocks (D18). Sketch:

```
board "Payment redesign" { theme: sketch }

frame "Overview" { target: flow-auth }        // present-mode waypoint

flow "Auth flow" as flow-auth {
  start[Start] --> gate{Valid?}
  gate -->|yes| db[(User DB)]
  gate -->|no| err("Reject")
}

seq "Login" { alice ->> bob: "hello"; bob -->> alice: "hi" }

er "Shop" { CUSTOMER ||--o{ ORDER : places }

mind "Roadmap" { e6paint { collab { relay }  dsl { mermaid-import } } }
```

- Header keyword selects the family (the one mermollusc idea worth keeping); block braces give
  one consistent grammar instead of 15.
- `flow`/`state`/`er`/`class`/`req`/`block`/`cloud`/`network` share the arrow/statement core;
  `seq`/`git`/`timeline`/`gantt`/`pie`/`mind` have family-specific statements with shared lexing.
- Expansion (D6): parse → layout → stamp elements with provenance → insert as a locked-until-
 ungrouped set; **Re-apply** regenerates from source, honoring per-element `pin` flags.
- **Mermaid import:** family-by-family translators mermaid-text → `mol` (pragmatic subset,
  fixture-grown, located errors), then the same expansion path. **DOT import:** digraph/graph →
  `flow`. Import lives in `dsl` so the app only ever knows one pipeline.

## 8. Renderer path (D9/R3) — resolved (M8)

Primary and only paint path: **Vello on WebGPU** (evergreen 2026 browsers). The earlier
"degradation ladder" idea was resolved during M8 by eliminating it:

- eframe is compiled with its default feature set — `wgpu` on, `glow` off — so egui itself
  can only paint through wgpu. If adapter acquisition fails, eframe errors before the app
  is constructed; if `wgpu_render_state` is somehow absent anyway, `E6App::new` returns an
  error and the app refuses to start. Blitting any CPU-raster fallback texture would itself
  require a working wgpu queue, so an in-app software canvas is structurally unreachable —
  a fallback that cannot run is noise, and per the fail-loudly contract it does not exist.
- The resvg CPU rasterizer lives where it works: **offscreen PNG export** in `render`
  (`rasterize_view`), reusing the same SVG scene path as `export_svg`.
- WebGL2/`tiny-skia` (porting Vello fragments) was rejected: high effort, and it cannot
  rescue the only environment that needs rescue (no WebGPU at all).

## 9. Collaboration (D8/D16)

- **Transport:** WebSocket to relay. Two channels multiplexed: `sync` (binary Loro updates,
  snapshot exchange) and `presence` (ephemeral JSON: cursor, selection, name, color — never in
  the CRDT).
- Rooms use opaque edit and view tokens without accounts (§3).
  The relay reports access at join and rejects edits from view-only participants.
  The client keeps editing disabled until the relay grants access. Public room creation
  supports cross-origin POST requests from the static client. The response grants tokens
  for that new room alone. Browser tests explicitly enable rectangle geometry logging.
  The relay omits board contents from its normal logs.
- **Session modes (web):** a page opened via a share link is *room-first* — board content
  comes exclusively from the room; the local demo seed, OPFS restore, and autosave slot stay
  out of the way (a joiner's local board can never leak into someone else's room). Pages can
  point at any relay with `?relay=https://…` (validated http(s)); without it, the local dev
  default applies. Reset is restricted to local boards outside a room. Local restoration
  completes before editing starts. A failed restore disables autosave until reset or a
  successful reload to protect the existing snapshot.
- Clients send full Loro updates after committed changes and on a writable reconnect.
  The relay distributes batches and persists periodic snapshots to SQLite. New participants
  receive a snapshot before the access level. A pending ping retains its original deadline
  until a pong arrives or the connection times out.
- **Offline:** everything is local-first; edits queue as Loro updates and merge on reconnect
  (CRDT semantics, no conflict UI in v1; concurrent *moves* are last-writer-wins per field —
  documented, acceptable at 10k-element-board scale for now).
- **Self-host:** one binary + SQLite file; TLS terminates at the user's reverse proxy or the
  bundled rustls option; official demo relay deployed separately (Fly.io or similar).

## 10. Performance plan (D7)

Budget: 60fps pan/zoom at 10k elements, interactive (≤100ms) tool gestures on 1k-element
selections, board load ≤ 1.5s warm.

- Culling via the quadtree; LOD tiers as in §6; fragment caching; shaping cache.
- Layout and Mermaid/DOT import and expansion run on the main thread in v1.0
  (measured cheap: the 10k-board display rebuild is ~0.29 ms; imports are
  user-triggered and small). PNG export rasterization runs in a dedicated wasm
  worker (§14, post-v1.0); layout/import/expansion move there only when latency
  shows up in practice. The postMessage design needs no shared memory, so no
  COOP/COEP headers either way.
- WASM size budget: ≤ 5 MB gz total; measured in CI; fonts subset, allocator decision
  deferred to measurement (verify-in-spike). Walking-skeleton measurement (vello 0.11 +
  wgpu 30 + eframe 0.37, release + wasm-opt): **6.88 MB raw / 2.50 MB gz** — budget met
  with headroom.
- Benchmarks: `criterion` for layout/index/hot loops; a scripted "torture board" (10k mixed
  elements) replayed headlessly in CI smoke builds.

## 11. Milestones (internal ladder to the big-bang v1.0, D17)

| M | Name | Exit criteria (all internal; no public release before v1.0) |
|---|------|-------------------------------------------------------------|
| M0 | Walking skeleton | Workspace + CI; eframe/egui/Vello app runs in browser; pan/zoom viewport; `make check` gate green |
| M1 | Scene core | Loro doc mapping, elements, select/move/undo, OPFS autosave + restore, JSON dump |
| M2 | Whiteboard kit | ✅ Pen/shapes/connectors/text/sticky, image embeds, align/distribute, group/lock (flat tags; the nested tree lands with frames), z-order, sketch theme |
| M3 | Deep zoom | ✅ Frames + membership (attach-on-create/reattach-on-move), present mode with animated camera, minimap, library + layers panels, LOD v1 (skip <2px, placeholder <12px), torture-board bench ~0.38 ms/16 ms |
| M4 | DSL wave 1 ✅ + wave 2 ✅ + wave 3 ✅ | `mol` parser (spanned errors, recovery), canonical printer with round-trip, wave 1: flow/state/mind + Mermaid flowchart import; wave 2: seq (lane layout), er/class (member lists + `<|--` inheritance), provenance + re-apply (lock = pin); wave 3: git/timeline/pie/gantt chart blocks |
| M5 | Multiplayer ✅ | Relay binary, rooms + tokens, presence, snapshot persistence, offline queue + reconnect |
| M6 | Closeout ✅ | Read-only room tokens (view-only peers rejected at the relay), deep room-doc compaction (`COMPACT_EVERY_BATCHES`) |
| M7 | Exports + interchange ✅ | SVG export (vector, content-bounds viewBox), JSON export, PNG export (resvg raster), DOT import → mol flow, share links (room + token in the URL, clipboard copy, query-param join) |
| M8 | Hardening ✅ | Fallback question **resolved** (single Vello/WebGPU paint path; missing render state refuses to start — see §8), fail-loudly sweep (no silent `let _ =`/implicit defaults; chart rows error loudly), canvas a11y label (`WidgetInfo`/`Role::Canvas`), docs pass, security review (cargo-audit in CI, exit 0 — no vulnerabilities; transitive *unmaintained* warnings via loro→im/sized-chunks accepted upstream), perf budget proof (10k-board display rebuild ~0.29 ms of 16 ms; wasm 4.67 MB gz of 5 MB) → **v1.0** |

Waves exist to keep each milestone demonstrable in-repo; per mermollusc's §0.11, exactly one
branch/PR in flight at a time.

## 12. Engineering contract (mermollusc DNA, Rust-ified)

To be canonized in `AGENTS.md` at M0; summary:

1. **Fail loudly, no fallbacks** — errors are `Result`s returned to a boundary that surfaces
   them; no empty catches, no silent defaults. Retries with backoff for real network flakiness
   are allowed; they are not fallbacks.
2. **Pure core, impure shell** — core crates: no IO, no logging, no `unwrap`/`expect` outside
   exhaustive-match asserts; clippy pedantic subset denies in CI. Shell crates own GPU/DOM/net.
3. **Don't guess** — claims trace to source, spec, or a command. Unverified library behavior is
   a marked *verify-in-spike* item, never an assumption (this document has several, on purpose).
4. **Docs move with code** — `DESIGN.md` + per-crate README updated in the same change; `PLAN`
   status snapshots at milestone boundaries, not per-line rot.
5. **One branch, one PR** (hard rule, inherited verbatim in spirit from mermollusc §0.11).
6. **Supply chain** — new deps ≥24h old at pin time, `cargo audit` + `cargo vet` in CI,
   `Cargo.lock` committed, MSRV pinned; bundled assets (fonts, icons) carry source URL + license
   + pinned commit, AGPL-compatible only.
7. **Testing pyramid** — property tests (proptest) for DSL round-trip, layout determinism, scene
   ops; display-list goldens for render; Playwright e2e for the web shell; benches for hot paths.

## 13. Risk register

| ID | Risk | Mitigation |
|----|------|------------|
| R1 | Pure-Rust orthogonal routing underdelivers (ELK-grade ports/labels/clusters is months) | Router is its own milestone (M6) with a graded spec; wave-1/3 families don't depend on it; escape hatch preserved: a `LayoutProvider` trait keeps a JS/elkjs provider possible without call-site changes |
| R2 | Vello/wgpu WASM size or init cost busts the budget | Measured: 2.50 MB gz at the walking skeleton, 3.59 MB gz with the Loro document layer (budget 5 MB) — on track; monitor per milestone |
| R3 | Non-WebGPU browsers degrade badly | Fallback ladder designed as M8 deliverable, not an accident; LOD is the enabler |
| R4 | Loro API churn / missing container semantics | Scene↔doc mapping isolated in `doc` crate (thin seam); doc tests pin behavior; Loro snapshot format versioned in `.e6p` header |
| R5 | Big-bang release starves feedback | Internal demo boards + torture-board CI keep quality visible; milestones are reviewable in-repo even without public tags |
| R6 | 15-family scope creep re-inflates the mermollusc problem | One shared statement/arrow core in `dsl` (D18) — families are thin ASTs over one grammar, one layout contract |

## 14. Open questions (parked, decide at the marked milestone)

- DSL name/branding beyond "mol" (informal) — decide at M4. *(informal "mol" stuck; revisit
  only if it ever ships as a standalone tool)*
- Element coordinate model: absolute-only (current) vs frame-relative transforms — revisit if
  collab move-churn shows up (M3). *(M3 shipped absolute-only; no churn observed)*
- Read-only room tokens & board listing UX — M5. **Resolved (M6):** read-only tokens shipped;
  board listing stays out of scope (share links are the discovery path).
- Share-link encoding size cap vs OPFS-based sharing — M7. **Resolved (M7):** links carry
  room id + token in the query string; boards themselves stay in the room's server snapshot.
- Official demo relay hosting (Fly.io vs VPS) — parked; `cargo run -p e6-relay` and
  `E6PAINT_RELAY_ADDR` are the supported story for v1.0.
- Accessibility scope for v1.0 — **Resolved (M8):** keyboard completeness (tool shortcuts,
  undo/redo, Esc/Enter editing) plus a labeled canvas node (`WidgetInfo`/`Role::Canvas`).
  **Extended (post-v1.0):** a hidden aria-live region announces board/selection
  changes on web (`E6App::board_announcement`); per-element canvas coverage
  remains post-v1.0.
- Web Worker offload for layout/import/expansion (§10) — did not ship in v1.0
  (main thread measured cheap); park until import latency shows up in practice.
  **Partially resolved (post-v1.0):** PNG rasterization moved to a dedicated
  wasm worker (`crates/render-worker`, trunk pre-build hook) — dense boards
  export without freezing the page. Layout/import/expansion stay on the main
  thread until latency shows up.
- Reconnect e2e — Playwright's offline emulation cannot sever an established
  loopback WebSocket, so the pong-timeout reconnect cannot be triggered in
  browser tests; the detection logic is unit-tested (collab::pong_timed_out)
  and the machinery runs against the live relay in practice.
