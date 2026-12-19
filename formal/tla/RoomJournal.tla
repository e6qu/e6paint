---- MODULE RoomJournal ----
EXTENDS Naturals, Sequences
CONSTANT Limit, EarlyBroadcast, TornCheckpoint

VARIABLES live, checkpoint, journal, published
vars == <<live, checkpoint, journal, published>>

Init == live = 0 /\ checkpoint = 0 /\ journal = <<>> /\ published = 0

Recovered == IF Len(journal) = 0 THEN checkpoint ELSE journal[Len(journal)]

Stage ==
    /\ live = Recovered
    /\ live < Limit
    /\ live' = live + 1
    /\ UNCHANGED <<checkpoint, journal, published>>

Commit ==
    /\ live = Recovered + 1
    /\ journal' = Append(journal, live)
    /\ UNCHANGED <<live, checkpoint, published>>

Broadcast ==
    /\ live > published
    /\ EarlyBroadcast \/ live = Recovered
    /\ published' = live
    /\ UNCHANGED <<live, checkpoint, journal>>

Checkpoint ==
    /\ Len(journal) > 0
    /\ live = Recovered
    /\ checkpoint' = live
    /\ journal' = <<>>
    /\ UNCHANGED <<live, published>>

PruneBeforeCheckpoint ==
    /\ TornCheckpoint
    /\ Len(journal) > 0
    /\ journal' = <<>>
    /\ UNCHANGED <<live, checkpoint, published>>

Restart ==
    /\ live' = Recovered
    /\ UNCHANGED <<checkpoint, journal, published>>

Next == Stage \/ Commit \/ Broadcast \/ Checkpoint \/ PruneBeforeCheckpoint \/ Restart
Spec == Init /\ [][Next]_vars

JournalFollowsCheckpoint ==
    \A n \in 1..Len(journal): journal[n] = checkpoint + n

PublishedSurvivesRestart == published <= Recovered
====
