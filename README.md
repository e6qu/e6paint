# e6paint

[![CI](https://github.com/e6qu/e6paint/actions/workflows/ci.yml/badge.svg)](https://github.com/e6qu/e6paint/actions/workflows/ci.yml)

*A canvas-first, multiplayer, deeply-zoomable whiteboard where code-drawn diagrams are
first-class citizens.* Rust core, compiled to WebAssembly. Clean-sheet successor to
[mermollusc](https://github.com/e6qu/mermollusc).

**Architecture & decisions:** [DESIGN.md](DESIGN.md) · **Operating contract:** [AGENTS.md](AGENTS.md)
· **License:** AGPL-3.0-or-later

**Try it in your browser:** [e6qu.github.io/e6paint](https://e6qu.github.io/e6paint/) —
the live app, canvas only (WebGPU required).

[Explore the template gallery](https://e6qu.github.io/e6paint/?demo=1) on a
temporary board. Export work you want to keep before leaving the demo. In the
regular editor, open **Templates** to add the same layouts to your saved board.

## Learn animation

[Start the interactive tutorial](https://e6qu.github.io/e6paint/#demo/lesson/1)
or click the book beside Templates. On small screens the book is inside
Templates. Build a scene on a blank practice canvas. Choose a background,
draw a shape, give it a name like `@sun` and write a script that makes it rise. Each lesson
shows an example and the syntax for a change to try. The 17
lessons in five sections lead up to a film with two linked scenes.
Use **Keep on board** after a preview to copy the drawing and current
script into your project.

[Step-by-step lessons](TUTORIAL.md) · [Language reference](ANIMATION.md#reference) · [Practice API](API.md#interactive-lessons)

## The board

e6paint is an infinite whiteboard for native desktops and WebGPU browsers. The same
Rust editor, Loro document and Vello renderer run on both. The first local session opens
an editable sprint retrospective. Later sessions restore your board from browser OPFS
or the native cache. A room link opens the shared document separately. If a local board
cannot be read, autosave pauses to preserve the original file. Export any new work
before closing that session. An explicit reset replaces the local board.

## Working on a board

| Location | Controls |
| --- | --- |
| Top left | Click the title to rename. The branching icon opens Diagrams. Open the three-dot menu to find content, change the view, toggle sketch outlines, export SVG, PNG or JSON, or reset a local board after confirmation. |
| Left | Select objects, insert a template, place a sticky or text, draw shapes and lines, sketch, erase, add frames, stamp symbols or leave a comment. More tools opens image upload and the mol diagram editor. Undo and redo sit below the tools. |
| Top center | With nothing selected, open Templates or the animation tutorial on wide screens. Change shape, fill, border, routing, arrowheads, labels and type size. Arrange, rotate, group, lock, duplicate or delete. A locked object can be selected in Layers to unlock it. |
| Top right | Arrange presentations, manage scenes and triggers, start a local timer, browse comments, see participants, present frames or share the board. Compact screens keep Present and Share visible. |
| Bottom right | Switch to Hand, open the minimap, browse frames and layers, zoom, fit the board and open keyboard help. Click the percentage to toggle the minimap, grid and reduced motion or return to 100%. |

Hover over a toolbar icon to see its name. Drag a note, text, shape, frame or comment directly from the left toolbar
onto the canvas. You can also click a tool and then click the canvas. Drag with a shape
or frame tool to set the size. Right-click a selection for editing and stacking actions.
Right-click blank space to add content or paste at the pointer.

**Drawing** starts with Shapes (S), Sticky note (N) or Pen (P). Click the board
to place a shape or note immediately. Drag on the board to size a shape, or
drag a tool from either toolbar to place one at the drop point. Clicks place
160 × 100 shapes at ordinary zoom. At extreme zoom the displayed width stays
between 40 and 320 logical pixels. The horizontal toolbar offers variations.
Choose a shape, line or connector and click the pin on the right to keep it on
the left toolbar. Click the pin again to remove it. Right-clicking an individual
tool also gives you the pin action. The two looping arrows keep a shape or
connector active for repeated placements. Escape or clicking the active rail
tool returns to selection and ends repeat mode.

Click with the sticky tool or double-click empty space to place a blank
180 × 180 note. Drag with the sticky tool to choose its dimensions.
To add text later, double-click the note or select it and press Enter or F2.
Comments and text boxes open for typing on placement. Hold Shift to
constrain proportions or directions and Alt/Option to draw from the center. Click
a violet dot on a selected shape to grow the diagram. Drag the dot to another shape to
connect them. Drag either end of a selected line to reconnect it. Ctrl/Cmd suppresses
snapping. Double-click a shape or line, press Enter or F2, or start typing to label
it. Single tool keys such as S and O still switch tools after placement. Press
Enter first for a label that starts with a shortcut. Select a line to change its
route, stroke, end markers or label position.

If both fill and outline are hidden, open **Drawing style** in the top toolbar
and choose **Restore outline** or a fill color. This keeps your other preferences.

**Formatting** stays available as you type. Click the font size to choose Sans or Mono,
size, alignment and text color. New sticky notes fit their text automatically.
Pick a size to switch to manual sizing, or enable Auto fit on an older note.
Ctrl/Cmd+B, I and U toggle bold, italic and underline for the whole label.
Use Shift+Enter for another line inside a sticky. Select multiple notes to
format them together. The fill and stroke menus include custom colors and
opacity. Shape fills include hatch and crosshatch. Line styles include
solid, dashed, dotted and dash-dot previews. New objects remember your formatting
choices, including stroke width. Reset drawing defaults in the main menu keeps
your pins. Resizing a selection scales its text without changing those defaults.

**Templates** previews 20 editable layouts in Iris, Coast, Citrus and Midnight.
Move across a presentation cover to preview its scenes. Reduced motion keeps
the cover still. Choose a tile to insert beside your work. Undo removes the whole insertion.
Use Ctrl/Cmd + F in the gallery to search by task, layout or category.
Enter inserts the first match. Shift + Enter presents it. The swatches
preview all four color schemes on the actual layouts.
The gallery includes a daily standup, a retrospective, sprint planning, a Kanban board, a review
workflow, a BPMN approval example, a flowchart, a mind map and an org chart.
**Diagrams** keeps the three quick diagram starters. See the [journey review](UX.md).

New Agile boards count visible stickies by the position of each card's
center beneath a column header. Move a card into another lane to update
both badges. Editing a badge turns it into a manual label. Older boards
keep their original labels.

## Build a presentation on the board

Open **Presentations** with the screen icon at the top right. On a phone,
open **Scenes** first. Start with **+**, choose a template, or select frames
and choose **Create from selected frames**. Use the pen beside the presentation
name to rename the entire deck. The pen beside **Slides** renames one slide.

- **Arrange** — Add a slide beside, below or inside the selected slide. Pan to
  another part of the board and use the plus under the map to add a slide there.
  Drag a slide on the map to move it with its nested slides and attached layers.
  The map icon below the preview moves the entire presentation to your view.
- **Sequence** — The numbers on the map show playback order. Use the arrows in
  the slide list to change that order without moving anything. Click a map region
  or a row to focus it. The fit icon shows the whole presentation.
- **Animate** — Use the motion, timeline and code icons beside the active title.
  Under **Layers**, choose an object to edit its click action. The timeline icon
  next to the Layers tab adds the selected object to the slide's entry animation.
- **Rehearse** — Play the whole deck or start at a slide. Click a nested slide
  to enter it, use ↑ to go up a level and Escape to return to the panel.
  On a custom deck with two or more slides, enable **∞**. Advancing past the
  last slide zooms through a miniature of the first and starts the next lap.

## Project to a TV or second display

On the website, choose the **cast icon** at the top right or **Share → Project
to a display**. During a presentation, use the cast icon beside Overview. On very
narrow screens it lives in **Playback settings**.

- **TV or projector** opens the browser’s [device picker](https://developer.chrome.com/blog/present-web-pages-to-secondary-attached-displays/).
  Use HTTPS or localhost. Support depends on the browser and the receiver.
- **Audience window** opens a clean view. Move it to a connected display.
  Press **F**, double-click, or use the full-screen icon. Allow pop-ups for
  the site if prompted. For Chromecast, use [Chrome’s Cast command](https://support.google.com/chrome/answer/3228332)
  in the audience window and choose the tab source.

You can switch tabs while projecting. Playback and captions continue from the
same clock while the browser lets the page run. Freezing or discarding the
tab, or putting the computer to sleep, can still interrupt projection.
Use the original tab to draw, pan, zoom, navigate slides
or scrub an animation. Viewers see the current board view and scripted
captions. Toolbars, selection handles, collaborator cursors and camera insets
stay on your screen. The audience view uses browser fonts and SVG rendering,
so type and sketch effects can differ slightly.

Choose the active cast icon and **Stop projecting** to disconnect.
Projection started during playback ends when you leave the presentation.
Projection started from the board continues when you return to editing.
Closing the audience window or leaving the site ends the session.

## Interactive presentations

Press the play icon on a presentation tile to insert it and start presenting.

| Template | How to explore |
| --- | --- |
| Ocean explorer | Choose Reef or Deep sea. Each habitat has its own Surface button. |
| Stage cues | Click Spin, Bounce or Close-up to rehearse three independent actions. |
| Falcon 9 launch | Follow [Demo-2](ANIMATION.md#falcon-9-flight-film) from Kennedy to the space station. Jump to any of 40 shots, from the engine layout to Dragon’s final approach and docking. |
| Storyboard | Edit three shots and their camera transitions before presenting. |
| Cutscene | Open the sunrise scene to animate the title, sun and camera on independent tracks. |
| Linked animation | Follow a signal across three slides with automatic handoffs. |
| Infinite zoom | Dive through a repeating geometric scene. Select Infinite out in the timeline to reverse it. |
| Project pitch | Click **Next chapter** to follow a two-step camera move. |
| Zoomable topics | Click a topic to enter it. Click **Map** or press ↑ to return to its parent. |
| Ultrazoom | Travel from orbit to a cell. On the last slide, click the miniature or press → to dive into the first slide again. |
| Infinite garden | Watch a continuous loop of six editable floral patterns. Pause to explore. Reduce motion starts it paused. |

Open the **Scenes** clapperboard at the top right to find scenes and actions across
the page. Click a name to locate it, the pen to edit, or Play to
test it. The counts filter scenes, triggers and scripts. Select an active count
again to show everything. The gallery icon opens the four scene templates.

Each insertion has its own presentation path. Use **Presentations** in the top
right to switch between them after exiting a talk. To group your own frames,
select them together and choose **Arrange → Create presentation**. Use
**Release from presentation** to detach selected custom frames.

**Choreograph a presentation** with the **Camera moves** icon in the selection
toolbar. On narrow screens, use **Arrange → Slide motion…** on a frame or
**Arrange → Presentation button…** on a shape, note or label. The board needs
at least one visible frame.

1. Select a frame to define how the camera enters it during slide navigation.
   Select a button to build a separate route through one or more frames.
2. Click the preview to center the view. Drag a corner to zoom and turn, or
   type the zoom, angle and offsets. Set the duration and easing for each move.
3. Duplicate a move, change its framing and use the arrows to reorder it.
   Play rehearses the sequence on the canvas. Escape brings the draft back.
4. Save once for the whole sequence. Click the button while presenting or
   use **Arrange → Test button**. Delete all moves and save to clear the action.

**Add keyframes** with the timeline icon inside Camera moves. Scrub the
ruler, add an object and reposition it on the stage. Use **Transition** for
a quick slide change, or open **Code** to write motion with variables,
arithmetic, repeat blocks and links to other slides. Select an object track
and open **Actions** to group parts, change text, visibility or color, or name
a cue at the playhead. Add captions to explain close-ups during playback. The [animation
guide](ANIMATION.md) walks through a cutscene, a script and an infinite zoom.
The top playback controls scrub the animation. The bottom controls navigate
the slide path. The board remains editable after you exit.

**Share a specific view** by copying the browser address after selecting a
demo item, opening a slide or zooming into a detail. For example, open
[slide three of Ultrazoom](https://e6qu.github.io/e6paint/?demo=1#demo/ultrazoom/coast/slide/3).
A fresh tab rebuilds that example in a temporary board with playback paused.
Demo links show the built-in content. To share your own slides or edits, use
a collaboration room and copy the view link at the destination. A local
`#board/…` address alone only points into your own saved board.

**Navigating** works at every zoom level. Open the map next to Frames and layers.
Click anywhere on the map to jump or drag the violet viewport to pan. Fit brings the
whole board back into view. Toggle the map with the same icon or use its close button.

**Presenting** starts at the selected frame, the first visible frame or a frame chosen in Frames and
layers. Use the up and down buttons in the presentation path to reorder frames
independently of their stacking order. Home opens the overview. Click a frame to
fly there or use End to reach the last frame. Left and Right step through the path.
Page Up and Page Down also step through frames. Click the counter to jump by
name. Enter advances. Space plays or pauses an animation and advances ordinary slides.
The clock sets playback speed and looping. Press H or use **Hide controls**
in the clock menu for a clean view. Press H again or tap an empty area to restore the controls.
Play starts at five seconds per frame by default. Ultrazoom and Infinite Art
vary the camera's pan and rotation as you dive through a loop.
Use Back to return to the start of the current scripted move, then step back
through earlier moves. Outside a script, Back goes to the previous slide.
Pan and zoom to explore a detail. The house icon returns to the main page
(the gallery in the temporary demo, the board in the editor). Escape always
restores the board view. Reduce motion in the zoom menu switches to instant
transitions.

**Collaboration** runs in the web app. Share creates a relay room and copies the edit
link. Only the creator can copy a separate view-only link. URLs contain access tokens.
The relay defaults to `http://127.0.0.1:8480` for local development. Set
`?relay=https://…` for a hosted relay. Edits and cursor positions travel over WebSocket.
Comments are shared editable annotations. The timer runs on the current device.

**Exports** preserve uploaded images in SVG and PNG. The browser PNG worker limits
the output buffer to 256 MiB (8192 × 8192 pixels at a square aspect ratio). Use SVG
for boards with widely spaced objects.

**Diagram code** accepts mol source, with Mermaid import. Expansion creates editable
board objects and tracks their source for reapplication.

## Quick start

Prerequisites: [rustup](https://rustup.rs) (the pinned toolchain installs itself from
`rust-toolchain.toml`), then `make install-tools` once (adds the wasm32 target + trunk).

```sh
cargo run -p e6-relay # optional local sharing server in a separate terminal
make run-web        # http://localhost:8080 (trunk serve)
make run-native     # native window
make check          # the gate: fmt-check + clippy -D warnings + tests
make build-web      # release web build into crates/app/dist
npm ci              # install the browser test dependencies
npm run pw:install  # once: Chromium for e2e (downloads into ./.playwright-browsers)
npm run test:e2e    # Playwright e2e against the live wasm app (boots trunk serve)
```

On desktop, set `E6PAINT_BOARD_DIR` to a separate directory to work on a different
local board. That directory holds `board.e6p` and the exported files. The default
location remains the e6paint folder in the platform cache.

### Publishing the demo

The [Pages workflow](.github/workflows/pages.yml) builds main with
`/e6paint/` as the public asset path. Each build attempt uploads a uniquely
named site archive. A separate deployment job checks that the current run
lists that exact artifact ID before publishing. If visibility times out,
inspect the run's artifacts and retry the failed job while the archive is
available. Rerun the whole workflow if the artifact has expired.

## Board API, CLI and MCP

[Set up MCP](MCP.md) to let an agent draw, inspect, animate and capture
a board. For a private board in Codex, run these commands from the repo root.

```sh
cargo build --locked -p e6-app
codex mcp add e6paint -- "$PWD/target/debug/e6-app" mcp
```

Open a new session and ask the agent to create a sticky and show a
screenshot. Use the [shared board setup](MCP.md#shared-board-in-codex)
to control the desktop editor or a local browser tab.

Run `cargo build -p e6-app`. Start `target/debug/e6-app --api` for the desktop board
or `target/debug/e6-app serve` for an empty headless board. A second terminal can now
control that board.

```sh
target/debug/e6-app call '{"op":"create","kind":"Rect","bounds":{"min":{"x":80,"y":40},"max":{"x":240,"y":140}},"text":"Review","diagram":{"form":"Diamond"}}'
target/debug/e6-app read
target/debug/e6-app screenshot board.png
target/debug/e6-app tools
target/debug/e6-app schema
```

The HTTP API at `http://127.0.0.1:7456/api/v1/command`, the browser's
`window.e6paint.command` and the MCP tool `board_command` at `/mcp` accept the
same command objects. Each operation also has a CLI subcommand and a named
MCP tool. Agents can use `board_screenshot` to see the editor, then
`board_hit_test` to resolve a pixel to an object. [API.md](API.md) covers configuration, browser attachment,
access control, stateless MCP requests and examples.

## Shortcuts and gestures

- Pan with the wheel, two fingers, Space + drag, or a middle or right drag. Pinch or
  use Ctrl/Cmd + wheel to zoom around the pointer. The board has no scroll boundaries.
- Use V for Select, H for Hand, P for Pen, E for Eraser, S for Shapes, O for Ellipse,
  A for Arrow, L for Line, N for Sticky, T for Text, F for Frame and C for Comment.
  The original 1–9 bindings still select, in order, Select, Hand, Pen, Rectangle,
  Ellipse, Arrow, Text, Sticky and Frame.
- Drag to draw a frame, or click for a default size. Hold Shift to draw a square,
  circle or axis-aligned line. Double-click to edit labels. Escape closes editing.
- Drag empty space for a marquee, Shift-click to toggle membership, Alt/Option-drag
  to duplicate and arrow keys to nudge. Hold Shift for ten-point steps.
- Ctrl/Cmd + C/X/V copies, cuts or pastes board objects. Ctrl/Cmd + A selects all
  visible unlocked objects. Ctrl/Cmd + D duplicates, G groups, Shift + G ungroups,
  Z undoes and Shift + Z redoes. R rotates 15°. Brackets change stacking order.
- Copy or duplicate a frame to include its members and nested slides. Paste
  places the copy beside the board. Cut and Delete act only on selected objects.
- Ctrl/Cmd + F focuses board search. Enter and Shift + Enter cycle through
  visible matches on desktop. Escape closes the results.
  Ctrl/Cmd + Enter expands diagram code.
  Ctrl/Cmd + E exports SVG and Ctrl/Cmd + Shift + E exports PNG.

## Workspace

Workspace DAG, pure core / impure shell ([AGENTS.md](AGENTS.md) §Workspace DAG):

| crate | role |
|-------|------|
| `scene` | elements, geometry, camera, spatial index (pure) |
| `doc` | Loro CRDT board document (meta/elements/zorder, snapshots, undo) |
| `dsl` | native `mol` DSL: flow/state/mind/seq/er/class/git/timeline/pie/gantt + Mermaid/DOT import |
| `layout` | pure-Rust layout engines behind `LayoutProvider` (dagre-style flow, lanes, charts) |
| `render` | scene → Vello display list, LOD, SVG export (pure) |
| `editor` | tools, selection, gestures |
| `collab` | presence, throttling, transport port, share-query parsing |
| `ui` | egui board controls, selection inspector and overlays |
| `render-worker` | WebAssembly PNG export worker |
| `app` | Board API, eframe desktop and web hosts, HTTP, MCP and CLI |
| `relay` | axum collab server: rooms, write/read tokens, snapshots, compaction — `E6PAINT_RELAY_ADDR`, `E6PAINT_RELAY_DB`, `E6PAINT_COMPACT_EVERY` env |

`reference/mermollusc` is a read-only reference clone, excluded from the repo.

## License

AGPL-3.0-or-later, verbatim [LICENSE](LICENSE). The board controls use original vector icons.
PNG export uses egui's [Ubuntu Light](https://github.com/emilk/egui/blob/7c0b40402271e8d40cda69f87cf3c2617c2e4382/crates/epaint_default_fonts/fonts/Ubuntu-Light.ttf)
under the [Ubuntu Font Licence 1.0](https://github.com/emilk/egui/blob/7c0b40402271e8d40cda69f87cf3c2617c2e4382/crates/epaint_default_fonts/fonts/UFL.txt).
Vendor icon sets stay user-loaded.

Copyright (c) 2026 Adrian Mârza and e6paint contributors
