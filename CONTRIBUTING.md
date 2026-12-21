# Contributing to e6paint

Read the [operating contract](AGENTS.md) and [architecture](DESIGN.md) before
changing code. Use [private reporting](SECURITY.md) for security issues.
For a first tour of the editor, follow the [quickstart](docs/quickstart.md).

## Publish a release

Set `[workspace.package].version` in `Cargo.toml`, refresh `Cargo.lock` with
`cargo update --workspace`, and merge the version change
after CI passes. Push a matching `vMAJOR.MINOR.PATCH` tag from `main` to run
the release workflow. The tag must match the workspace version exactly.

The workflow builds and checks separate desktop, CLI, and MCP archives on
macOS, Windows, and Linux for AMD64 and ARM64. It publishes the web and relay
images to GHCR and creates a GitHub release with the native archives, static
web bundle, and checksums.
The [release guide](docs/releases.md) lists the archive names and image tags.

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
| Multiplayer | `E6PAINT_RELAY_DB=target/dev-relay.db cargo run --locked -p e6-relay` alongside the web app | Use **Share → Share edit link** and open the link in a second browser profile. |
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

### Formal verification for recovery and data integrity

Use formal checks for decisions where a mistake can lose acknowledged work,
overwrite existing data, or prevent recovery. Use Lean for a functional
rule or an invariant over arbitrarily long sequences. Use TLA+ and TLC for
a protocol with competing events, retries, or partial progress. Keep a
production test at each I/O boundary where an abstraction discards details.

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
exact release. With both tools installed, the checks run offline. TLC uses
one worker and opens a local JVM monitoring socket. The GitHub Actions
`formal` job runs the same command, alongside the Rust and browser builds.

Open [Recovery.lean](formal/lean/Recovery.lean) with the Lean VS Code
extension to inspect goals while editing. For the proof file alone, run
`cd formal/lean && lean -DwarningAsError=true Recovery.lean`. Use the full
`make formal` check before submitting because it audits the exported proofs
and exercises the Rust implementation and the TLA+ model.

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
compiled Rust, and exercises storage models separately.

```mermaid
flowchart TD
    accTitle: Formal checks and implementation evidence
    accDescr: The runner compares decisions from audited Lean policies with compiled Rust, then gives the Rust decisions to TLC. Separate models and host tests cover storage and real I/O.
    Lean["Lean policy and theorem audit"] --> Match["Compare finite decisions"]
    Rust["Compiled production Rust policy"] --> Match
    Match --> Emit["Export Rust transition table"]
    Emit --> TLC["TLC traces and violation checks"]
    Models["Separate storage models"] --> TLC
    Host["Production relay and browser"] --> IO["WebSocket, SQLite, and IndexedDB tests"]
```

| Boundary | Production entry points | Evidence |
| --- | --- | --- |
| Join and reconnect | [Session policy](crates/collab/src/session.rs) via `handle_ws_event` and `flush_sync` in [app.rs](crates/app/src/app.rs) | [Lean](formal/lean/Handshake.lean), [Rust probe](formal/handshake_probe.rs), [TLA+](formal/tla/Handshake.tla). A fresh snapshot and grant gate each connection. A mutation attempts an early send after reconnect. |
| Receipts | [Receipt tracker](crates/collab/src/commits.rs) | [Lean](formal/lean/Receipt.lean), [Rust probe](formal/receipt_probe.rs), [TLA+](formal/tla/Receipt.tla). A receipt confirms only its matching send. TLC rejects a mutation that accepts a retired receipt. |
| Browser outbox | [Record and leave policies](crates/collab/src/outbox.rs), [host handoff](crates/app/src/room_outbox.rs), [IndexedDB adapter](crates/app/src/room_outbox.js) | [Lean](formal/lean/Outbox.lean), [Rust probe](formal/outbox_probe.rs), [TLA+](formal/tla/Outbox.tla). Deletion uses the keys captured at send time, even when another edit arrives before the receipt. |
| Delivery | [Interruption policy](crates/relay/src/delivery.rs), [socket writer](crates/relay/src/outbound.rs) | [Lean](formal/lean/Delivery.lean), [Rust probe](formal/delivery_probe.rs), [TLA+](formal/tla/Delivery.tla). Edit gaps require a new snapshot. Cursor gaps can be skipped. |
| Room access | [Role policy](crates/relay/src/access.rs) after credential lookup in [store.rs](crates/relay/src/store.rs) | [Lean](formal/lean/RoomAccess.lean), [Rust probe](formal/access_probe.rs), [TLA+](formal/tla/RoomAccess.tla). Mutations allow viewer writes, admin-to-admin invitations, or sharing owner credentials. Each must fail. |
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

#### Assumptions and limits

- **Logic.** Each Lean audit checks the theorem's declared statement and
  transitive dependencies. The allowlist is empty or consists of Lean's
  standard `propext`, which equates logically equivalent propositions.
  The protected-recovery prefix explicitly excludes a reset. The receipt
  theorem about newer edits explicitly compares the later revision to the
  previously confirmed revision and the revision sent. The gate rejects
  unproved `sorry` terms, custom axioms, and axioms introduced by native
  evaluation. It also replaces a receipt proof with an axiom in a temporary
  module and checks that the same audit rejects the substitution. The audit
  trusts Lean's kernel and pinned distribution.
  [Lean proof validation](https://lean-lang.org/doc/reference/latest/Axioms/)
- **Inputs.** Hosts classify the initial read as a valid decoded document,
  actual absence of the primary or copy file, or failure. The browser checks
  the exception type and name at file lookup. An explicit reset is the action
  taken by the local reset path. The model accepts out-of-order requests and
  late results. User edits during a protected session leave the gate unchanged.
- **Host boundaries.** The browser installs the `SnapshotApplied` transition
  only after a full snapshot imports successfully. A grant is the relay's parsed welcome for the
  current socket. The model accepts out-of-order events and checks the resulting
  decisions. It does not model browser APIs, token issuance, Loro internals, or
  eventual delivery. The host tests exercise the ordering and write checks.
- **Durability.** The journal model assumes atomic SQLite transactions, a
  filesystem that honors `synchronous=FULL`, and Loro snapshots that represent
  the applied history. Each actor serializes its room's batches. The model
  tracks one room with three successive edits and represents each committed
  batch by a sequence number. Durable state and the reply stage are separate
  variables, so TLC checks whether a published or confirmed edit survives
  restart. CRDT merge, subscriber lag, and cross-room writer contention are
  outside this model. Fault-injection tests exercise the commit-to-receipt
  boundary.
  [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html),
  [Loro persistence](https://www.loro.dev/docs/tutorial/persistence)
- **Relay storage.** SQLite WAL read transactions hold a consistent view
  while other connections write. TLC models one room with three successive
  revisions and checks the relationship between the reader's initial view,
  the journal it replays, and the snapshot selected for a join. It abstracts
  page layout and Loro encoding. The real SQLite test exercises the same
  read view across a concurrent checkpoint. Blocking worker permits bound
  document work. SQLite transactions and Tokio scheduling determine physical
  throughput.
  [SQLite isolation](https://www.sqlite.org/isolation.html),
  [Tokio blocking work](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html)
- **Checkpoint prefixes.** TLC checks one room and four edits. It models
  each batch as an ordered revision, a successful publish as one atomic
  transaction, and a restart as the loss of in-flight jobs. It permits
  overlapping jobs to exercise a stale publication. The model abstracts
  cross-room IDs, actual Loro bytes and transaction failure. SQLite tests
  cover gaps, sequence allocation after pruning, and failed transactions.
- **Backup and restore.** SQLite supplies a consistent snapshot of committed
  data. The local filesystem supplies atomic publication and sync semantics.
  The archive commands are covered by storage and container tests. Lean and
  TLC cover the underlying recovery policy and replay boundaries.
- **Device recovery.** IndexedDB is isolated by browser origin. Room journal
  keys identify the relay and room and carry no access tokens. Replay also
  requires a fresh writer grant and the relevant causal history from the
  relay snapshot or other saved entries. Separate tabs use distinct Loro
  peer IDs. A local save is credited after a strict transaction completes.
  Browser-specific storage retention and abrupt termination before completion
  affect recoverability. The leave warning depends on the browser dispatching
  `beforeunload`. Rust/Lean/TLC check the captured-key and warning rules.
  Browser tests exercise the actual IndexedDB and CRDT recovery boundaries.
  [IndexedDB transactions](https://www.w3.org/TR/IndexedDB/#transactions),
  [Loro update encoding](https://www.loro.dev/docs/tutorial/encoding),
  [MDN beforeunload](https://developer.mozilla.org/en-US/docs/Web/API/Window/beforeunload_event)
- **Relay delivery.** The actor is the only publisher of committed updates.
  Tokio subscriptions start at the next broadcast, and a bounded receiver
  reports a gap before reading retained entries. The delivery model tracks
  one subscriber, four edits from other peers, and a two-entry capacity to
  expose overflow. It models actor snapshot boundaries and the Rust policy
  for channel errors. Data integrity of the committed stream is covered by
  the journal model and SQLite tests. Real relay tests check the separate
  channels and the WebSocket scheduling and deadline. Network throughput and
  eventual delivery are outside the model.
  [Tokio broadcast](https://docs.rs/tokio/latest/tokio/sync/broadcast/index.html)
- **Correspondence.** The runner executes the finite Rust policy and compares
  its decisions with Lean, then checks sequences of those decisions with TLC.
  The Rust compiler, Lean evaluator, probe-to-model mapping, TLC, and correct
  host routing of effects are part of the evidence. This is a finite
  conformance check at the recovery, handshake, receipt, outbox, delivery,
  and access boundaries. The room journal model is a separate abstraction,
  linked through the relay functions and their tests. TLC checks safety in
  these models without fairness assumptions. A proof about a larger Rust
  implementation needs verified semantics or a translation and proof strategy.
  [Aeneas paper](https://arxiv.org/abs/2206.07185)

#### Write or change a check

1. Write the user-visible invariant and a concrete bad sequence first.
   For example, “the first read fails, a user draws, then autosave runs”
   must preserve the prior snapshot. Review the intended outcome separately
   from the proposed implementation.
2. Locate the Rust decision or effect boundary. Update the policy and the
   Lean definition and theorem together when behavior changes. For a state or
   event change, update both probes and the TLA+ domain. Keep the primary
   loading, failure, reset, grant, and crash cases reachable in TLC.
3. Put environmental premises beside the claim in the proof or in the
   model's documented contract. In Lean, use explicit hypothesis binders
   for real preconditions and audit the theorem used by the conformance
   check. Put TLA+ invariants in the TLC configuration. The runner rejects
   top-level assumptions and state-space filters in these models.
   Drive protocol actions from the implementation stage and compare their
   consequences against independent state. For example, a receipt follows
   an actor reply. Whether its revision survives recovery is the property
   checked against disk state.
4. Run `make formal` and the relevant host test. If TLC reports a
   counterexample, read the previous state and the event or journal operation
   that changed it. Translate the sequence into an implementation regression test
   when it crosses I/O. To check for vacuity, temporarily allow
   `Protected + Autosave` to return `Write` in the Rust policy. The conformance
   check should reject it. The built-in TLC mutation checks the same bad edge
   independently of the Lean comparison. Temporarily replacing a proof
   with an axiom should also fail the separate Lean audit.
5. In review, show the contract, assumptions, production entry point, and
   evidence in the same change. An AI tool can propose a proof, a model, or a
   counterexample. Review changes that weaken a theorem, narrow the explored
   events, introduce a new axiom, or detach a probe from production as changes
   to the contract itself.

#### Research behind the workflow

- **Specification quality sets the ceiling.** Clover tests consistency
  among code, documentation, and formal annotations. The vericoding
  benchmark tests models against supplied specifications. Lean
  autoformalization research separately measures whether a formal statement
  preserves the intended meaning. Review the statement and its proof as
  separate artifacts. [Clover](https://arxiv.org/abs/2310.17807),
  [Vericoding benchmark](https://arxiv.org/abs/2509.22908),
  [Statement autoformalization evaluation](https://arxiv.org/abs/2406.07222)
- **Exercise the implementation boundary.** AWS describes using TLA+ to
  uncover design errors in critical systems. Research on trace validation
  checks observations from a running implementation against a specification.
  Specular studies how agents can help generate models and check real system
  code. A passing model depends on the selected properties, the explored
  configurations, and the connection to code.
  [AWS experience report](https://lamport.azurewebsites.net/tla/formal-methods-amazon.pdf),
  [Trace validation paper](https://arxiv.org/abs/2404.16075),
  [Specular](https://arxiv.org/abs/2607.25333),
  [TLC model checking guide](https://learning.tlapl.us/intro/platform/)
- **Hacker News discussions are practitioner reports.** Readers describe
  using LLMs to draft TLA+ models, while raising two review questions that
  matter here. Does the property capture the intended behavior? Does it
  still line up with the implementation? The CI gate answers the finite
  correspondence question for this policy. The contributor and reviewer
  still own the user-facing requirement.
  [AI and formal verification discussion](https://news.ycombinator.com/item?id=46294574),
  [LLMs and TLA+ models discussion](https://news.ycombinator.com/item?id=48065254),
  [AWS correctness discussion](https://news.ycombinator.com/item?id=44135638)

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
