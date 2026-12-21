# e6paint

[![CI](https://github.com/e6qu/e6paint/actions/workflows/ci.yml/badge.svg)](https://github.com/e6qu/e6paint/actions/workflows/ci.yml)

Draw diagrams, run a workshop or turn an infinite whiteboard into a zoomable
presentation. Use the editor in a browser with WebGL 2 or on your desktop.
You can also edit a board from the command line, an HTTP client or an AI agent.

**[Open the board](https://e6qu.github.io/e6paint/)** · [Quickstart](docs/quickstart.md) · [Board guide](UX.md) · [Terminology](docs/terminology.md)

[Desktop downloads and first-run instructions](docs/releases.md)

## Quick start

- **Draw** — Press N and click to place a blank sticky note. Double-click to
  add text. Press S to draw a shape and drag a violet dot to connect it.
- **Present** — Try [the template gallery](https://e6qu.github.io/e6paint/?demo=1)
  and press Play on a presentation. Choose **Edit slide** to open an editable
  copy that saves on this device. To add the template to an existing board,
  open **Templates** from that board.
- **Paint with code** — Play [Shader Lab](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/1)
  for 20 linked effects. Jump to [Fire](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/4),
  [Ink](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/5),
  [Fog](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/6)
  [Terrain](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/7),
  [Kaleido](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/13)
  or [Tunnel](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/20).
  Open **Shader code** during playback to try a formula, or **Edit code** to save changes.
  Use **Animation → Code → + Shader** to [animate a shape you draw](ANIMATION.md#fragment-shaders).
- **Explore** — [Planets: Extended Edition](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/1)
  runs for 24 minutes 50 seconds. Press Space to start. Follow the clocks, fuel
  and mass through 20 landings and a Venus balloon flight. The [mission notes](docs/planets.md)
  link to the route, sunsets and [archive observations](docs/flight-images.md).
- **Animate** — [Start the interactive tutorial](https://e6qu.github.io/e6paint/#demo/lesson/1)
  or choose **Tutorial** at the top left of the board.
  Build a scene from scratch, then
  make it move. Pause the example and drag a shape to set a position key in your script.
  [Follow the lessons](TUTORIAL.md) or [look up an instruction](ANIMATION.md#reference).

The editor saves your local board on this device. Use **Main menu → Save board
file** for an editable `.e6p` copy, **Open board file** to load it, or **Upload
image** to add a PNG or JPEG. [Board files and images](UX.md#save-and-export)

To work together, [create a room](UX.md#share-a-board-or-a-view).

## Board API, CLI and MCP

Download the separate CLI and MCP executables from the
[release archives](docs/releases.md). Substitute their paths in the examples.
To build the editor and both tools from source, run
this command from the repository root after installing
[the build prerequisites](CONTRIBUTING.md#prerequisites).

```sh
cargo build --locked -p e6-app --features native-tools --bins
```

### CLI

Start a temporary board with no window. This example uses a local token.
Keep this shell open so the CLI inherits the same token.

```sh
export E6PAINT_API_TOKEN="$(openssl rand -hex 32)"
target/debug/e6paint-cli serve &
host=$!
```

Once the host is listening, place a sticky, label it by name and save a PNG.

```sh
target/debug/e6paint-cli create '{"name":"idea","kind":"Sticky","bounds":{"min":{"x":80,"y":40},"max":{"x":260,"y":220}}}'
target/debug/e6paint-cli label '{"id":"@idea","text":"First draft"}'
target/debug/e6paint-cli read
target/debug/e6paint-cli screenshot board.png
```

Open `board.png` to check the result. Run `target/debug/e6paint-cli --help` to
list operations, `target/debug/e6paint-cli create --help` for one input schema
or `target/debug/e6paint-cli guide api` for the full reference. Use `kill "$host"`
when finished. To see edits in a desktop window, start `target/debug/e6-app --api`
in place of `serve`. See [host options and persistence](API.md#choose-a-host).

### MCP

Choose one connection for your Model Context Protocol (MCP) client.

**Private board over stdio** — Let the client start its own board. In Codex,
register the binary from the repository root and start a new session.

```sh
codex mcp add e6paint -- "$PWD/target/debug/e6paint-mcp"
```

**Shared board over Streamable HTTP** — To work on the same board as the CLI,
keep the host above running. Register it and launch Codex in that shell.

```sh
codex mcp add e6paint --url http://127.0.0.1:7456/mcp --bearer-token-env-var E6PAINT_API_TOKEN
codex
```

Check `/mcp` and ask *“Use e6paint to draw a yellow circle and show me a
screenshot.”* The agent can inspect the PNG and continue editing. Only connect
trusted clients. They can change, export or reset the board.

See [MCP setup](MCP.md) for other clients, switching connections, saving a
private board, attaching a local browser, `e6paint-mcp --connect` and troubleshooting.

### API

Use the same operation and fields across clients. For example, to read a board
from the authenticated host above, run this in the same shell.

```sh
curl --fail-with-body http://127.0.0.1:7456/api/v1/command \
  -H "Authorization: Bearer $E6PAINT_API_TOKEN" \
  -H 'Content-Type: application/json' -d '{"op":"read"}'
```

| Task | CLI after `e6-app` | MCP tool | JSON command for HTTP or `board_command` |
| --- | --- | --- | --- |
| Inspect the board | `read` | `board_read` | `{"op":"read"}` |
| Find a named object | `search '{"query":"@idea"}'` | `board_search` | `{"op":"search","query":"@idea"}` |
| Capture the view | `screenshot board.png` | `board_screenshot` | `{"op":"screenshot"}` |

Named tools take the fields without `op`. In a running browser tab, try
`await window.e6paint.command({op:"read"})` in the developer console.
[API reference](API.md) · [Example MCP tool calls](MCP.md#verify-the-connection) · [Animation guide](ANIMATION.md)

## Self-hosting

Deploy the editor with Terraform, Helm, or Ansible. A multiplayer deployment
uses one active relay per SQLite database, with the web editor able to scale
separately. [Deployment instructions](deploy/README.md) ·
[How multiplayer edits are saved](DESIGN.md#edit-queues-and-commit-order)

## Development

[Contributing and local setup](CONTRIBUTING.md) · [Architecture](DESIGN.md) · [Security and reporting](SECURITY.md)

## License

AGPL-3.0-or-later, verbatim [LICENSE](LICENSE). The board controls use original vector icons.
PNG export uses egui's [Ubuntu Light](https://github.com/emilk/egui/blob/7c0b40402271e8d40cda69f87cf3c2617c2e4382/crates/epaint_default_fonts/fonts/Ubuntu-Light.ttf)
under the [Ubuntu Font Licence 1.0](https://github.com/emilk/egui/blob/7c0b40402271e8d40cda69f87cf3c2617c2e4382/crates/epaint_default_fonts/fonts/UFL.txt).
Vendor icon sets stay user-loaded.

Copyright (c) 2026 Adrian Mârza and e6paint contributors
