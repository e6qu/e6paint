---- MODULE Editor ----
EXTENDS RustEditor

VARIABLES mode, prior, action, result
vars == <<mode, prior, action, result>>

Modes == {"Separate", "Grouped", "Joined", "Blank"}
Edits(m) == {"Stretch", "Constrain", "Turn"} \cup
    CASE m = "Separate" -> {"Group", "Merge", "Intersect"}
      [] m = "Grouped" -> {"Ungroup", "Undo"}
      [] m = "Joined" -> {"Split", "Undo"}
      [] OTHER -> {"Undo"}

Init ==
    /\ mode = "Separate"
    /\ prior = "Separate"
    /\ action = "Start"
    /\ result = "Ready"

\* One-step undo is exercised immediately after the structural edit.
Next == \E e \in Edits(mode) :
    /\ e = "Undo" => action \in {"Merge", "Intersect", "Group"}
    /\ prior' = mode
    /\ action' = e
    /\ mode' = RustStep[mode][e].gate
    /\ result' = RustStep[mode][e].effect

Spec == Init /\ [][Next]_vars

AllJourneys ==
    /\ mode \in Modes
    /\ DOMAIN RustStep = Modes
    /\ \A m \in Modes : DOMAIN RustStep[m] = Edits(m)

RotationUnits ==
    action = "Turn" =>
        /\ mode = prior
        /\ result = CASE prior = "Separate" -> "OwnCenters"
                      [] prior = "Grouped" -> "GroupCenter"
                      [] OTHER -> "OneCenter"

FreeUnlessConstrained ==
    action \in {"Stretch", "Constrain"} =>
        /\ mode = prior
        /\ result = IF action = "Stretch" THEN "Wider" ELSE "Proportional"

MergeKeepsOne ==
    /\ (action = "Intersect") => (mode = "Blank" /\ result = "NoInk")
    /\ (action = "Merge") => (mode = "Joined" /\ result = "TwoRegions")

SelectionLifecycle ==
    /\ (action = "Group") => (mode = "Grouped" /\ result = "OneGroup")
    /\ (action \in {"Split", "Ungroup"}) => (mode = "Separate" /\ result = "TwoObjects")
    /\ (action = "Undo") => (mode = "Separate" /\ result = "Restored")
====
