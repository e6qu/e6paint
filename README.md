# e6paint

[![CI](https://github.com/e6qu/e6paint/actions/workflows/ci.yml/badge.svg)](https://github.com/e6qu/e6paint/actions/workflows/ci.yml)

Draw diagrams, run a workshop, or turn a whiteboard into a zoomable presentation.
Edit in the browser or desktop app, or work on a board through the CLI, HTTP, or MCP.

**[Try it on GitHub Pages](https://e6qu.github.io/e6paint/)** · [Install](#install) · [Quickstart](docs/quickstart.md) · [Board guide](UX.md)

[![The E6Paint editor showing the Sprint retrospective board](docs/images/editor.png)](https://e6qu.github.io/e6paint/)

## Install

Download the `e6paint-desktop` archive from the [latest release](https://github.com/e6qu/e6paint/releases/latest).
Choose `arm64` for Apple Silicon or other Arm computers and `amd64` for 64-bit Intel or AMD.
Check the download against its SHA-256 checksum in the release notes.

| System | Start the editor |
| --- | --- |
| macOS | Extract the `macos` `.tar.gz`. In Terminal, run `./e6paint-desktop` from the extracted folder. [First-launch help](docs/releases.md#macos) |
| Linux | Extract the `linux` `.tar.gz`. Run `./e6paint-desktop` from the extracted folder. [Linux requirements](docs/releases.md#linux) |
| Windows | Right-click the `windows` `.zip`, choose **Extract All**, then open `e6paint-desktop.exe`. [First-launch help](docs/releases.md#windows) |

For Docker, run the web editor and open [localhost:8080](http://127.0.0.1:8080/).
Boards are saved in your browser.

```sh
docker run --rm -p 127.0.0.1:8080:8080 ghcr.io/e6qu/e6paint-web:v1.2.1
```

[CLI and MCP downloads](docs/releases.md#cli-and-mcp) · [Server setup with SQLite](docs/releases.md#run-the-server)

## Pick a guide

| If you want to | Start here |
| --- | --- |
| Draw, present, share, or export | [Quickstart](docs/quickstart.md) · [Board guide](UX.md) · [Terminology](docs/terminology.md) |
| Create or find presentations, animations and shaders | [Work area](UX.md#create-and-browse-the-work-area) · [Shape paint and rotation](UX.md#paint-and-rotate-a-shape) · [API commands](API.md#create-and-browse-the-work-area) |
| Plan work and automate edits | [Agile boards](UX.md#manage-an-agile-board) · [Mermaid, BPMN, Gantt and DAGs](UX.md#generate-and-edit-diagrams) · [Macros](UX.md#record-a-macro) |
| Learn the editor | [Tutorial and board tour](https://e6qu.github.io/e6paint/#demo/tutorial) · [Six hands-on shader lessons](https://e6qu.github.io/e6paint/#demo/tutorial/shaders) · [Workshop guide](TUTORIAL.md) |
| Install the editor or automate a board | [Release downloads](docs/releases.md) · [CLI and API](API.md) · [MCP guide](MCP.md) · [Agent skill](.agents/skills/e6paint/SKILL.md) |
| Self-host or understand multiplayer | [Single-binary server](deploy/README.md#single-binary-server) · [Deployment](deploy/README.md) · [Netcode](DESIGN.md#9-collaboration) · [Security](SECURITY.md) |
| Contribute | [Developer setup](CONTRIBUTING.md) · [Architecture](DESIGN.md) · [Lean and TLA+ checks](CONTRIBUTING.md#formal-verification-for-recovery-and-data-integrity) |

## Explore the demos

- [Template gallery](https://e6qu.github.io/e6paint/?demo=1) for editable boards and presentations. Select **Edit slide** to save an editable copy on this device.
- [Shader Lab](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/1) for 20 animated effects. Open **Shader code** to try a formula. [Fragment shader reference](ANIMATION.md#fragment-shaders)
- [Planets: Extended Edition](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/1) for 20 landings and a Venus balloon flight. [Mission notes](docs/planets.md) · [Archive observations](docs/flight-images.md)

## Board API, CLI and MCP

Install the [released executables](docs/releases.md) or [build from source](CONTRIBUTING.md#run-the-app).
The examples below use the executables on your PATH.

### CLI

Start a temporary board with no window. This example uses a local token.
Keep this shell open so the CLI inherits the same token.

```sh
export E6PAINT_API_TOKEN="$(openssl rand -hex 32)"
e6paint-cli serve &
host=$!
```

Once the host is listening, place a sticky, label it by name and save a PNG.

```sh
e6paint-cli create '{"name":"idea","kind":"Sticky","bounds":{"min":{"x":80,"y":40},"max":{"x":260,"y":220}}}'
e6paint-cli label '{"id":"@idea","text":"First draft"}'
e6paint-cli read
e6paint-cli screenshot board.png
```

Open `board.png` to check the result. Run `e6paint-cli --help` to
list operations, `e6paint-cli create --help` for one input schema
or `e6paint-cli guide api` for the full reference. Use `kill "$host"`
when finished. To see edits in a desktop window, start `e6paint-desktop --api`
in place of `serve`. See [host options and persistence](API.md#choose-a-host).

### MCP

Use the robot button or [connect an agent](docs/releases.md#connect-an-agent)
to your saved board with browser OAuth. No E6Paint installation is required. To share your
desktop or headless board with an agent, follow the [shared board guide](MCP.md#shared-board).

### API

Use the same operation and fields across clients. For example, to read a board
from the authenticated host above, run this in the same shell.

```sh
curl --fail-with-body http://127.0.0.1:7456/api/v1/command \
  -H "Authorization: Bearer $E6PAINT_API_TOKEN" \
  -H 'Content-Type: application/json' -d '{"op":"read"}'
```

| Task | CLI after `e6paint-cli` | MCP tool | JSON command for HTTP or `board_command` |
| --- | --- | --- | --- |
| Inspect the board | `read` | `board_read` | `{"op":"read"}` |
| Find a named object | `search '{"query":"@idea"}'` | `board_search` | `{"op":"search","query":"@idea"}` |
| Capture the view | `screenshot board.png` | `board_screenshot` | `{"op":"screenshot"}` |

Named tools take the fields without `op`. In a running browser tab, try
`await window.e6paint.command({op:"read"})` in the developer console.
[API reference](API.md) · [Example MCP tool calls](MCP.md#verify-the-connection) · [Animation guide](ANIMATION.md)

## Self-hosting

Run `e6paint-server` to serve the editor, room relay, SQLite storage, board HTTP
API, CLI and MCP from one executable. The web and relay images can also be
deployed with Terraform, Helm, or Ansible.
[Server install](docs/releases.md#run-the-server) · [Deployment instructions](deploy/README.md) ·
[How multiplayer edits are saved](DESIGN.md#edit-queues-and-commit-order)

## Development

[Contributing and local setup](CONTRIBUTING.md) · [Architecture](DESIGN.md) · [Security and reporting](SECURITY.md)

## License

AGPL-3.0-or-later, verbatim [LICENSE](LICENSE). The board controls use original vector icons.
The emoji picker uses a subset of [Noto Emoji Regular](https://raw.githubusercontent.com/emilk/egui/21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67/crates/epaint_default_fonts/fonts/NotoEmoji-Regular.ttf)
from the same pinned font crate, copyright 2013 Google Inc.
[Open Font License 1.1](crates/render/fonts/OFL.txt). HarfBuzz 15.2.0
`hb-subset` selected the characters in `crates/ui/src/emoji.rs` with
`--no-hinting` to produce `crates/render/fonts/Emoji.ttf`.

The export renderer uses [Ubuntu Light](https://raw.githubusercontent.com/emilk/egui/21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67/crates/epaint_default_fonts/fonts/Ubuntu-Light.ttf)
and [Hack Regular](https://raw.githubusercontent.com/emilk/egui/21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67/crates/epaint_default_fonts/fonts/Hack-Regular.ttf)
from `epaint_default_fonts` 0.38.0.
[Ubuntu font license](https://raw.githubusercontent.com/emilk/egui/21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67/crates/epaint_default_fonts/fonts/UFL.txt) ·
[Hack font license](https://raw.githubusercontent.com/emilk/egui/21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67/crates/epaint_default_fonts/fonts/Hack-Regular.txt)
Vendor icon sets stay user-loaded.

Copyright (c) 2026 Adrian Mârza and e6paint contributors
