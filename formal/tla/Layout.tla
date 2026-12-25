---- MODULE Layout ----
EXTENDS Naturals, RustLayout

VARIABLES action, starts
vars == <<action, starts>>
sizes == <<20, 40, 30, 80>>
actions == {"Left", "Top", "CenterH", "CenterV", "Right", "Bottom",
            "DistributeH", "DistributeV", "EqualGapsH", "EqualGapsV"}

Init ==
    /\ action = "Start"
    /\ starts = <<10, 70, 100, 310>>

\* Each command is applied to a fresh copy of the same four squares.
Next == \E a \in actions :
    /\ action' = a
    /\ starts' = RustStarts[a]

Spec == Init /\ [][Next]_vars

AllLayouts == DOMAIN RustStarts = actions /\ DOMAIN starts = 1..4
EndAt(i) == starts[i] + sizes[i]
TwiceCenter(i) == starts[i] + EndAt(i)

Aligned ==
    /\ action \in {"Left","Top"} => \A i \in 1..4 : starts[i] = 10
    /\ action \in {"Right","Bottom"} => \A i \in 1..4 : EndAt(i) = 390
    /\ action \in {"CenterH","CenterV"} => \A i \in 1..4 : TwiceCenter(i) = 400

CenterSpacing ==
    action \in {"DistributeH","DistributeV"} =>
        /\ TwiceCenter(1) = 40
        /\ TwiceCenter(4) = 700
        /\ \A i \in 1..2 : 2 * TwiceCenter(i+1) = TwiceCenter(i) + TwiceCenter(i+2)

GapSpacing ==
    action \in {"EqualGapsH","EqualGapsV"} =>
        /\ starts[1] = 10
        /\ EndAt(4) = 390
        /\ \A i \in 1..3 : starts[i+1] >= EndAt(i)
        /\ \A i \in 1..2 : starts[i+1] + EndAt(i+1) = starts[i+2] + EndAt(i)
====
