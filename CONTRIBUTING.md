# Contributing to e6paint

Read the [operating contract](AGENTS.md) and [architecture](DESIGN.md) before
changing code. Use [private reporting](SECURITY.md) for security issues.
For a first tour of the editor, follow the [quickstart](docs/quickstart.md).

## Publish a release

Set `[workspace.package].version` in `Cargo.toml`, refresh `Cargo.lock` with
`cargo update --workspace`, and merge the version change
after CI passes. Push a matching `vMAJOR.MINOR.PATCH` tag from `main` to run
the release workflow. The tag must match the workspace version exactly.

The workflow builds and checks separate desktop, server, CLI, and MCP archives on
macOS, Windows, and Linux for AMD64 and ARM64. It publishes the web, relay, and server
images to GHCR and creates a GitHub release with the native archives, static
web bundle, and SHA-256 checksums in the notes and `SHA256SUMS` asset.
The [release guide](docs/releases.md) lists the archive names and image tags.

Rerun failed jobs from the tag's workflow first. If release automation on
`main` has since been repaired and the release is still unpublished, rebuild
the existing tag using the current workflow. The archives and images are built
from the tagged commit.

```sh
gh workflow run deployment.yml --ref main -f release_tag=vMAJOR.MINOR.PATCH
```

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
  generate a local token and `curl` for HTTP requests. Use the [client instructions](docs/releases.md#connect-an-agent)
  for your MCP client.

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
| Multiplayer | `E6PAINT_RELAY_DB=target/dev-relay.db cargo run --locked -p e6-relay` alongside the web app | Use **Share → Share edit link** and open the link in a second browser profile. |
| Automation | `cargo build --locked -p e6-app --features native-tools --bins` | Follow the [CLI example](README.md#cli) or [MCP setup](MCP.md). |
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
- Dependabot checks Cargo and GitHub Actions weekly. Both have a three-day
  [cooldown](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference#cooldown)
  from release for version updates. Security updates are exempt. When
  incorporating a version update manually, check the release timestamp,
  since the PR creation date can be later.

### Editing the guides

The CLI and MCP server bundle the [setup](MCP.md), [API](API.md),
[animation](ANIMATION.md), [tutorial](TUTORIAL.md), and
[agent skill](.agents/skills/e6paint/SKILL.md) guides. Build the native tools
and run `target/debug/e6paint-cli guide setup`, substituting `api`, `animation`,
`tutorial`, or `skill` for the other guides. The tutorial headings, examples,
and exercises feed the editor. The animation instruction table supplies
inline help. The MCP example table runs as an integration test.

## Verify the change

```sh
cargo test -p e6-app --features native-tools --test interfaces
cargo test -p e6-editor
make fmt
make check
```

Use the first two commands for focused feedback. `make check` runs
`make fmt-check`, `make lint` and `make test` for the workspace. It checks
formatting, denies Clippy warnings on native targets and runs Rust tests.

Pull requests and pushes to `main` use standard Ubuntu runners. Deployment
checks build and run the packaged desktop, server, CLI and MCP tools on both
AMD64 and ARM64. The server image jobs wait for both Linux packages to pass.
Tagged releases and release recovery also require the same package checks
on macOS and Windows for both architectures.

### Formal verification for recovery and data integrity

Start with the [illustrated verification guide](docs/formal-verification.md)
for the behaviors each model covers, deliberate faults the checks must catch
and the inputs the Rust property tests generate.

**Lean** proves properties of pure recovery and synchronization policies.
**TLA+** describes concurrent event sequences, which TLC explores within
explicit model bounds. [The runner](formal/check.py) compares audited Lean
policies with compiled production Rust decisions, then gives the Rust
transition tables to TLC. SQLite and browser integration tests cover the
I/O used to apply those decisions.

#### Run the checks

Install [Elan](https://lean-lang.org/install/), a Java runtime (CI uses Temurin
21), and Python 3. Rust comes from the repository toolchain. Run from the
repository root.

```sh
make formal
```

The runner uses [Lean 4.28.0](formal/lean/lean-toolchain), installed by Elan
on the first run, and downloads the official [TLC 1.7.4
release](https://github.com/tlaplus/tlaplus/releases/tag/v1.7.4) under
`target/formal/`. It verifies the jar's pinned SHA-256 digest before running
it. Set `TLA2TOOLS_JAR=/path/to/tla2tools.jar` to use an existing copy of that
exact release. After tool installation and `cargo fetch --locked`, the checks can run offline. TLC uses
one worker and opens a local JVM monitoring socket. The GitHub Actions
`formal` job runs the same command, alongside the Rust and browser builds.

#### Vector editing

Review the [canvas journeys](UX.md) and [expected outcomes](formal/editor.tsv)
before editing the model. The table is hand-written. Never regenerate it from
observed results. Each row specifies the starting selection, action, resulting
selection type and observable effect. Update the example and its rationale
together when a user-facing decision changes.

The [probe](crates/app/examples/editor_probe.rs) creates two disjoint squares
with centers (150, 150) and (350, 150) through the board API. A clockwise
quarter turn with the second pivot at (300, 150) must leave centers at
(150, 150) and (300, 200). Grouping instead yields (250, 50) and (250, 250).
The resize experiment doubles width with one square already turned. Only
Shift doubles height too. Intersection leaves one selected object with zero
regions. Undo restores the original elements and selection.

[Lean](formal/lean/Editor.lean) proves properties of integer quarter turns
and the finite editing decisions. [TLC](formal/tla/Editor.tla) checks the
Rust observations against independent transition rules, including six
deliberately wrong decisions. The four modes abstract away coordinates and
each probe starts with a fresh fixture. Undo in this model is the immediate
inverse of the structural edit. These checks do not prove continuous
floating-point geometry, arbitrary histories, clipping or UI reachability.
The [browser journeys](e2e/shapes.spec.js) exercise pointer input, selection
history, handle transitions and painted pixels separately.

[Layout examples](formal/layout.tsv) list the expected leading edges of
four squares in spatial order, independent of layer order. The sides measure
20, 40, 30 and 80. The outer centers are 20 and 350, so equal center spacing
is 110. The available span is 380 and occupied width is 170, so three equal
gaps measure 70 each. Lean computes the coordinates, the board probe checks
both axes and Undo, and [TLC](formal/tla/Layout.tla) checks the anchors and
adjacent distances independently. The overlap case lives in the editor tests.

#### Local recovery

The native and web GUI both call the same [Rust recovery
transition](crates/app/src/storage/recovery.rs) before accepting an initial
read, scheduling an automatic snapshot write, or resetting local data.
A genuine absence in the primary slot allows the first-run seed. A missing
named demo copy or a read or decode error puts the board in a protected
session where automatic writes are blocked. Only an explicit local reset
reopens that session for saving.

| Check | How it connects to implementation |
| --- | --- |
| [Lean policy](formal/lean/Recovery.lean) | Proves when seeding and automatic writing are allowed, and that protection lasts for an arbitrarily long sequence of requests before reset. [Audit.lean](formal/lean/Audit.lean) checks the expected theorem statements and their transitive axioms. |
| [Rust probe](formal/rust_probe.rs) | Compiles the same source file the app uses. The runner compares all 18 state and event decisions against the executable Lean policy, including when a late read result or early write request is ignored. |
| [TLA+ model](formal/tla/Recovery.tla) | TLC explores the transition table emitted by the compiled Rust probe. Independent history variables track whether the first read is pending and whether it failed. The invariants compare the production decisions to that history, and a check requires every input to remain enabled. The runner also injects a write in the protected state and requires TLC to report the specific violated invariant. |
| Host tests | The [browser tests](e2e/board_controls.spec.js) exercise corrupt snapshots and a permission error whose text resembles a missing file. The [native storage test](crates/app/src/storage.rs) injects a partial staging write and checks that the previous snapshot stays readable. |

#### Multiplayer handshake and relay recovery

The [collaboration architecture](DESIGN.md#9-collaboration) shows the runtime
queues. The [formal runner](formal/check.py) links finite policy decisions to
compiled Rust. A shared room model then exercises those decisions against the
same journal transitions used for storage checks.

```mermaid
flowchart TD
    accTitle: Formal checks and implementation evidence
    accDescr: The runner compares decisions from audited Lean policies with compiled Rust, then gives the Rust decisions to TLC. A client and journal share a trace. Host tests exercise real storage and sockets.
    Lean["Lean policy and theorem audit"] --> Match["Compare finite decisions"]
    Rust["Compiled production Rust policy"] --> Match
    Match --> Emit["Export Rust transition table"]
    Emit --> TLC["TLC traces and violation checks"]
    Emit --> Session["RoomSync"]
    Journal["RoomJournal"] --> Session
    Session --> TLC
    Journal --> TLC
    Storage["Pinned replay and checkpoint jobs"] --> TLC
    Host["Production relay and browser"] --> IO["WebSocket, SQLite, and IndexedDB tests"]
```

| Boundary | Production entry points | Evidence |
| --- | --- | --- |
| Join and reconnect | [Session policy](crates/collab/src/session.rs) via `handle_ws_event` and `flush_sync` in [app.rs](crates/app/src/app.rs) | [Lean](formal/lean/Handshake.lean), [Rust probe](formal/handshake_probe.rs), [TLA+](formal/tla/Handshake.tla). A fresh snapshot and grant gate each connection. A mutation attempts an early send after reconnect. |
| Receipts | [Receipt tracker](crates/collab/src/commits.rs) | [Lean](formal/lean/Receipt.lean), [Rust probe](formal/receipt_probe.rs), [TLA+](formal/tla/Receipt.tla). A receipt confirms only its matching send. TLC rejects a mutation that accepts a retired receipt. |
| Browser outbox | [Record and leave policies](crates/collab/src/outbox.rs), [host handoff](crates/app/src/room_outbox.rs), [IndexedDB adapter](crates/app/src/room_outbox.js) | [Lean](formal/lean/Outbox.lean), [Rust probe](formal/outbox_probe.rs), [TLA+](formal/tla/Outbox.tla). Deletion uses the keys captured at send time, even when another edit arrives before the receipt. |
| Delivery | [Interruption policy](crates/relay/src/delivery.rs), [socket writer](crates/relay/src/outbound.rs) | [Lean](formal/lean/Delivery.lean), [Rust probe](formal/delivery_probe.rs), [TLA+](formal/tla/Delivery.tla). Edit gaps require a new snapshot. Cursor gaps can be skipped. |
| Room access | [Role policy](crates/relay/src/access.rs) after credential lookup in [store.rs](crates/relay/src/store.rs) | [Lean](formal/lean/RoomAccess.lean), [Rust probe](formal/access_probe.rs), [TLA+](formal/tla/RoomAccess.tla). Mutations allow viewer writes, admin-to-admin invitations, or sharing owner credentials. Each must fail. |
| Receipt across reconnect | `flush_sync`, `retry_room` and `TAG_COMMITTED` in [app.rs](crates/app/src/app.rs) | [Lean composition](formal/lean/RoomSync.lean), [TLA+ session](formal/tla/RoomSync.tla), [Rust retry regression](crates/collab/tests/room_sync.rs). Send IDs remain distinct from journal positions even when a rejected or interrupted first write leaves the retry at position one. |
| Durable publication | `accept` in [room.rs](crates/relay/src/room.rs), then `run_connection` in [lib.rs](crates/relay/src/lib.rs) for the wire receipt | [TLA+ room journal](formal/tla/RoomJournal.tla) keeps disk state separate from reply stages and network delivery. TLC rejects publication or receipt before commit and pruning before a replacement checkpoint. |
| Pinned replay and joins | `read_view` and `replay` in [store.rs](crates/relay/src/store.rs), snapshot cache in [room.rs](crates/relay/src/room.rs) | [TLA+ relay storage](formal/tla/RelayStorage.tla) rejects a split read and a join using a stale cache. SQLite tests read across a concurrent checkpoint and writes to another room. |
| Checkpoint prefix | `start_checkpoint` in [room.rs](crates/relay/src/room.rs), `checkpoint_source` and `checkpoint` in [store.rs](crates/relay/src/store.rs) | [TLA+ checkpoint prefixes](formal/tla/CheckpointPrefix.tla) tests writes during preparation, stale jobs, and encoding or pruning past the captured sequence. |
| Backup and restore | [Maintenance commands](crates/relay/src/store/maintenance.rs) use the database lease and production replay. | SQLite tests verify committed WAL data, grants, and rejection of damaged history or stale sidecars. The [image smoke test](deploy/images/smoke.sh) joins a restored room on a fresh volume. |

Run the matching production tests when changing these boundaries.

- **Browser.** The [collaboration tests](e2e/collab.spec.js) exercise lost and
  unrelated receipts, reconnects, and local journal isolation between room
  links. They also inject IndexedDB failures and damaged records.
- **Relay.** The [WebSocket tests](crates/relay/src/lib.rs) exercise real grants,
  queue overflow, failed appends, and damaged rooms. The actor tests cover edits
  and joins while checkpoint preparation waits. The [worker test](crates/relay/src/room_work.rs)
  checks reserved capacity at the minimum pool size. Acquire the narrowest
  permit first so waiting checkpoint jobs leave shared capacity available.

#### Review a formal change

Start from an observable failure and trace its path through production. For
example, after a retry, an old receipt must leave the new capture intact.
Read the theorem **and its definitions** before looking at the proof. Check
that its premises can hold on a real input. A proof of a weaker statement
can pass every kernel check. The [Lean validation guide](https://lean-lang.org/doc/reference/latest/ValidatingProofs/)
and [benchmark audit](https://arxiv.org/abs/2606.29493) explain this distinction.

- The [reviewed inventory](formal/guard.py) lists the required theorem names,
  decision counts, model bounds and invariants. Each Lean theorem needs a
  separate type check and a dependency audit. The runner replays compiled
  declarations using the pinned toolchain's `leanchecker` and independently
  checks transitive dependencies against an allowlist of just `propext`.
  It compiles two bad versions of a receipt theorem. The audit must reject
  both the custom axiom and the extra premise that assumes the conclusion.
  Avoid [native proof shortcuts](https://lean-lang.org/doc/reference/latest/Axioms)
  and changes to the elaborator or kernel settings.
- Inspect the reachable state graph and the traces. [TLC state constraints](https://dl.tlapl.us/tlatoolbox/doc/model/spec-options-page.html)
  can discard entire behaviors. The runner rejects unreviewed configuration
  directives and requires completed exploration with a minimum state count
  for each model. It then deliberately asks TLC
  to disprove claims that risky states are unreachable. Each injected fault
  must produce the named violation with a multi-state trace. A syntax error,
  a crash or a failure at initialization fails the check.
- Treat changes to an audit, the runner, workflow, bounds, guards or expected
  failures as specification changes. Review those diffs independently from
  generated proofs. A contributor able to replace both the checks and the
  implementation can also remove safeguards. The source checks detect common
  shortcuts and cannot establish the intent of arbitrary code.

#### Assumptions and limits

- The six component probes exercise finite Rust decisions. The composed
  Lean probe checks all 16 combinations of role, lane and interruption against
  the compiled access, session and delivery tables. The outbox probe uses
  the receipt transition to decide whether to release captured keys.
- RoomSync bounds one tracked client to two sends and two journal entries.
  A second edit follows the first capture. A retry sends both keys after
  reconnect. TLC must reach a stale receipt during retry, a later edit left
  behind by a valid receipt and a checkpointed retry after a staged crash.
  Interruptions are inputs. Queue overflow is explored in Delivery. The
  Rust test adds a third edit during retry and exercises the leave warning.
  The host wiring, transaction boundaries and event classification still
  need browser and relay tests.
- The journal and replay models track one room and three edits. The checkpoint
  model tracks four edits and includes overlapping jobs. The delivery model
  uses a two-entry queue and four edits. The storage models assume atomic SQLite
  transactions, `synchronous=FULL` honored by the filesystem, and snapshots
  that represent the applied Loro history.
- The models check safety. Browser retention, token issuance, Loro and SQLite
  internals, cross-room contention, and eventual network delivery lie outside
  their scope. Production tests cover the relevant IndexedDB, WebSocket, and
  SQLite behavior, including backup and restore. [Collaboration architecture](DESIGN.md#9-collaboration)

#### Change a checked policy

1. Describe the user-visible invariant and a bad sequence it must reject.
2. Update the Rust policy, Lean proof, probes, and TLA+ model together. Put
   environmental preconditions beside the claim. Keep failure, reset, grant,
   and crash cases reachable in TLC.
3. Run `make formal` and the matching host tests. Use the event or journal
   operation from a TLC counterexample to add an I/O regression test when needed.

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
native checks, formal checks, web build and audit. Include the browser test
results in your PR.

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
