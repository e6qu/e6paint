---- MODULE Outbox ----
EXTENDS RustOutbox

ReceiptStates == {"FirstInFlight", "Disconnected", "Retry", "FirstConfirmed"}
WarningStates == {"Volatile", "Local", "Relay", "Initial", "InitialStored", "Gesture"}
States == ReceiptStates \cup WarningStates
Events == {"Old", "First", "Next"}

VARIABLES state, edge
vars == <<state, edge>>

Init ==
    /\ state \in States
    /\ edge = [event |-> "Start", effect |-> "Keep", gate |-> "Both"]

Handle(event) ==
    LET observed == RustStep[state][event]
    IN  /\ edge' = [event |-> event, effect |-> observed.effect, gate |-> observed.gate]
        /\ UNCHANGED state

Next == \E event \in Events: Handle(event)
Spec == Init /\ [][Next]_vars

EveryEventEnabled ==
    /\ DOMAIN RustStep = States
    /\ \A s \in States: DOMAIN RustStep[s] = Events
    /\ \A event \in Events: ENABLED Handle(event)

OnlyCoveredRecordsCanBePruned ==
    /\ ((edge.effect = "PruneBoth") <=> (state = "Retry" /\ edge.event = "Next"))
    /\ ((edge.effect = "PruneFirst") <=> (state = "FirstInFlight" /\ edge.event = "First"))

LaterRecordsStayPending ==
    (state \in ReceiptStates /\ edge.event \in Events) =>
       IF state = "Retry" /\ edge.event = "Next" THEN edge.gate = "None"
       ELSE IF state = "FirstConfirmed" \/ (state = "FirstInFlight" /\ edge.event = "First")
            THEN edge.gate = "Later" ELSE edge.gate = "Both"

WarnUntilAnEditHasADurableCopy ==
    (state \in WarningStates /\ edge.event \in Events) =>
        ((edge.effect = "Leave") <=> (state \in {"Local", "Relay", "InitialStored"}))
====
