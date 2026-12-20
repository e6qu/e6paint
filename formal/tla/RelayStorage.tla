---- MODULE RelayStorage ----
EXTENDS Integers, Sequences

CONSTANT Limit, SplitRead, KeepStaleFrame

VARIABLES checkpoint, journal, committed, reader, result, cache, served
vars == <<checkpoint, journal, committed, reader, result, cache, served>>

ReadState(phase, base, pinned, copied, head) ==
    [phase |-> phase, checkpoint |-> base, pinnedJournal |-> pinned,
     copiedJournal |-> copied, pinnedHead |-> head]

Comparison(wanted, actual) == [expected |-> wanted, observed |-> actual]

Init ==
    /\ checkpoint = 0
    /\ journal = <<>>
    /\ committed = 0
    /\ reader = ReadState("Idle", 0, <<>>, <<>>, 0)
    /\ result = Comparison(0, 0)
    /\ cache = -1
    /\ served = Comparison(0, 0)

Write ==
    /\ committed < Limit
    /\ committed' = committed + 1
    /\ journal' = Append(journal, committed')
    /\ cache' = IF KeepStaleFrame THEN cache ELSE -1
    /\ UNCHANGED <<checkpoint, reader, result, served>>

Checkpoint ==
    /\ Len(journal) > 0
    /\ checkpoint' = committed
    /\ journal' = <<>>
    /\ UNCHANGED <<committed, reader, result, cache, served>>

OpenView ==
    /\ reader.phase = "Idle"
    /\ reader' = ReadState("Header", checkpoint, journal, <<>>, committed)
    /\ UNCHANGED <<checkpoint, journal, committed, result, cache, served>>

ReadJournal ==
    /\ reader.phase = "Header"
    /\ reader' = [reader EXCEPT
                   !.phase = "Decode",
                   !.copiedJournal = IF SplitRead THEN journal ELSE reader.pinnedJournal]
    /\ UNCHANGED <<checkpoint, journal, committed, result, cache, served>>

Replay ==
    /\ reader.phase = "Decode"
    /\ LET entries == reader.copiedJournal
           contiguous == \A n \in 1..Len(entries): entries[n] = reader.checkpoint + n
           decoded == IF contiguous THEN reader.checkpoint + Len(entries) ELSE -1
       IN result' = Comparison(reader.pinnedHead, decoded)
    /\ reader' = ReadState("Idle", 0, <<>>, <<>>, 0)
    /\ UNCHANGED <<checkpoint, journal, committed, cache, served>>

Join ==
    /\ cache' = IF cache = -1 THEN committed ELSE cache
    /\ served' = Comparison(committed, cache')
    /\ UNCHANGED <<checkpoint, journal, committed, reader, result>>

Rebuild ==
    /\ cache' = -1
    /\ UNCHANGED <<checkpoint, journal, committed, reader, result, served>>

Next == Write \/ Checkpoint \/ OpenView \/ ReadJournal \/ Replay \/ Join \/ Rebuild
Spec == Init /\ [][Next]_vars

RecoveryMatchesPinnedView == result.expected = result.observed
JoinMatchesCommittedHistory == served.expected = served.observed

NoCheckpointDuringRead == ~(reader.phase = "Header" /\ checkpoint > reader.checkpoint)
NoCommitDuringRead == ~(reader.phase = "Header" /\ committed > reader.pinnedHead)
====
