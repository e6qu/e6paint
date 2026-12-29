# How e6paint verifies editing, recovery and collaboration

If the relay acknowledges an edit and crashes, the edit must survive. If two independent squares turn, each must rotate around its own pivot. How does e6paint check those promises?

- **Lean** checks a theorem for every case covered by its statement and assumptions. Read the statement and how the model connects to the implementation.
- **TLA+ and TLC** describe a protocol and explore reachable states for a particular configuration. Read the bounds, enabled actions and invariants.
- **Mutation testing** makes one deliberate mistake. A good check catches it for the intended reason. Look for what changed and which assertion failed.
- **Fuzzing and property tests** generate inputs or operation sequences for executable code. Read the property that decides success and how to reproduce a failure.

## Start with the behavior

```mermaid
flowchart TD
    Q["Can a confirmed edit disappear after a crash?"] --> S["Specify what confirmation promises"]
    S --> T["Explore crash, receipt and retry orderings in TLC"]
    S --> L["Prove which receipt can advance a pending batch in Lean"]
    S --> R["Run the Rust policy and reconnect tests"]
    T --> M["Move the receipt before the durable commit"]
    M --> C["Require a trace that loses a confirmed edit"]
    L --> D["Compare decisions for the same cases"]
    R --> D
```

Suppose the app sends revision 7, then you draw again before the receipt arrives. The [Lean receipt theorem](../formal/lean/Receipt.lean) says a matching receipt can confirm revision 7 while revision 8 stays pending. The [Rust probe](../formal/receipt_probe.rs) supplies decisions that the runner compares with Lean. A separate model checks whether the relay could have acknowledged revision 7 before saving it.

## What the 12 models cover

The [formal runner](../formal/check.py) and [reviewed inventory](../formal/guard.py) cover **12 TLA+ models and 48 expected counterexamples**. The count includes deliberate faults and reachability checks. It is not a count of bugs or a mutation score.

| When someone… | Expected behavior | A deliberately wrong outcome the checks target |
| --- | --- | --- |
| [Rotates, stretches or merges shapes](../formal/editor.tsv) | Independent shapes keep their own pivots. A group turns together. Shift preserves proportions. An empty intersection remains one selected shape. Undo restores the previous selection. | Rotate separate items around a common center, force proportional stretching, reject the empty result or lose selection on Undo. |
| [Aligns or distributes objects](../formal/layout.tsv) | Alignment uses the chosen edge or center. Equal center spacing and equal gaps differ for unequal widths. Distribution preserves the anchors. | Substitute left alignment for vertical centering, or distribute centers when equal gaps were requested. |
| [Opens a board after a read failure](../formal/lean/Recovery.lean) | Protect the saved data until explicit reset. Only a missing primary permits seeding. | Allow autosave while protected or treat a missing copy as a missing primary. |
| [Joins a room](../formal/tla/Handshake.tla) or [invites someone](../formal/tla/RoomAccess.tla) | Receive the snapshot and current grant before sending. Owners control admin invitations. | Accept an early write grant, allow a viewer to edit or let an admin invite another admin. |
| [Loses messages](../formal/tla/Delivery.tla) | A missed edit requires resynchronization. A skipped cursor update can be tolerated. | Continue after an edit gap or disconnect on a cursor gap. |
| [Retries a send](../formal/tla/Receipt.tla) while [editing again](../formal/tla/Outbox.tla) | Only the matching receipt confirms its revision. Remove only the local keys captured for that send. | Accept a stale receipt or erase a newer edit. |
| [Reconnects after a crash](../formal/tla/RoomSync.tla) | A retry needs current write access. Every confirmation has durable backing. | Carry the old write grant across connections or confirm before commit. |
| [Publishes a change](../formal/tla/RoomJournal.tla) while a [reader joins](../formal/tla/RelayStorage.tla) | Published edits survive restart. Readers use one consistent view. | Publish early, mix reads across checkpoints or use a stale cached snapshot. |
| [Saves a checkpoint while writes continue](../formal/tla/CheckpointPrefix.tla) | Only prune through the captured position. A late job cannot replace a newer checkpoint. | Prune beyond the cutoff or replace a newer result. The [configuration](../formal/tla/CheckpointPrefix.cfg) sets `Limit = 4`. |

### One turn, two different answers

The [board probe](../crates/app/examples/editor_probe.rs) starts two square centers at (150, 150) and (350, 150). Move the second pivot to (300, 150), then turn clockwise by 90 degrees.

- With two separate items the centers should finish at (150, 150) and (300, 200).
- With one group they should finish at (250, 50) and (250, 250).

The runner compares Lean and the board probe with hand-written examples. For four unequal widths, the [layout fixture](../formal/layout.tsv) expects leading edges at 10, 110, 225 and 310 for equal center spacing. Equal gaps put them at 10, 100, 210 and 310. Swapping the two answers must fail even though both preserve the outer anchors.

The [Lean results](../formal/lean/Editor.lean) cover integer quarter turns and defined editing decisions. [Browser journeys](../e2e/shapes.spec.js) exercise handles and pixels. Neither establishes accuracy for every floating-point path.

### How an early receipt loses a drawing

The [journal model](../formal/tla/RoomJournal.tla) compares the confirmed revision with the revision recoverable from disk. It can detect this fault as soon as the receipt arrives. A crash illustrates the consequence.

```mermaid
sequenceDiagram
    participant Client
    participant Relay
    participant Journal
    Client->>Relay: Send edit A
    alt Required ordering
        Relay->>Journal: Commit A
        Journal-->>Relay: Durable
        Relay-->>Client: Confirm A
        Relay->>Journal: Restart and replay
        Journal-->>Relay: A is present
    else Deliberate fault
        Relay-->>Client: Confirm A early
        Note over Relay: Crash before commit
        Relay->>Journal: Restart and replay
        Journal-->>Relay: A is missing
        Note over Client,Journal: ConfirmedSurvivesRestart is violated
    end
```

- **Baseline.** TLC must finish successfully and reach the reviewed minimum number of states. A state count alone says little about which actions were exercised.
- **Fault.** With `EarlyReceipt` enabled, the runner requires exit code 12, the named violation of `ConfirmedSurvivesRestart` and a trace reaching at least the second state. A timeout or syntax error fails the check.
- **Reachability.** A deliberately false claim such as `NoCheckpointWithAQueuedReceipt` must also fail. This demonstrates that TLC reached the interaction of interest.
- **Implementation.** Compare [Rust reconnect tests](../crates/collab/tests/room_sync.rs), [relay publication](../crates/relay/src/room.rs) and [wire handling](../crates/relay/src/lib.rs) with the model. The injected failure changes the model or decision table. It leaves the production binary untouched.

## How e6paint checks its checks

The [runner](../formal/check.py) expects **37 deliberate faults** to break specific invariants and **11 reachability checks** to produce witnesses. These add up to the 48 TLC counterexamples. The Lean audit tests are separate.

| Models | What changes in a temporary run | Faults | Reachability checks |
| --- | --- | ---: | ---: |
| Editor and Layout | Substitute a wrong decision or measured coordinates | 9 | 0 |
| Recovery, Handshake, Receipt, Outbox, Delivery and RoomAccess | Change one entry in a Rust decision table supplied to TLC | 17 | 0 |
| RoomJournal | Publish or confirm too soon, or tear a checkpoint | 3 | 4 |
| RoomSync | Reuse a stale receipt, retain a grant or confirm too soon | 3 | 3 |
| RelayStorage | Split a read or keep a stale frame | 2 | 2 |
| CheckpointPrefix | Write or prune beyond the cutoff, or regress to an older checkpoint | 3 | 2 |

```mermaid
flowchart TD
    A["Run the unmodified model"] --> B{"All invariants hold and state floor met?"}
    B -->|No| F["Fail the check"]
    B -->|Yes| C["Inject one fault or add one false claim"]
    C --> D{"Expected invariant violated with a trace?"}
    D -->|No| F
    D -->|Yes| E["Count the counterexample and verify the inventory"]
```

- A surviving fault deserves investigation. The action may be unreachable, the invariant too weak or the mutation equivalent to the original for the chosen bound.
- The [guard tests](../formal/test_guard.py) try removing an invariant, shrinking a bound, restricting actions and hiding state. For example, [RoomSync](../formal/tla/RoomSync.cfg) uses a limit of 2. Lowering it to 1 could hide a retry.
- The [receipt audit](../formal/lean/ReceiptAudit.lean) checks an independently stated theorem type and its dependencies. The runner replaces a proof with an axiom, then separately makes its conclusion an extra premise. Both variants must fail the audit, even if Lean accepts the altered declaration.
- Review the intended behavior first. A proof can establish the wrong requirement, and a model can omit the event that would reveal it. Changes to examples, theorem statements, bounds and guards deserve the same review as changes to the Rust code.

## What gets fuzzed?

The repository contains five sets of **property-based tests** using Rust’s `proptest`. They generate examples and can shrink a failure to a smaller input. The reviewed tree has no dedicated coverage-guided fuzz target or scheduled fuzzing workflow. The formal mutations above exercise specifications. They do not measure how many changes to Rust source the test suite would catch.

| Generated input | What the test checks |
| --- | --- |
| [Arbitrary strings and generated drawing language programs](../crates/dsl/tests/roundtrip.rs) | Parsing cannot panic. Successfully parsed programs print canonically and generated programs round-trip. A [regression seed file](../crates/dsl/tests/roundtrip.proptest-regressions) preserves previous failures. |
| [Boards with up to 24 elements](../crates/doc/tests/snapshot_roundtrip.rs) | Saving and restoring preserves element count, IDs, kinds, bounds, text and color. |
| [Camera coordinates, origins and zoom](../crates/scene/src/camera.rs) | Screen and world coordinates round-trip within explicit floating-point tolerances. |
| [Rectangles, queries and removals](../crates/scene/src/index.rs) | An overlapping query finds the inserted element. Removing it changes the result as expected. |
| [Graphs, trees and pie values](../crates/layout/tests/properties.rs) | Repeated layout produces consistent positions for supported inputs. Pie sectors together sweep one full circle within tolerance. |

## Where to look when a check fails

- Run `make formal` for Lean, Rust correspondence and TLC. Compare the first unexpected step with the [canvas journeys](../UX.md) or recovery policy. Read the [prerequisites and review checklist](../CONTRIBUTING.md#formal-verification-for-recovery-and-data-integrity) before changing any bounds.
- Run `make test` for the workspace tests, including the generated examples. For a parser failure, run `cargo test -p e6-dsl --test roundtrip` and preserve the smallest reproducer.
- For a pointer or rendering bug, start with the [browser tests](../e2e/shapes.spec.js). For guest MCP isolation, the idle cutoff and capacity limits, start with [server tests](../crates/server/src/guest.rs). Those behaviors have executable tests and fall outside the 12 formal models.
- Check the [CI workflow](../.github/workflows/ci.yml) and [Makefile](../Makefile) when comparing results. `make check` runs formatting, linting and Rust tests. The formal job runs separately.
