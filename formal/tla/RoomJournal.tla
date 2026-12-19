---- MODULE RoomJournal ----
EXTENDS Naturals, Sequences
CONSTANT Limit, EarlyBroadcast, TornCheckpoint, EarlyReceipt

VARIABLES phase, live, checkpoint, journal, published, confirmed, receipts
vars == <<phase, live, checkpoint, journal, published, confirmed, receipts>>

Init ==
    /\ phase = "Idle"
    /\ live = 0
    /\ checkpoint = 0
    /\ journal = <<>>
    /\ published = 0
    /\ confirmed = 0
    /\ receipts = {}

Recovered == IF Len(journal) = 0 THEN checkpoint ELSE journal[Len(journal)]

Stage ==
    /\ phase = "Idle"
    /\ live < Limit
    /\ phase' = "Staged"
    /\ live' = live + 1
    /\ UNCHANGED <<checkpoint, journal, published, confirmed, receipts>>

Commit ==
    /\ phase = "Staged"
    /\ journal' = Append(journal, live)
    /\ phase' = "Stored"
    /\ UNCHANGED <<live, checkpoint, published, confirmed, receipts>>

Reject ==
    /\ phase = "Staged"
    /\ phase' = "Idle"
    /\ live' = Recovered
    /\ UNCHANGED <<checkpoint, journal, published, confirmed, receipts>>

Broadcast ==
    /\ phase = "Stored" \/ (EarlyBroadcast /\ phase = "Staged")
    /\ phase' = "Broadcasted"
    /\ published' = live
    /\ UNCHANGED <<live, checkpoint, journal, confirmed, receipts>>

QueueReceipt ==
    /\ phase = "Broadcasted" \/ (EarlyReceipt /\ phase = "Staged")
    /\ phase' = "Idle"
    /\ receipts' = receipts \cup {live}
    /\ UNCHANGED <<live, checkpoint, journal, published, confirmed>>

DeliverReceipt(revision) ==
    /\ revision \in receipts
    /\ receipts' = receipts \ {revision}
    /\ confirmed' = IF confirmed < revision THEN revision ELSE confirmed
    /\ UNCHANGED <<phase, live, checkpoint, journal, published>>

Checkpoint ==
    /\ phase = "Idle"
    /\ Len(journal) > 0
    /\ checkpoint' = live
    /\ journal' = <<>>
    /\ UNCHANGED <<phase, live, published, confirmed, receipts>>

PruneBeforeCheckpoint ==
    /\ TornCheckpoint
    /\ phase = "Idle"
    /\ Len(journal) > 0
    /\ journal' = <<>>
    /\ UNCHANGED <<phase, live, checkpoint, published, confirmed, receipts>>

Restart ==
    /\ phase' = "Idle"
    /\ live' = Recovered
    /\ receipts' = {}
    /\ UNCHANGED <<checkpoint, journal, published, confirmed>>

Next ==
    \/ Stage
    \/ Commit
    \/ Reject
    \/ Broadcast
    \/ QueueReceipt
    \/ \E revision \in receipts: DeliverReceipt(revision)
    \/ Checkpoint
    \/ PruneBeforeCheckpoint
    \/ Restart

Spec == Init /\ [][Next]_vars

JournalFollowsCheckpoint ==
    \A n \in 1..Len(journal): journal[n] = checkpoint + n

PublishedSurvivesRestart == published <= Recovered
ConfirmedSurvivesRestart == confirmed <= Recovered

NoPendingWriteAfterAReceipt == ~ (phase = "Staged" /\ live > Recovered /\ confirmed > 0)
NoCheckpointAfterAReceipt == ~ (checkpoint > 0 /\ confirmed > 0 /\ Len(journal) = 0)
NoCheckpointWithAQueuedReceipt == ~(checkpoint \in receipts /\ checkpoint > 0 /\ confirmed < checkpoint)
NoNextWriteWithAQueuedReceipt == ~(phase = "Staged" /\ \E revision \in receipts: revision < live)
====
