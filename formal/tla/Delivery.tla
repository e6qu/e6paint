---- MODULE Delivery ----
EXTENDS Naturals, Sequences, RustDelivery

CONSTANT Limit, Capacity

Lanes == {"Updates", "Presence"}
Interruptions == {"Lagged", "Closed"}
States == {"Live", "Joining", "Stopped"}

VARIABLES published, delivered, edits, cursors, editGap, cursorGap, socket, edge
vars == <<published, delivered, edits, cursors, editGap, cursorGap, socket, edge>>

Observe(lane, event, effect, before, after) ==
    [lane |-> lane, event |-> event, effect |-> effect, before |-> before, after |-> after]

Init ==
    /\ published = 0
    /\ delivered = 0
    /\ edits = <<>>
    /\ cursors = 0
    /\ editGap = FALSE
    /\ cursorGap = FALSE
    /\ socket = "Joining"
    /\ edge = Observe("Updates", "Start", "Idle", 0, 0)

Publish ==
    /\ published < Limit
    /\ published' = published + 1
    /\ IF socket = "Live"
       THEN /\ edits' = Append(IF Len(edits) = Capacity THEN Tail(edits) ELSE edits, published')
            /\ editGap' = (editGap \/ Len(edits) = Capacity)
       ELSE UNCHANGED <<edits, editGap>>
    /\ UNCHANGED <<delivered, cursors, cursorGap, socket, edge>>

Presence ==
    /\ socket = "Live"
    /\ cursors' = IF cursors = Capacity THEN cursors ELSE cursors + 1
    /\ cursorGap' = (cursorGap \/ cursors = Capacity)
    /\ UNCHANGED <<published, delivered, edits, editGap, socket, edge>>

Apply(lane, event) ==
    LET decision == RustStep[lane][event].effect
    IN /\ edge' = Observe(lane, event, decision, delivered, delivered)
       /\ socket' = CASE decision = "Stop" -> "Stopped"
                      [] decision = "Rejoin" -> "Joining"
                      [] OTHER -> socket

ReadGap(lane) ==
    /\ socket = "Live"
    /\ IF lane = "Updates"
       THEN /\ editGap
            /\ editGap' = FALSE
            /\ UNCHANGED cursorGap
       ELSE /\ cursorGap
            /\ cursorGap' = FALSE
            /\ UNCHANGED editGap
    /\ Apply(lane, "Lagged")
    /\ UNCHANGED <<published, delivered, edits, cursors>>

Close(lane) ==
    /\ socket = "Live"
    /\ Apply(lane, "Closed")
    /\ UNCHANGED <<published, delivered, edits, cursors, editGap, cursorGap>>

ReadEdit ==
    /\ socket = "Live"
    /\ ~editGap
    /\ Len(edits) > 0
    /\ delivered' = Head(edits)
    /\ edits' = Tail(edits)
    /\ edge' = Observe("Updates", "Frame", "Send", delivered, delivered')
    /\ UNCHANGED <<published, cursors, editGap, cursorGap, socket>>

ReadCursor ==
    /\ socket = "Live"
    /\ ~cursorGap
    /\ cursors > 0
    /\ cursors' = cursors - 1
    /\ UNCHANGED <<published, delivered, edits, editGap, cursorGap, socket, edge>>

TakeSnapshot ==
    /\ socket # "Live"
    /\ socket' = "Live"
    /\ delivered' = published
    /\ edits' = <<>>
    /\ cursors' = 0
    /\ editGap' = FALSE
    /\ cursorGap' = FALSE
    /\ edge' = Observe("Updates", "Snapshot", "Send", delivered, delivered')
    /\ UNCHANGED published

Next ==
    \/ Publish
    \/ Presence
    \/ \E lane \in Lanes: ReadGap(lane)
    \/ \E lane \in Lanes: Close(lane)
    \/ ReadEdit
    \/ ReadCursor
    \/ TakeSnapshot

Spec == Init /\ [][Next]_vars

PolicyIsTotal ==
    /\ DOMAIN RustStep = Lanes
    /\ \A lane \in Lanes: DOMAIN RustStep[lane] = Interruptions

TypeOK ==
    /\ published \in 0..Limit
    /\ delivered \in 0..published
    /\ Len(edits) <= Capacity
    /\ cursors \in 0..Capacity
    /\ socket \in States

EveryDeliveredEditIsNext == edge.event = "Frame" => edge.after = edge.before + 1
PresenceLagKeepsSocket == (edge.lane = "Presence" /\ edge.event = "Lagged") => socket = "Live"
ClosingEitherLaneStops == edge.event = "Closed" => socket = "Stopped"
====
