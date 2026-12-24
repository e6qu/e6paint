---- MODULE Receipt ----
EXTENDS RustReceipt

States == {"Idle", "First", "Following", "Replay", "Retry", "Already"}
Events == {"Old", "One", "Two", "Later"}
PendingId == [Idle |-> "None", First |-> "One", Following |-> "Two", Replay |-> "Two", Retry |-> "Two", Already |-> "Two"]
Previous == [Idle |-> "Zero", First |-> "Zero", Following |-> "First", Replay |-> "Zero", Retry |-> "Zero", Already |-> "First"]
Sent == [Idle |-> "Zero", First |-> "First", Following |-> "Second", Replay |-> "First", Retry |-> "Second", Already |-> "First"]

VARIABLES state, edge
vars == <<state, edge>>

Init ==
    /\ state \in States
    /\ edge = [event |-> "None", effect |-> "Ignore", gate |-> Previous[state]]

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

OnlyMatchingReceiptConfirms ==
    (edge.effect = "Confirm") <=>
        (edge.event \in Events /\ edge.event = PendingId[state])

ReceiptAdvancesOnlyItsRevision ==
    edge.gate = IF edge.event \in Events /\ edge.event = PendingId[state]
                THEN Sent[state] ELSE Previous[state]
====
