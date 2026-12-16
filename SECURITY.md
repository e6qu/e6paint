# Security policy

## Supported versions

The 1.0.x series receives security fixes.

## Reporting a vulnerability

Report vulnerabilities privately through
[GitHub Security Advisories](https://github.com/e6qu/e6paint/security/advisories/new).
Include the version, affected host, reproduction steps and impact. Remove
tokens, room URLs and private board content. Keep security reports out of
public issues.

Expect an acknowledgment within a few days and a fix or mitigation plan
before public disclosure.

## Protect your board

- **Local storage.** The web editor saves your board in the browser's
  origin private file system. Clearing site data can remove your work.
  Protect desktop board directories and exported files as private data.
- **Room links.** Anyone with an edit link can change the room. A viewer
  can read the board and participate in presence. Protect both links as
  secrets. The [relay](DESIGN.md#9-collaboration) stores unencrypted
  snapshots in SQLite. Host it on infrastructure you trust and use TLS
  through a reverse proxy for remote access. The default development relay
  is `http://127.0.0.1:8480`.
- **API and MCP.** Only authorize trusted clients. They can read board
  content, capture screenshots, export data and make destructive changes.
  Keep the [API listener](API.md#choose-a-host) on loopback. Without a token,
  local processes can control the board. Set `E6PAINT_API_TOKEN` on the host
  and client. The [browser bridge](API.md#connect-a-local-web-board) requires
  a token. Enter it only in the trusted local tab.
- **Projection.** Check the audience view before presenting. Anyone watching
  the display sees the current viewport and captions. [Stop projection](UX.md#project-to-a-tv-or-second-display)
  before moving to private material.

## Known accepted risk

CI runs `cargo audit` and must stay free of vulnerabilities. The project
accepts the unmaintained dependency advisories for `im` and `sized-chunks`
in the transitive Loro dependency chain. [Audit instructions](CONTRIBUTING.md#dependency-audit)
