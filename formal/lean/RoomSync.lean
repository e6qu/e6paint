import RoomAccess
import Handshake
import Delivery
import Receipt
import Outbox

namespace RoomSync

def welcome (role : RoomAccess.Role) : Handshake.Event :=
  if RoomAccess.canEdit role then .WriteWelcome else .ReadWelcome

def sendAfter (role : RoomAccess.Role) (lane : Delivery.Lane)
    (event : Delivery.Interruption) : Handshake.Action :=
  let joined := (Handshake.step .AwaitWelcome (welcome role)).1
  let phase := match Delivery.interrupted lane event with
    | .Continue => joined
    | _ => (Handshake.step joined .Disconnect).1
  (Handshake.step phase .Send).2

theorem grant_survives_only_cursor_lag (role : RoomAccess.Role) (lane : Delivery.Lane)
    (event : Delivery.Interruption) :
    sendAfter role lane event = .Push ↔
      role ≠ .Viewer ∧ lane = .Presence ∧ event = .Lagged := by
  cases role <;> cases lane <;> cases event <;> decide

-- A receipt returns a capture only when it consumes an outstanding send.
-- Comparing revision numbers would miss a replay of an already stored revision.
def prunable (confirmed : Nat) (pending : Option Receipt.Batch) (echo : Nat)
    (keys : List Outbox.Record) (key : Outbox.Record) : Bool :=
  let remaining := (Receipt.receive confirmed pending echo).2
  Outbox.deletable keys (pending.isSome && remaining.isNone) key

theorem prune_iff_current_capture (confirmed echo : Nat) (pending : Option Receipt.Batch)
    (keys : List Outbox.Record) (key : Outbox.Record) :
    prunable confirmed pending echo keys key = true ↔
      pending.map Prod.fst = some echo ∧ keys.contains key = true := by
  cases pending with
  | none => simp [prunable, Outbox.deletable]
  | some batch =>
    obtain ⟨id, rev⟩ := batch
    by_cases h : echo = id
    · subst echo
      simp [prunable, Receipt.matching_receipt_confirms_sent_revision, Outbox.deletable]
    · simp [prunable, Receipt.wrong_receipt_preserves_batch _ _ _ _ h, Outbox.deletable, Ne.symm h]

theorem later_edit_stays_protected (confirmed id revision current staged : Nat)
    (keys : List Outbox.Record) (key : Outbox.Record)
    (newer : confirmed < current) (later : revision < current)
    (unstaged : staged < current) (outside : keys.contains key = false) :
    prunable confirmed (some (id, revision)) id keys key = false ∧
    Outbox.safeToLeave current (Receipt.receive confirmed (some (id, revision)) id).1
      staged false false false = false := by
  exact ⟨Outbox.records_outside_send_are_retained _ _ _ outside,
    Outbox.unstored_edit_requires_warning _ _ _ _ _ _
      (Receipt.edit_after_send_remains_unconfirmed _ _ _ _ newer later) unstaged⟩

end RoomSync
