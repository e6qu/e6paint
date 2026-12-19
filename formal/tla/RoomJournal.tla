---- MODULE RoomJournal ----
EXTENDS Naturals, Sequences
CONSTANT Limit, EarlyBroadcast, TornCheckpoint, EarlyReceipt

VARIABLES phase, live, checkpoint, journal, published, confirmed
vars == <<phase, live, checkpoint, journal, published, confirmed>>

Init ==
    /\ phase = "Idle"
    /\ live = 0
    /\ checkpoint = 0
    /\ journal = <<>>
    /\ published = 0
    /\ confirmed = 0

Recovered == IF Len(journal) = 0 THEN checkpoint ELSE journal[Len(journal)]

Stage ==
    /\ phase = "Idle"
    /\ live < Limit
    /\ phase' = "Staged"
    /\ live' = live + 1
    /\ UNCHANGED <<checkpoint, journal, published, confirmed>>

Commit ==
    /\ phase = "Staged"
    /\ journal' = Append(journal, live)
    /\ phase' = "Stored"
    /\ UNCHANGED <<live, checkpoint, published, confirmed>>

Reject ==
    /\ phase = "Staged"
    /\ phase' = "Idle"
    /\ live' = Recovered
    /\ UNCHANGED <<checkpoint, journal, published, confirmed>>

Broadcast ==
    /\ phase = "Stored" \/ (EarlyBroadcast /\ phase = "Staged")
    /\ phase' = "Broadcasted"
    /\ published' = live
    /\ UNCHANGED <<live, checkpoint, journal, confirmed>>

Receipt ==
    /\ phase = "Broadcasted" \/ (EarlyReceipt /\ phase = "Staged")
    /\ phase' = "Idle"
    /\ confirmed' = live
    /\ UNCHANGED <<live, checkpoint, journal, published>>

Checkpoint ==
    /\ phase = "Idle"
    /\ Len(journal) > 0
    /\ checkpoint' = live
    /\ journal' = <<>>
    /\ UNCHANGED <<phase, live, published, confirmed>>

PruneBeforeCheckpoint ==
    /\ TornCheckpoint
    /\ phase = "Idle"
    /\ Len(journal) > 0
    /\ journal' = <<>>
    /\ UNCHANGED <<phase, live, checkpoint, published, confirmed>>

Restart ==
    /\ phase' = "Idle"
    /\ live' = Recovered
    /\ UNCHANGED <<checkpoint, journal, published, confirmed>>

Next == Stage \/ Commit \/ Reject \/ Broadcast \/ Receipt \/ Checkpoint \/ PruneBeforeCheckpoint \/ Restart
Spec == Init /\ [][Next]_vars

JournalFollowsCheckpoint ==
    \A n \in 1..Len(journal): journal[n] = checkpoint + n

PublishedSurvivesRestart == published <= Recovered
ConfirmedSurvivesRestart == confirmed <= Recovered

NoPendingWriteAfterAReceipt == ~ (phase = "Staged" /\ live > Recovered /\ confirmed > 0)
NoCheckpointAfterAReceipt == ~ (checkpoint > 0 /\ confirmed > 0 /\ Len(journal) = 0)
====
