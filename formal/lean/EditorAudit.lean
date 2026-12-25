import Editor

open Editor

example : ∀ m : Mode, step m .Turn = some (m, .OwnCenters) ↔ m = .Separate :=
  turn_preserves_units

example : step .Separate .Group = some (.Grouped, .OneGroup) ∧
    objects .Grouped = 2 ∧ step .Grouped .Turn = some (.Grouped, .GroupCenter) ∧
    step .Grouped .Ungroup = some (.Separate, .TwoObjects) :=
  group_preserves_members

example : ∀ m : Mode,
    step m .Stretch = some (m, .Wider) ∧ step m .Constrain = some (m, .Proportional) :=
  resize_by_modifier

example : ∀ (event : Event) (m : Mode) (fx : Effect),
    (event = .Merge ∨ event = .Intersect) → step .Separate event = some (m, fx) →
    objects m = 1 ∧ step m .Turn = some (m, .OneCenter) ∧
    step m .Undo = some (.Separate, .Restored) :=
  merge_cardinality

example : ∀ m : Mode, step m .Split = some (.Separate, .TwoObjects) ↔ m = .Joined :=
  split_requires_regions

/-- info: 'Editor.turn_preserves_units' depends on axioms: [propext] -/
#guard_msgs in
#print axioms turn_preserves_units

/-- info: 'Editor.group_preserves_members' depends on axioms: [propext] -/
#guard_msgs in
#print axioms group_preserves_members

/-- info: 'Editor.resize_by_modifier' depends on axioms: [propext] -/
#guard_msgs in
#print axioms resize_by_modifier

/-- info: 'Editor.merge_cardinality' depends on axioms: [propext] -/
#guard_msgs in
#print axioms merge_cardinality

/-- info: 'Editor.split_requires_regions' depends on axioms: [propext] -/
#guard_msgs in
#print axioms split_requires_regions

example : ∀ c : Point, quarter c c = c :=
  pivot_fixed

example : ∀ c p q : Point,
    offset (quarter c p) (quarter c q) = quarter (0, 0) (offset p q) :=
  rigid_turn

example : ∀ c p : Point,
    quarter c (quarter c (quarter c (quarter c p))) = p :=
  full_turn

/-- info: 'Editor.pivot_fixed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms pivot_fixed

/-- info: 'Editor.rigid_turn' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rigid_turn

/-- info: 'Editor.full_turn' depends on axioms: [propext] -/
#guard_msgs in
#print axioms full_turn

example : layout .start = [10,10,10,10] ∧ midpoints .middle = [400,400,400,400] ∧
    endsAt .finish = [390,390,390,390] :=
  alignment_bounds

/-- info: 'Editor.alignment_bounds' does not depend on any axioms -/
#guard_msgs in
#print axioms alignment_bounds

example : (midpoints .centers).head? = some 40 ∧ (midpoints .centers).getLast? = some 700 ∧
    spacing (midpoints .centers) = [220,220,220] ∧
    (layout .gaps).head? = some 10 ∧ (endsAt .gaps).getLast? = some 390 ∧
    List.zipWith (· - ·) (layout .gaps).tail (endsAt .gaps) = [70,70,70] :=
  distribution_anchors

/-- info: 'Editor.distribution_anchors' does not depend on any axioms -/
#guard_msgs in
#print axioms distribution_anchors
