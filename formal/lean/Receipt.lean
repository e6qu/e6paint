import Std

namespace Receipt

abbrev Batch := Nat × Nat

def receive (confirmed : Nat) (pending : Option Batch) (receipt : Nat) :
    Nat × Option Batch :=
  match pending with
  | none => (confirmed, none)
  | some (id, revision) =>
    if receipt = id then (max confirmed revision, none)
    else (confirmed, pending)

theorem no_pending_receipt (confirmed receipt : Nat) :
    receive confirmed none receipt = (confirmed, none) := rfl

theorem wrong_receipt_preserves_batch (confirmed id revision receipt : Nat)
    (different : receipt ≠ id) :
    receive confirmed (some (id, revision)) receipt = (confirmed, some (id, revision)) := by
  simp [receive, different]

theorem matching_receipt_confirms_sent_revision (confirmed id revision : Nat) :
    receive confirmed (some (id, revision)) id = (max confirmed revision, none) := by
  simp [receive]

theorem edit_after_send_remains_unconfirmed (confirmed id revision current : Nat)
    (pastConfirmed : confirmed < current) (pastBatch : revision < current) :
    (receive confirmed (some (id, revision)) id).1 < current := by
  rw [matching_receipt_confirms_sent_revision]
  exact Nat.max_lt.mpr ⟨pastConfirmed, pastBatch⟩

end Receipt
