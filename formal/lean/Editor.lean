import Std

namespace Editor

inductive Mode
  | Separate | Grouped | Joined | Blank
  deriving DecidableEq, Repr

inductive Event
  | Turn | Stretch | Constrain | Group | Ungroup | Merge | Intersect | Split | Undo
  deriving DecidableEq, Repr

inductive Effect
  | OwnCenters | GroupCenter | OneCenter | Wider | Proportional
  | OneGroup | TwoObjects | TwoRegions | NoInk | Restored
  deriving DecidableEq, Repr

def objects : Mode → Nat
  | .Separate | .Grouped => 2
  | .Joined | .Blank => 1

abbrev Point := Int × Int

-- Canvas Y increases downward. Positive rotation is clockwise.
def quarter (center p : Point) : Point :=
  (center.1 - (p.2 - center.2), center.2 + (p.1 - center.1))

def offset (p q : Point) : Point := (p.1 - q.1, p.2 - q.2)

theorem pivot_fixed (c : Point) : quarter c c = c := by
  apply Prod.ext <;> simp [quarter]

theorem rigid_turn (c p q : Point) :
    offset (quarter c p) (quarter c q) = quarter (0, 0) (offset p q) := by
  have shifted (a b k : Int) : (a - k) - (b - k) = a - b := by
    rw [Int.sub_eq_add_neg (a := a), Int.sub_eq_add_neg (a := b), Int.add_sub_add_right]
  apply Prod.ext <;> simp only [offset, quarter, Int.sub_zero, Int.zero_add, Int.zero_sub]
  · rw [Int.sub_eq_add_neg (a := c.1), Int.sub_eq_add_neg (a := c.1),
        Int.add_sub_add_left, Int.neg_sub, Int.neg_sub, Int.neg_sub]
    rw [Int.sub_eq_add_neg (a := c.2), Int.sub_eq_add_neg (a := c.2),
        Int.add_sub_add_left, Int.sub_neg, Int.add_comm, Int.sub_eq_add_neg]
  · rw [Int.add_sub_add_left, shifted]

theorem full_turn (c p : Point) :
    quarter c (quarter c (quarter c (quarter c p))) = p := by
  have left (a b : Int) : a + b - a = b := by rw [Int.add_comm, Int.add_sub_cancel]
  have right (a b : Int) : a - b - a = -b := by rw [Int.sub_eq_add_neg (a := a), left]
  apply Prod.ext <;> simp only [quarter, left, right, Int.sub_neg,
    ← Int.add_sub_assoc, Int.add_comm, Int.add_sub_cancel]

def centersAfterTurn (m : Mode) : List Point :=
  let a := (150, 150)
  let b := (350, 150)
  let shared := (250, 150)
  match m with
  | .Separate => [quarter a a, quarter (300, 150) b]
  | .Grouped => [quarter shared a, quarter shared b]
  | .Joined | .Blank => [quarter shared shared]

def turn (m : Mode) : Option (Mode × Effect) :=
  match centersAfterTurn m with
  | [(150,150), (300,200)] => some (m, .OwnCenters)
  | [(250,50), (250,250)] => some (m, .GroupCenter)
  | [(250,150)] => some (m, .OneCenter)
  | _ => none

-- The two source rectangles are disjoint. Undo rows describe the first
-- undo immediately after constructing a fixture from Separate.
def step (m : Mode) (e : Event) : Option (Mode × Effect) :=
  match m, e with
  | _, .Turn => turn m
  | _, .Stretch => some (m, .Wider)
  | _, .Constrain => some (m, .Proportional)
  | .Separate, .Group => some (.Grouped, .OneGroup)
  | .Separate, .Merge => some (.Joined, .TwoRegions)
  | .Separate, .Intersect => some (.Blank, .NoInk)
  | .Grouped, .Ungroup | .Joined, .Split => some (.Separate, .TwoObjects)
  | .Separate, .Undo => none
  | _, .Undo => some (.Separate, .Restored)
  | _, _ => none

theorem turn_preserves_units (m : Mode) :
    step m .Turn = some (m, .OwnCenters) ↔ m = .Separate := by
  cases m <;> decide

theorem group_preserves_members :
    step .Separate .Group = some (.Grouped, .OneGroup) ∧
    objects .Grouped = 2 ∧ step .Grouped .Turn = some (.Grouped, .GroupCenter) ∧
    step .Grouped .Ungroup = some (.Separate, .TwoObjects) := by decide

theorem resize_by_modifier (m : Mode) :
    step m .Stretch = some (m, .Wider) ∧ step m .Constrain = some (m, .Proportional) := by
  cases m <;> decide

theorem merge_cardinality (event : Event) (m : Mode) (fx : Effect) :
    (event = .Merge ∨ event = .Intersect) → step .Separate event = some (m, fx) →
    objects m = 1 ∧ step m .Turn = some (m, .OneCenter) ∧
    step m .Undo = some (.Separate, .Restored) := by
  cases event <;> cases m <;> cases fx <;> decide

theorem split_requires_regions (m : Mode) :
    step m .Split = some (.Separate, .TwoObjects) ↔ m = .Joined := by
  cases m <;> decide

-- One axis of four squares. Double centers avoid rounding half units.
inductive Layout
  | start | middle | finish | centers | gaps
  deriving DecidableEq, Repr

def sizes : List Nat := [20, 40, 30, 80]

def layout (action : Layout) : List Nat :=
  let lo := 10
  let hi := 390
  let first := lo + 20 / 2
  let last := hi - 80 / 2
  let gap := (hi - lo - sizes.sum) / 3
  match action with
  | .start => sizes.map fun _ => lo
  | .middle => sizes.map fun w => (lo + hi - w) / 2
  | .finish => sizes.map fun w => hi - w
  | .centers => sizes.zipIdx.map fun (w, i) => first + i * (last - first) / 3 - w / 2
  | .gaps => sizes.zipIdx.map fun (_, i) => lo + (sizes.take i).sum + gap * i

def midpoints (mode : Layout) : List Nat :=
  List.zipWith (fun x w => 2 * x + w) (layout mode) sizes

def endsAt (mode : Layout) : List Nat := List.zipWith (· + ·) (layout mode) sizes

def spacing (xs : List Nat) : List Nat := List.zipWith (· - ·) xs.tail xs

theorem alignment_bounds :
    layout .start = [10,10,10,10] ∧ midpoints .middle = [400,400,400,400] ∧
    endsAt .finish = [390,390,390,390] := by decide

theorem distribution_anchors :
    (midpoints .centers).head? = some 40 ∧ (midpoints .centers).getLast? = some 700 ∧
    spacing (midpoints .centers) = [220,220,220] ∧
    (layout .gaps).head? = some 10 ∧ (endsAt .gaps).getLast? = some 390 ∧
    List.zipWith (· - ·) (layout .gaps).tail (endsAt .gaps) = [70,70,70] := by decide

end Editor
