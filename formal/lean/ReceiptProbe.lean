import Receipt

open Receipt

def main : IO Unit := do
  for (state, before, batch) in [
      ("Idle", 0, none), ("First", 0, some (1, 1)),
      ("Following", 1, some (2, 2)), ("Replay", 0, some (2, 1)),
      ("Retry", 0, some (2, 2)), ("Already", 1, some (2, 1))] do
    for (event, id) in [("Old", 0), ("One", 1), ("Two", 2), ("Later", 3)] do
      let (after, pending) := receive before batch id
      let effect := if batch.isSome && pending.isNone then "Confirm" else "Ignore"
      let revision := ["Zero", "First", "Second"][after]?.getD "Invalid"
      IO.println s!"{state}\t{event}\t{revision}\t{effect}"
