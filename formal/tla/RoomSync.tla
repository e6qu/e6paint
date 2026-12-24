---- MODULE RoomSync ----
EXTENDS RoomJournal
Auth == INSTANCE RustRoomAccess
Session == INSTANCE RustHandshake
Stream == INSTANCE RustDelivery
Ack == INSTANCE RustReceipt
Keys == INSTANCE RustOutbox

CONSTANT RemapStale, KeepGrant
VARIABLES client, role, batch, packets, remaining, acked, stale, crashed, wrong
localState == <<client, role, batch, packets, remaining, acked, stale, crashed, wrong>>
allVars == <<vars, localState>>

Start ==
    /\ Init
    /\ client = "Disconnected"
    /\ role = "None"
    /\ batch = "Unsent"
    /\ packets = [rev \in 1..Limit |-> 0]
    /\ remaining = "Both"
    /\ acked = 0
    /\ stale = FALSE
    /\ crashed = FALSE
    /\ wrong = FALSE

Join(event) ==
    /\ event \in {"Connect", "SnapshotApplied"}
    /\ IF event = "Connect" THEN client = "Disconnected" ELSE client = "AwaitSnapshot"
    /\ client' = Session!RustStep[client][event].gate
    /\ UNCHANGED <<role, batch, packets, remaining, acked, stale, crashed, wrong, vars>>

Welcome(who) ==
    /\ client = "AwaitWelcome"
    /\ LET event == IF Auth!RustStep[who]["Edit"].effect = "Allow"
                    THEN "WriteWelcome" ELSE "ReadWelcome"
       IN client' = Session!RustStep[client][event].gate
    /\ role' = who
    /\ UNCHANGED <<batch, packets, remaining, acked, stale, crashed, wrong, vars>>

\* The first capture contains one key. A second edit arrives immediately
\* afterwards. A retry captures both. Journal sequence and send ID differ
\* when a crash or rejection loses the staged first write.
Send ==
    /\ batch \in {"Unsent", "Retired"}
    /\ Session!RustStep[client]["Send"].effect = "Push"
    /\ Stage
    /\ batch' = IF batch = "Unsent" THEN "First" ELSE "Retry"
    /\ packets' = [packets EXCEPT ![live'] = IF batch = "Unsent" THEN 1 ELSE 2]
    /\ UNCHANGED <<client, role, remaining, acked, stale, crashed, wrong>>

Drop ==
    /\ client' = IF KeepGrant THEN client ELSE Session!RustStep[client]["Disconnect"].gate
    /\ role' = "None"
    /\ batch' = CASE batch = "First" -> "Retired"
                  [] batch = "Retry" -> "Exhausted"
                  [] OTHER -> batch
    /\ UNCHANGED <<remaining, acked, stale, packets, wrong>>

Interrupt(lane, event) ==
    /\ client \in {"Writer", "Viewer"}
    /\ IF Stream!RustStep[lane][event].effect = "Continue"
       THEN UNCHANGED localState ELSE Drop /\ UNCHANGED crashed
    /\ UNCHANGED vars

Crash ==
    /\ Restart /\ Drop /\ crashed' = (crashed \/ (phase = "Staged" /\ batch = "First"))

RejectWrite ==
    /\ Reject /\ Drop /\ UNCHANGED crashed

Deliver(rev) ==
    /\ DeliverReceipt(rev)
    /\ IF batch \in {"First", "Retry", "Retired"}
       THEN LET id == packets[rev]
                current == IF batch = "First" THEN 1 ELSE IF batch = "Retry" THEN 2 ELSE 0
                echo == IF RemapStale /\ current = 2 THEN 2 ELSE id
                a == Ack!RustStep[IF current = 0 THEN "Idle" ELSE batch]
                                  [IF echo = 1 THEN "One" ELSE "Two"]
                k == Keys!RustStep[CASE current = 1 -> "FirstInFlight"
                                     [] current = 2 -> "Retry"
                                     [] OTHER -> "Disconnected"]
                                   [IF echo = 1 THEN "First" ELSE "Next"]
            IN /\ acked' = CASE a.gate = "Zero" -> 0 [] a.gate = "First" -> 1 [] OTHER -> 2
               /\ remaining' = k.gate
               /\ batch' = IF a.effect = "Confirm" THEN "Done" ELSE batch
               /\ stale' = (stale \/ (id # current /\ current = 2))
               /\ wrong' = (id # current /\ (acked' # acked \/ remaining' # remaining))
               /\ UNCHANGED <<client, role, packets, crashed>>
       ELSE UNCHANGED localState

Advance ==
    \/ \E e \in {"Connect", "SnapshotApplied"}: Join(e)
    \/ \E r \in DOMAIN Auth!RustStep: Welcome(r)
    \/ \E l \in {"Updates", "Presence"}, e \in {"Lagged", "Closed"}: Interrupt(l, e)
    \/ Send \/ RejectWrite \/ Crash
    \/ ((Commit \/ Broadcast \/ QueueReceipt \/ Checkpoint) /\ UNCHANGED localState)
    \/ \E rev \in receipts: Deliver(rev)

SessionSpec == Start /\ [][Advance]_allVars
FreshWriteAccess == client = "Writer" => role \in {"Editor", "Admin", "Owner"}
ConfirmationBackedByDisk == acked = 0 \/ \E rev \in 1..Recovered: packets[rev] = acked
CapturedKeysOnly == remaining = CASE acked = 0 -> "Both" [] acked = 1 -> "Later" [] OTHER -> "None"

ReceiptIdentity == ~wrong

NoStaleDuringRetry == ~(stale /\ batch = "Retry" /\ acked = 0)
NoRetryAfterCrash == ~(crashed /\ acked = 2 /\ packets[1] = 2 /\ checkpoint = 1)
NoLaterEditRetained == ~(acked = 1 /\ remaining = "Later")
====
