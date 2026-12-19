import Receipt

open Receipt

example : ∀ (confirmed receipt : Nat),
    receive confirmed none receipt = (confirmed, none) :=
  no_pending_receipt

example : ∀ (confirmed id revision receipt : Nat), receipt ≠ id →
    receive confirmed (some (id, revision)) receipt = (confirmed, some (id, revision)) :=
  wrong_receipt_preserves_batch

example : ∀ (confirmed id revision : Nat),
    receive confirmed (some (id, revision)) id = (max confirmed revision, none) :=
  matching_receipt_confirms_sent_revision

example : ∀ (confirmed id revision current : Nat), confirmed < current → revision < current →
    (receive confirmed (some (id, revision)) id).1 < current :=
  edit_after_send_remains_unconfirmed

/-- info: 'Receipt.no_pending_receipt' does not depend on any axioms -/
#guard_msgs in
#print axioms no_pending_receipt

/-- info: 'Receipt.wrong_receipt_preserves_batch' depends on axioms: [propext] -/
#guard_msgs in
#print axioms wrong_receipt_preserves_batch

/-- info: 'Receipt.matching_receipt_confirms_sent_revision' depends on axioms: [propext] -/
#guard_msgs in
#print axioms matching_receipt_confirms_sent_revision

/-- info: 'Receipt.edit_after_send_remains_unconfirmed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms edit_after_send_remains_unconfirmed
