# e6paint

[![CI](https://github.com/e6qu/e6paint/actions/workflows/ci.yml/badge.svg)](https://github.com/e6qu/e6paint/actions/workflows/ci.yml)

*A canvas-first, multiplayer, deeply-zoomable whiteboard where code-drawn diagrams are
first-class citizens.* Rust core, compiled to WebAssembly. Clean-sheet successor to
[mermollusc](https://github.com/e6qu/mermollusc).

**Architecture & decisions:** [DESIGN.md](DESIGN.md) · **Operating contract:** [AGENTS.md](AGENTS.md)
· **License:** AGPL-3.0-or-later

**Try it in your browser:** [e6qu.github.io/e6paint](https://e6qu.github.io/e6paint/) —
the live app, canvas only (WebGPU required).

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
| Top left | Click the title to rename. Open the three-dot menu to find content, change the view, toggle sketch outlines, export SVG, PNG or JSON, or reset a local board after confirmation. |
| Left | Toggle Select and Hand, insert a template, place a sticky or text, draw shapes and lines, sketch, erase, add frames, stamp symbols or leave a comment. More tools opens image upload and the mol diagram editor. Undo and redo sit below the tools. |
| Above a selection | Adjust color and stroke, arrange, rotate, group, lock, duplicate or delete. A locked object can be selected in Layers to unlock it. |
| Top right | Start a local timer, browse comments, see participants, present frames or share the board. Compact screens keep Present and Share visible. |
| Bottom right | Browse frames and layers, zoom, fit the board and open keyboard help. Click the percentage to toggle the minimap, grid and reduced motion or return to 100%. |

Drag a sticky note, text, rectangle, frame or comment directly from the left toolbar
onto the canvas. You can also click a tool and then click the canvas. Drag with a shape
or frame tool to set the size.

**Presenting** starts at the first visible frame, or at a frame chosen in Frames and
layers. Use the on-screen arrows, Left/Right, Space or Enter. The camera moves through
the board, then shows the active frame and objects centered inside it. Escape or Exit
restores the working view. Frames follow paint order.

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
- Ctrl/Cmd + F opens board search. Ctrl/Cmd + Enter expands diagram code.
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
| `app` | eframe shell: native + web |
| `relay` | axum collab server: rooms, write/read tokens, snapshots, compaction — `E6PAINT_RELAY_ADDR`, `E6PAINT_RELAY_DB`, `E6PAINT_COMPACT_EVERY` env |

`reference/mermollusc` is a read-only reference clone, excluded from the repo.

## License

AGPL-3.0-or-later, verbatim [LICENSE](LICENSE). The board controls use original vector icons.
PNG export uses egui's [Ubuntu Light](https://github.com/emilk/egui/blob/7c0b40402271e8d40cda69f87cf3c2617c2e4382/crates/epaint_default_fonts/fonts/Ubuntu-Light.ttf)
under the [Ubuntu Font Licence 1.0](https://github.com/emilk/egui/blob/7c0b40402271e8d40cda69f87cf3c2617c2e4382/crates/epaint_default_fonts/fonts/UFL.txt).
Vendor icon sets stay user-loaded.

Copyright (c) 2026 Adrian Mârza and e6paint contributors
