import Delivery

open Delivery

def tag [Repr α] (value : α) : String :=
  (reprStr value |>.splitOn ".").getLastD ""

def main : IO Unit := do
  for lane in [Lane.Updates, .Presence] do
    for event in [Interruption.Lagged, .Closed] do
      IO.println s!"{tag lane}\t{tag event}\t{tag lane}\t{tag (interrupted lane event)}"
