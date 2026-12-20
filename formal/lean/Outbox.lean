import Std

namespace Outbox

inductive Record
  | First | Later
  deriving BEq, DecidableEq

def deletable (captured : List Record) (receiptMatches : Bool) (record : Record) : Bool :=
  receiptMatches && captured.contains record

theorem deletion_requires_matching_receipt (captured : List Record) (record : Record) :
    deletable captured false record = false := rfl

theorem records_outside_send_are_retained (captured : List Record)
    (matching : Bool) (record : Record) (absent : captured.contains record = false) :
    deletable captured matching record = false := by
  simp [deletable, absent]

def safeToLeave (revision confirmed staged : Nat)
    (openTransaction initialUpload stagedInitial : Bool) : Bool :=
  !openTransaction && decide (revision ≤ max confirmed staged) &&
    (!initialUpload || stagedInitial)

theorem unstored_edit_requires_warning (revision confirmed staged : Nat)
    (openTransaction initialUpload stagedInitial : Bool)
    (beyondRelay : confirmed < revision) (beyondDevice : staged < revision) :
    safeToLeave revision confirmed staged openTransaction initialUpload stagedInitial = false := by
  have beyond : max confirmed staged < revision := Nat.max_lt.mpr ⟨beyondRelay, beyondDevice⟩
  simp [safeToLeave, Nat.not_le.mpr beyond]

theorem unstored_initial_upload_requires_warning (revision confirmed staged : Nat)
    (openTransaction : Bool) :
    safeToLeave revision confirmed staged openTransaction true false = false := by
  simp [safeToLeave]

end Outbox
