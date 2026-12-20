import Std

namespace Delivery

inductive Lane
  | Updates | Presence
  deriving DecidableEq, Repr

inductive Interruption
  | Lagged | Closed
  deriving DecidableEq, Repr

inductive Disposition
  | Rejoin | Continue | Stop
  deriving DecidableEq, Repr

def interrupted : Lane → Interruption → Disposition
  | .Updates, .Lagged => .Rejoin
  | .Presence, .Lagged => .Continue
  | _, .Closed => .Stop

theorem rejoin_iff_confirmed_gap (lane : Lane) (event : Interruption) :
    interrupted lane event = .Rejoin ↔ lane = .Updates ∧ event = .Lagged := by
  cases lane <;> cases event <;> decide

theorem presence_lag_continues : interrupted .Presence .Lagged = .Continue := rfl

theorem closed_lane_stops (lane : Lane) : interrupted lane .Closed = .Stop := by
  cases lane <;> rfl

end Delivery
