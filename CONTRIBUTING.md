# Contributing to e6paint

Read the [operating contract](AGENTS.md) and [architecture](DESIGN.md) before
changing code. Use [private reporting](SECURITY.md) for security issues.
For a first tour of the editor, follow the [quickstart](docs/quickstart.md).

## Prerequisites

These instructions use a macOS or Linux shell. After cloning, run commands
from the repository root.

- Install Git, Make, a native compiler and linker, and [rustup](https://rustup.rs/).
  For example, use the Xcode command line tools on macOS or `build-essential`
  on Ubuntu. Rustup reads [rust-toolchain.toml](rust-toolchain.toml) here
  and installs Rust 1.98.1, rustfmt, Clippy and the WebAssembly target.
- For the web build, install Trunk and the matching wasm-bindgen CLI with
  `make install-tools`. Use a browser with WebGL 2 to run the editor.
- For browser tests, install Node.js with npm. The
  [lockfile](package-lock.json) pins Playwright. The native tests need
  permission to bind loopback ports.
- The [authenticated CLI walkthrough](README.md#cli) uses `openssl` to
  generate a local token and `curl` for HTTP requests. Install the Codex CLI
  only if you want to follow the Codex registration examples. Other MCP
  clients can use [the stdio configuration](MCP.md#other-local-clients).

## Get the source

Fork the repository if you need your own push remote. Substitute your fork's
URL below in that case.

```sh
git clone https://github.com/e6qu/e6paint.git
cd e6paint
rustc --version
cargo fetch --locked
```

Check [open pull requests](https://github.com/e6qu/e6paint/pulls) before
starting. The project keeps one working branch and one open PR at a time.
Coordinate outstanding work before creating a branch from current `main`.

```sh
git switch main
git pull --ff-only
git switch -c docs/clarify-setup
```

Replace `docs/clarify-setup` with a short name for your change.
If you cloned a fork, keep `main` current with the upstream repository
before branching.

## Run the app

Pick the environment you need. Start each long-running process in its own
terminal. Stop it with Ctrl+C or close the desktop window.

| Environment | Commands | Check |
| --- | --- | --- |
| Desktop | `make run-native` | A board opens in a native window. |
| Web | `make install-tools` once, then `make run-web` | Open the local URL Trunk prints, usually `http://localhost:8080`. |
| Multiplayer | `E6PAINT_RELAY_DB=target/dev-relay.db cargo run --locked -p e6-relay` alongside the web app | Choose **Share** and open the room link in a second browser profile. |
| Automation | `cargo build --locked -p e6-app` | Follow the [CLI example](README.md#cli) or [MCP setup](MCP.md). |
| All native targets | `make build-native` | Find development binaries under `target/debug/`. |

To isolate desktop edits, run `E6PAINT_BOARD_DIR="$PWD/target/dev-board" make run-native`.
Use one writer per directory. The web app stores local work per browser
origin. Room links grant access to data on the relay. Keep links and API
tokens out of logs, screenshots and commits.

## Make a change

- Find the owning crate in the [crate map](DESIGN.md#crate-map). Keep I/O
  and error reporting at the shell boundary. Return `Result` or `Option`
  from the core. Propagate errors and show failures to the caller.
- Add a regression test for a bug or a focused test for new behavior.
  Tests follow the same lints as production code. Return `Result` and use
  `?` for fallible operations. See the [interface tests](crates/app/tests/interfaces.rs).
- Keep UI, API, CLI and MCP behavior consistent. For a command change,
  check the input schema, named tools, permissions and error messages.
- Update crate docs and affected guides in the same change. Update
  [DESIGN.md](DESIGN.md) when a boundary or invariant changes. Use the
  [glossary](docs/terminology.md) for user-facing names.
- Pin stable dependencies at least 24 hours after release in
  `[workspace.dependencies]` and commit `Cargo.lock`. For bundled assets,
  record the source URL, pinned commit and AGPL-compatible license. Vendor
  icon sets remain user-loaded.

### Editing the guides

[MCP.md](MCP.md), [API.md](API.md), [ANIMATION.md](ANIMATION.md) and
[TUTORIAL.md](TUTORIAL.md) ship inside the app. Rebuild before checking
`target/debug/e6-app guide setup`. Substitute `api`, `animation` or
`tutorial` for `setup` to read the other guides. Preserve the tutorial's
section and lesson headings, example fences and exercise prompts. The
animation instruction table supplies editor help. The MCP example table
runs as an integration test.

## Verify the change

```sh
cargo test -p e6-app --test interfaces
cargo test -p e6-editor
make fmt
make check
```

Use the first two commands for focused feedback. `make check` runs
`make fmt-check`, `make lint` and `make test` for the workspace. It checks
formatting, denies Clippy warnings on native targets and runs Rust tests.

### Web and browser checks

```sh
make install-tools
cargo clippy -p e6-app --target wasm32-unknown-unknown -- -D warnings
make build-web
npm ci
npm run pw:install
npm run test:e2e
```

The release build lands in `crates/app/dist/`. Keep the wasm-bindgen CLI
version in the [Makefile](Makefile) aligned with the workspace crate and both
workflows. [CI](.github/workflows/ci.yml) checks gzip sizes of at most 5 MiB
for the app and 2 MiB for the PNG worker.

The npm script builds the app and relay, then runs Chromium with one worker.
[Playwright](playwright.config.js) reuses servers on ports 4173 and 8480.
Stop unrelated servers first. The test relay writes `target/e2e-relay.log`
and `target/e2e-relay.db`. To isolate a failure, try
`npm run test:e2e -- --grep tutorial --headed`. If Chromium is missing,
run `npm run pw:install` from the repository root.

### Mobile browser checks

Install Google Chrome locally. `npm run pw:install` downloads Chromium and
Playwright Firefox. Run `npm run test:mobile` with a graphical session.
It serves a release build on port 4180. The [mobile suite](e2e/demos.mobile.js)
opens every template with WebGPU disabled, checks rendered pixels after
rotation, taps through a presentation, tests pinch gestures and checks startup
errors. Chrome uses DevTools touch points. Firefox receives DOM touch events.

These are desktop engines with phone-sized viewports. For Android verification,
open the deployed gallery on a phone in both Chrome and Firefox. Check rotation
during playback, two-finger pan and zoom, text editing with the keyboard open,
and returning from the background. Record the device, browser version and any
graphics errors with the results.

### Dependency audit

```sh
cargo install --locked cargo-audit
cargo audit
```

Review findings against the [security policy](SECURITY.md). CI runs the
native checks, web build and audit. Include the browser test results in your PR.

## Submit a pull request

1. Review `git status --short` and `git diff --check`. Stage only the intended
   files. Review `git diff --cached` and run `git diff --cached --check`.
2. Commit with one subject line of at most 80 characters. Use ordinary Git
   author metadata and omit the body, trailers and AI attribution.
3. Push with `git push -u origin HEAD` and open one PR against `main`.
   Describe the user-visible change, how to reproduce it, what you tested
   and any remaining limits. Include before and after images for UI changes.
4. Push revisions to the same branch. Wait for passing CI. An authorized
   maintainer squash-merges with an explicit one-line subject and empty body.

## Publishing the demo

The [Pages workflow](.github/workflows/pages.yml) publishes `main` with
`/e6paint/` as the public asset path. Each build uploads a uniquely named
archive. Deployment waits for the matching artifact ID. If that times out,
check the run's artifacts and retry the failed job while the archive is
available. Rerun the whole workflow if the artifact expired. Check the
[live board](https://e6qu.github.io/e6paint/) and
[gallery](https://e6qu.github.io/e6paint/?demo=1) after deployment.
