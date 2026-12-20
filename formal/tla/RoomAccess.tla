---- MODULE RoomAccess ----
EXTENDS RustRoomAccess

Roles == {"Viewer", "Editor", "Admin", "Owner"}
Requests == Roles \cup {"Edit"}

VARIABLES role, request, granted
vars == <<role, request, granted>>

Decide(who, action) ==
    /\ role' = who
    /\ request' = action
    /\ granted' = (RustStep[who][action].effect = "Allow")

Init ==
    /\ role = "Viewer"
    /\ request = "Edit"
    /\ granted = FALSE

Next == \E who \in Roles, action \in Requests : Decide(who, action)
Spec == Init /\ [][Next]_vars

OnlyWritersEdit == (request = "Edit") => (granted <=> role # "Viewer")
OwnerAccessStaysPrivate == (request = "Owner") => ~granted
OnlyOwnersInviteAdmins == (request = "Admin") => (granted <=> role = "Owner")
ManagersInviteGuests ==
    (request \in {"Viewer", "Editor"}) => (granted <=> role \in {"Admin", "Owner"})
====
