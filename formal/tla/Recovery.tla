---- MODULE Recovery ----
EXTENDS RustRecovery

States == {"Loading", "Ready", "Protected"}
RestoreEvents == {"Loaded", "MissingPrimary", "MissingCopy", "Failed"}
Events == RestoreEvents \cup {"Autosave", "Reset"}
Effects == {"Ignore", "Install", "Seed", "Protect", "Write", "Reset"}

VARIABLES gate, pending, quarantined, edge
vars == <<gate, pending, quarantined, edge>>

Init ==
    /\ gate = "Loading"
    /\ pending = TRUE
    /\ quarantined = FALSE
    /\ edge = [event |-> "Start", effect |-> "Ignore",
                wasPending |-> TRUE, wasQuarantined |-> FALSE]

Handle(event) ==
    LET observed == RustStep[gate][event]
    IN  /\ gate' = observed.gate
        /\ edge' = [event |-> event, effect |-> observed.effect,
                     wasPending |-> pending, wasQuarantined |-> quarantined]
        /\ pending' = (pending /\ event \notin RestoreEvents)
        /\ quarantined' =
             IF event = "Reset" /\ ~pending THEN FALSE
             ELSE quarantined \/ (pending /\ event \in {"MissingCopy", "Failed"})

Next == \E event \in Events: Handle(event)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ gate \in States
    /\ pending \in BOOLEAN
    /\ quarantined \in BOOLEAN
    /\ edge \in [event: Events \cup {"Start"}, effect: Effects,
                 wasPending: BOOLEAN, wasQuarantined: BOOLEAN]
    /\ DOMAIN RustStep = States
    /\ \A s \in States: DOMAIN RustStep[s] = Events

EveryEventEnabled == \A event \in Events: ENABLED Handle(event)

GateTracksReadHistory ==
    /\ ((gate = "Loading") <=> pending)
    /\ ((gate = "Protected") <=> quarantined)

AutomaticWritesRespectRecovery ==
    (edge.effect = "Write") <=>
        (edge.event = "Autosave" /\ ~edge.wasPending /\ ~edge.wasQuarantined)

OnlyPrimaryAbsenceSeeds ==
    (edge.effect = "Seed") <=> (edge.wasPending /\ edge.event = "MissingPrimary")

OnlyFirstSuccessfulReadInstalls ==
    (edge.effect = "Install") <=> (edge.wasPending /\ edge.event = "Loaded")

FailuresAreVisible ==
    (edge.effect = "Protect") <=>
        (edge.wasPending /\ edge.event \in {"Failed", "MissingCopy"})

OnlyExplicitResetReopens ==
    (edge.effect = "Reset") <=> (~edge.wasPending /\ edge.event = "Reset")
====
