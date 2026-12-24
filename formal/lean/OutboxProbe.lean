import RoomSync

open Outbox

def main : IO Unit := do
  let events := [("Old", 0), ("First", 1), ("Next", 2)]
  for (state, pending, captured, id) in [
      ("FirstInFlight", [Record.First, .Later], [.First], some 1),
      ("Disconnected", [Record.First, .Later], [], none),
      ("Retry", [Record.First, .Later], [.First, .Later], some 2),
      ("FirstConfirmed", [Record.Later], [], none)] do
    for (event, echoed) in events do
      let remove := RoomSync.prunable 0 (id.map (fun n => (n, n))) echoed captured
      let deleted := pending.filter (remove)
      let after := pending.filter (fun record => !remove record)
      let gate := if after.length = 2 then "Both" else if after.isEmpty then "None" else "Later"
      let effect := if deleted.length = 2 then "PruneBoth"
                    else if deleted.isEmpty then "Keep" else "PruneFirst"
      IO.println s!"{state}\t{event}\t{gate}\t{effect}"
  for (state, revision, relay, device, openTransaction, initial, initialOnDevice) in [
      ("Volatile", 2, 1, 0, false, false, false),
      ("Local", 2, 1, 2, false, false, false),
      ("Relay", 2, 2, 0, false, false, false),
      ("Initial", 0, 0, 0, false, true, false),
      ("InitialStored", 0, 0, 0, false, true, true),
      ("Gesture", 2, 2, 2, true, false, false)] do
    for (event, _) in events do
      let effect := if safeToLeave revision relay device openTransaction initial initialOnDevice
        then "Leave" else "Warn"
      IO.println s!"{state}\t{event}\t{state}\t{effect}"
