import RoomAccess

open RoomAccess

def tag (role : Role) : String :=
  (reprStr role |>.splitOn ".").getLastD ""

def effect (allow : Bool) : String :=
  if allow then "Allow" else "Deny"

def main : IO Unit := do
  let roles := [Role.Viewer, .Editor, .Admin, .Owner]
  for role in roles do
    IO.println s!"{tag role}\tEdit\t{tag role}\t{effect (canEdit role)}"
    for guest in roles do
      IO.println s!"{tag role}\t{tag guest}\t{tag role}\t{effect (canInvite role guest)}"
