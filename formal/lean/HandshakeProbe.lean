import Handshake

open Handshake

def tag [Repr α] (value : α) : String :=
  (reprStr value |>.splitOn ".").getLastD ""

def main : IO Unit := do
  for phase in [Phase.Disconnected, .AwaitSnapshot, .AwaitWelcome, .Viewer, .Writer] do
    for event in [Event.Connect, .SnapshotApplied, .ReadWelcome, .WriteWelcome, .Disconnect, .Send] do
      let (next, action) := step phase event
      IO.println s!"{tag phase}\t{tag event}\t{tag next}\t{tag action}"
