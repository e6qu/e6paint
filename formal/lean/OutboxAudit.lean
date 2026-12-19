import Outbox

open Outbox

example : ∀ (captured : List Record) (record : Record), deletable captured false record = false :=
  deletion_requires_matching_receipt

example : ∀ (captured : List Record) (matching : Bool) (record : Record),
    captured.contains record = false → deletable captured matching record = false :=
  records_outside_send_are_retained

example : ∀ (revision confirmed staged : Nat) (openTransaction initialUpload stagedInitial : Bool),
    confirmed < revision → staged < revision →
    safeToLeave revision confirmed staged openTransaction initialUpload stagedInitial = false :=
  unstored_edit_requires_warning

example : ∀ (revision confirmed staged : Nat) (openTransaction : Bool),
    safeToLeave revision confirmed staged openTransaction true false = false :=
  unstored_initial_upload_requires_warning

/-- info: 'Outbox.deletion_requires_matching_receipt' does not depend on any axioms -/
#guard_msgs in
#print axioms deletion_requires_matching_receipt

/-- info: 'Outbox.records_outside_send_are_retained' depends on axioms: [propext] -/
#guard_msgs in
#print axioms records_outside_send_are_retained

/-- info: 'Outbox.unstored_edit_requires_warning' depends on axioms: [propext] -/
#guard_msgs in
#print axioms unstored_edit_requires_warning

/-- info: 'Outbox.unstored_initial_upload_requires_warning' depends on axioms: [propext] -/
#guard_msgs in
#print axioms unstored_initial_upload_requires_warning
