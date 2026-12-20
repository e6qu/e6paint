---- MODULE CheckpointPrefix ----
EXTENDS Naturals, Sequences

CONSTANT Limit, WritePastCutoff, PrunePastCutoff, ReplaceNewer

VARIABLES committed, snapshot, watermark, journal, jobs, previous
vars == <<committed, snapshot, watermark, journal, jobs, previous>>

Job(cutoff, phase, frame) ==
    [through |-> cutoff, phase |-> phase, frame |-> frame]

Init ==
    /\ committed = <<>>
    /\ snapshot = <<>>
    /\ watermark = 0
    /\ journal = <<>>
    /\ jobs = {}
    /\ previous = 0

Write ==
    /\ Len(committed) < Limit
    /\ LET next == Len(committed) + 1
       IN /\ committed' = Append(committed, next)
          /\ journal' = Append(journal, next)
    /\ UNCHANGED <<snapshot, watermark, jobs, previous>>

Schedule ==
    /\ Len(journal) > 0
    /\ jobs' = jobs \cup {Job(journal[Len(journal)], "Queued", <<>>)}
    /\ UNCHANGED <<committed, snapshot, watermark, journal, previous>>

Prepare(job) ==
    /\ job.phase = "Queued"
    /\ IF watermark >= job.through
       THEN jobs' = jobs \ {job}
       ELSE LET belongs(revision) == revision <= job.through
                frame == snapshot \o (IF WritePastCutoff THEN journal ELSE SelectSeq(journal, belongs))
            IN jobs' = (jobs \ {job}) \cup {Job(job.through, "Prepared", frame)}
    /\ UNCHANGED <<committed, snapshot, watermark, journal, previous>>

Publish(job) ==
    /\ job.phase = "Prepared"
    /\ jobs' = jobs \ {job}
    /\ IF watermark < job.through \/ ReplaceNewer
       THEN LET keep(revision) == revision > job.through
            IN /\ snapshot' = job.frame
               /\ journal' = IF PrunePastCutoff THEN <<>> ELSE SelectSeq(journal, keep)
               /\ previous' = watermark
               /\ watermark' = job.through
       ELSE UNCHANGED <<snapshot, watermark, journal, previous>>
    /\ UNCHANGED committed

Restart ==
    /\ jobs' = {}
    /\ UNCHANGED <<committed, snapshot, watermark, journal, previous>>

Next ==
    \/ Write
    \/ Schedule
    \/ \E job \in jobs: Prepare(job)
    \/ \E job \in jobs: Publish(job)
    \/ Restart

Spec == Init /\ [][Next]_vars

CheckpointNeverRegresses == watermark >= previous
RecoveryRetainsCommittedHistory == snapshot \o journal = committed

NoEditWhileCheckpointQueued ==
    ~(\E job \in jobs: job.phase = "Queued" /\ job.through < Len(committed))

NoSupersededCheckpoint ==
    ~(\E job \in jobs: job.phase = "Prepared" /\ job.through < watermark)
====
