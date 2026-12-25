import Editor

open Editor

def tag [Repr α] (v : α) : String :=
  (reprStr v |>.splitOn ".").getLastD ""

def main (args : List String) : IO Unit := do
  if args == ["layout"] then
    for (name, action) in [("Left", Layout.start), ("CenterH", .middle), ("Right", .finish),
       ("DistributeH", .centers), ("EqualGapsH", .gaps), ("Top", .start), ("CenterV", .middle),
       ("Bottom", .finish), ("DistributeV", .centers), ("EqualGapsV", .gaps)] do
      IO.println (String.intercalate "\t" (name :: (layout action).map toString))
    return
  for m in [Mode.Separate, .Grouped, .Joined, .Blank] do
    for e in [Event.Turn, .Stretch, .Constrain, .Group, .Ungroup, .Merge, .Intersect, .Split, .Undo] do
      if let some (next, effect) := step m e then
        IO.println s!"{tag m}\t{tag e}\t{tag next}\t{tag effect}"
