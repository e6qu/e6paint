import RoomSync

open RoomSync

example : ∀ (role : RoomAccess.Role) (lane : Delivery.Lane) (event : Delivery.Interruption),
    sendAfter role lane event = .Push ↔
      role ≠ .Viewer ∧ lane = .Presence ∧ event = .Lagged :=
  grant_survives_only_cursor_lag

example : ∀ (confirmed echo : Nat) (pending : Option Receipt.Batch)
    (keys : List Outbox.Record) (key : Outbox.Record),
    prunable confirmed pending echo keys key = true ↔
      pending.map Prod.fst = some echo ∧ keys.contains key = true :=
  prune_iff_current_capture

example : ∀ (confirmed id revision current staged : Nat)
    (keys : List Outbox.Record) (key : Outbox.Record),
    confirmed < current → revision < current → staged < current → keys.contains key = false →
    prunable confirmed (some (id, revision)) id keys key = false ∧
    Outbox.safeToLeave current (Receipt.receive confirmed (some (id, revision)) id).1
      staged false false false = false :=
  later_edit_stays_protected

/-- info: 'RoomSync.grant_survives_only_cursor_lag' depends on axioms: [propext] -/
#guard_msgs in
#print axioms grant_survives_only_cursor_lag

/-- info: 'RoomSync.prune_iff_current_capture' depends on axioms: [propext] -/
#guard_msgs in
#print axioms prune_iff_current_capture

/-- info: 'RoomSync.later_edit_stays_protected' depends on axioms: [propext] -/
#guard_msgs in
#print axioms later_edit_stays_protected
