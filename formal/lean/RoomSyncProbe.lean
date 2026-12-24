import RoomSync

def tag [Repr α] (value : α) : String :=
  (reprStr value |>.splitOn ".").getLastD ""

def main : IO Unit := do
  for role in [RoomAccess.Role.Viewer, .Editor, .Admin, .Owner] do
    for lane in [Delivery.Lane.Updates, .Presence] do
      for event in [Delivery.Interruption.Lagged, .Closed] do
        let result := RoomSync.sendAfter role lane event
        IO.println s!"{tag role}\t{tag lane}{tag event}\t{tag role}\t{tag result}"
