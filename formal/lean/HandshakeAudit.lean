import Handshake

open Handshake

example : ∀ (phase : Phase) (event : Event),
    (step phase event).2 = .Push ↔ phase = .Writer ∧ event = .Send :=
  edits_require_write_access

example : ∀ (phase : Phase) (event : Event), (event = .ReadWelcome ∨ event = .WriteWelcome) →
    ((step phase event).2 = .Accept ↔ phase = .AwaitWelcome) :=
  snapshot_precedes_access

example : ∀ (phase : Phase), step phase .Connect = (.AwaitSnapshot, .Accept) ∧
    step phase .Disconnect = (.Disconnected, .Accept) :=
  connect_drops_previous_access

/-- info: 'Handshake.edits_require_write_access' depends on axioms: [propext] -/
#guard_msgs in
#print axioms edits_require_write_access

/-- info: 'Handshake.snapshot_precedes_access' depends on axioms: [propext] -/
#guard_msgs in
#print axioms snapshot_precedes_access

/-- info: 'Handshake.connect_drops_previous_access' depends on axioms: [propext] -/
#guard_msgs in
#print axioms connect_drops_previous_access
