import RoomAccess

open RoomAccess

example : ∀ role : Role, canEdit role = true ↔ role ≠ .Viewer :=
  only_writers_edit

example : ∀ (role guest : Role), canInvite role guest = true ↔
    ((role = .Owner ∨ role = .Admin) ∧ (guest = .Viewer ∨ guest = .Editor)) ∨
    (role = .Owner ∧ guest = .Admin) :=
  only_managers_share

example : ∀ role : Role, canInvite role .Owner = false :=
  owner_cannot_be_invited

/-- info: 'RoomAccess.only_writers_edit' does not depend on any axioms -/
#guard_msgs in
#print axioms only_writers_edit

/-- info: 'RoomAccess.only_managers_share' does not depend on any axioms -/
#guard_msgs in
#print axioms only_managers_share

/-- info: 'RoomAccess.owner_cannot_be_invited' does not depend on any axioms -/
#guard_msgs in
#print axioms owner_cannot_be_invited
