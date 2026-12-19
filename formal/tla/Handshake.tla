---- MODULE Handshake ----
EXTENDS RustHandshake

Phases == {"Disconnected", "AwaitSnapshot", "AwaitWelcome", "Viewer", "Writer"}
Events == {"Connect", "SnapshotApplied", "ReadWelcome", "WriteWelcome", "Disconnect", "Send"}

VARIABLES phase, connected, loaded, access, edge
vars == <<phase, connected, loaded, access, edge>>

Init ==
    /\ phase = "Disconnected"
    /\ connected = FALSE
    /\ loaded = FALSE
    /\ access = "None"
    /\ edge = [event |-> "Start", action |-> "Refuse",
                wasConnected |-> FALSE, hadSnapshot |-> FALSE, priorAccess |-> "None"]

Handle(event) ==
    LET observed == RustStep[phase][event]
        reset == event \in {"Connect", "Disconnect"}
    IN  /\ phase' = observed.gate
        /\ connected' = IF reset THEN event = "Connect" ELSE connected
        /\ loaded' = IF reset THEN FALSE ELSE loaded \/ (connected /\ event = "SnapshotApplied")
        /\ access' =
             IF reset THEN "None"
             ELSE IF connected /\ loaded /\ access = "None"
                  THEN CASE event = "WriteWelcome" -> "Write"
                         [] event = "ReadWelcome" -> "Read"
                         [] OTHER -> access
                  ELSE access
        /\ edge' = [event |-> event, action |-> observed.effect, wasConnected |-> connected,
                     hadSnapshot |-> loaded, priorAccess |-> access]

Next == \E event \in Events: Handle(event)
Spec == Init /\ [][Next]_vars

EveryEventEnabled ==
    /\ DOMAIN RustStep = Phases
    /\ \A p \in Phases: DOMAIN RustStep[p] = Events
    /\ \A event \in Events: ENABLED Handle(event)

PhaseTracksCurrentConnection ==
    /\ ((phase = "Disconnected") <=> ~connected)
    /\ ((phase = "AwaitSnapshot") <=> (connected /\ ~loaded))
    /\ ((phase = "AwaitWelcome") <=> (connected /\ loaded /\ access = "None"))
    /\ ((phase = "Viewer") <=> access = "Read")
    /\ ((phase = "Writer") <=> access = "Write")

SendsRequireCurrentWriteGrant ==
    (edge.action = "Push") <=>
        (edge.event = "Send" /\ edge.wasConnected /\ edge.hadSnapshot /\ edge.priorAccess = "Write")

OnlyOrderedHandshakeAccepted ==
    (edge.action = "Accept") <=>
        (edge.event \in {"Connect", "Disconnect"} \/
         (edge.wasConnected /\
          ((edge.event = "SnapshotApplied" /\ ~edge.hadSnapshot) \/
           (edge.event \in {"ReadWelcome", "WriteWelcome"} /\ edge.hadSnapshot /\ edge.priorAccess = "None"))))
====
