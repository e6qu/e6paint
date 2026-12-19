import Recovery

def tag [Repr α] (value : α) : String :=
  (reprStr value |>.splitOn ".").getLastD ""

def main : IO Unit := do
  for gate in [Gate.Loading, .Ready, .Protected] do
    for event in [Event.Loaded, .MissingPrimary, .MissingCopy, .Failed, .Autosave, .Reset] do
      let (next, effect) := step gate event
      IO.println s!"{tag gate}\t{tag event}\t{tag next}\t{tag effect}"
