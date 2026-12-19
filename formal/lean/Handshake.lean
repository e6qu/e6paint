import Std

namespace Handshake

inductive Phase
  | Disconnected | AwaitSnapshot | AwaitWelcome | Viewer | Writer
  deriving DecidableEq, Repr

inductive Event
  | Connect | SnapshotApplied | ReadWelcome | WriteWelcome | Disconnect | Send
  deriving DecidableEq, Repr

inductive Action
  | Accept | Refuse | Push
  deriving DecidableEq, Repr

def step : Phase → Event → Phase × Action
  | _, .Connect => (.AwaitSnapshot, .Accept)
  | _, .Disconnect => (.Disconnected, .Accept)
  | .AwaitSnapshot, .SnapshotApplied => (.AwaitWelcome, .Accept)
  | .AwaitWelcome, .ReadWelcome => (.Viewer, .Accept)
  | .AwaitWelcome, .WriteWelcome => (.Writer, .Accept)
  | .Writer, .Send => (.Writer, .Push)
  | phase, _ => (phase, .Refuse)

theorem edits_require_write_access (phase : Phase) (event : Event) :
    (step phase event).2 = .Push ↔ phase = .Writer ∧ event = .Send := by
  cases phase <;> cases event <;> decide

theorem snapshot_precedes_access (phase : Phase) (event : Event) :
    (event = .ReadWelcome ∨ event = .WriteWelcome) →
    ((step phase event).2 = .Accept ↔ phase = .AwaitWelcome) := by
  cases phase <;> cases event <;> decide

theorem connect_drops_previous_access (phase : Phase) :
    step phase .Connect = (.AwaitSnapshot, .Accept) ∧
    step phase .Disconnect = (.Disconnected, .Accept) := by
  cases phase <;> decide

end Handshake
