import Delivery

open Delivery

example : ∀ (lane : Lane) (event : Interruption),
    interrupted lane event = .Rejoin ↔ lane = .Updates ∧ event = .Lagged :=
  rejoin_iff_confirmed_gap

example : interrupted .Presence .Lagged = .Continue :=
  presence_lag_continues

example : ∀ (lane : Lane), interrupted lane .Closed = .Stop :=
  closed_lane_stops

/-- info: 'Delivery.rejoin_iff_confirmed_gap' does not depend on any axioms -/
#guard_msgs in
#print axioms rejoin_iff_confirmed_gap

/-- info: 'Delivery.presence_lag_continues' does not depend on any axioms -/
#guard_msgs in
#print axioms presence_lag_continues

/-- info: 'Delivery.closed_lane_stops' does not depend on any axioms -/
#guard_msgs in
#print axioms closed_lane_stops
