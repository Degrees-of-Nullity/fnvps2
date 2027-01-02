---------------------------- MODULE WiderPursuit ----------------------------
\* Formal model of combat door pursuit (laws 66.5 to 66.8):
\* two rooms, two actors, one lockable door, pending pursuits, arrival slots,
\* cancellation on death/lock/player-return, and save/load snapshot.
EXTENDS Integers, FiniteSets

CONSTANTS Bug  \* "" for valid model; one rule name omitted for mutant runs

Rooms == {1, 2}
Actors == {1, 2}
Slots == {0, 1, 2}  \* 0 = unplaced / origin, 1..2 = distinct lateral arrival slots in room 2

VARIABLES
    playerRoom,     \* 1 or 2
    doorLocked,     \* BOOLEAN
    inRoom,         \* [Actors -> SUBSET Rooms]
    alive,          \* [Actors -> BOOLEAN]
    pending,        \* [Actors -> BOOLEAN]
    arrSlot,        \* [Actors -> Slots]
    deadCrossed,    \* BOOLEAN latch
    lockedCrossed,  \* BOOLEAN latch
    leftCrossed,    \* BOOLEAN latch
    hasSave,        \* BOOLEAN
    snap            \* saved snapshot record or "none"

vars == <<playerRoom, doorLocked, inRoom, alive, pending, arrSlot,
          deadCrossed, lockedCrossed, leftCrossed, hasSave, snap>>

ClearLatches ==
    /\ deadCrossed' = FALSE
    /\ lockedCrossed' = FALSE
    /\ leftCrossed' = FALSE

Init ==
    /\ playerRoom = 1
    /\ doorLocked = FALSE
    /\ inRoom = [a \in Actors |-> {1}]
    /\ alive = [a \in Actors |-> TRUE]
    /\ pending = [a \in Actors |-> FALSE]
    /\ arrSlot = [a \in Actors |-> 0]
    /\ deadCrossed = FALSE
    /\ lockedCrossed = FALSE
    /\ leftCrossed = FALSE
    /\ hasSave = FALSE
    /\ snap = "none"

\* Player crosses from room 1 to room 2, noting eligible actors in room 1.
PlayerCrossTo2 ==
    /\ playerRoom = 1
    /\ playerRoom' = 2
    /\ pending' = [a \in Actors |->
         IF (1 \in inRoom[a]) /\ alive[a] /\ (~doorLocked \/ Bug = "check locked")
         THEN TRUE
         ELSE pending[a]]
    /\ ClearLatches
    /\ UNCHANGED <<doorLocked, inRoom, alive, arrSlot, hasSave, snap>>

\* Player returns from room 2 to room 1.
PlayerReturnTo1 ==
    /\ playerRoom = 2
    /\ playerRoom' = 1
    /\ pending' = IF Bug = "check player in dest"
                  THEN pending
                  ELSE [a \in Actors |-> FALSE]
    /\ ClearLatches
    /\ UNCHANGED <<doorLocked, inRoom, alive, arrSlot, hasSave, snap>>

\* Actor dies while in room 1 or pending.
KillActor(a) ==
    /\ alive[a]
    /\ alive' = [alive EXCEPT ![a] = FALSE]
    /\ pending' = IF Bug = "check alive"
                  THEN pending
                  ELSE [pending EXCEPT ![a] = FALSE]
    /\ ClearLatches
    /\ UNCHANGED <<playerRoom, doorLocked, inRoom, arrSlot, hasSave, snap>>

\* Door becomes locked or unlocked.
ToggleLock ==
    /\ doorLocked' = ~doorLocked
    /\ pending' = IF ~doorLocked /\ Bug # "check locked"
                  THEN [a \in Actors |-> FALSE]
                  ELSE pending
    /\ ClearLatches
    /\ UNCHANGED <<playerRoom, inRoom, alive, arrSlot, hasSave, snap>>

FreeSlot ==
    IF Bug = "distinct arrival slot"
    THEN 1
    ELSE IF \E a \in Actors : (2 \in inRoom[a]) /\ arrSlot[a] = 1 THEN 2 ELSE 1

\* A pending actor completes crossing into room 2.
CrossFinish(a) ==
    /\ pending[a]
    /\ LET okAlive == alive[a]
           okLock == ~doorLocked
           okPlayer == playerRoom = 2
           canCross == (okAlive \/ Bug = "check alive")
                       /\ (okLock \/ Bug = "check locked")
                       /\ (okPlayer \/ Bug = "check player in dest")
       IN /\ canCross
          /\ pending' = [pending EXCEPT ![a] = FALSE]
          /\ inRoom' = [inRoom EXCEPT ![a] =
               IF Bug = "remove from origin" THEN {1, 2}
               ELSE IF Bug = "place in dest" THEN {}
               ELSE {2}]
          /\ arrSlot' = [arrSlot EXCEPT ![a] = FreeSlot]
          /\ deadCrossed' = ~okAlive
          /\ lockedCrossed' = ~okLock
          /\ leftCrossed' = ~okPlayer
          /\ UNCHANGED <<playerRoom, doorLocked, alive, hasSave, snap>>

Save ==
    /\ ~hasSave
    /\ hasSave' = TRUE
    /\ snap' = [playerRoom |-> playerRoom, doorLocked |-> doorLocked,
                inRoom |-> inRoom, alive |-> alive, pending |-> pending,
                arrSlot |-> arrSlot]
    /\ ClearLatches
    /\ UNCHANGED <<playerRoom, doorLocked, inRoom, alive, pending, arrSlot>>

Load ==
    /\ hasSave
    /\ playerRoom' = snap.playerRoom
    /\ doorLocked' = snap.doorLocked
    /\ inRoom' = snap.inRoom
    /\ alive' = snap.alive
    /\ pending' = snap.pending
    /\ arrSlot' = snap.arrSlot
    /\ ClearLatches
    /\ UNCHANGED <<hasSave, snap>>

Next ==
    \/ PlayerCrossTo2
    \/ PlayerReturnTo1
    \/ ToggleLock
    \/ \E a \in Actors : KillActor(a) \/ CrossFinish(a)
    \/ Save
    \/ Load

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ playerRoom \in Rooms
    /\ doorLocked \in BOOLEAN
    /\ inRoom \in [Actors -> SUBSET Rooms]
    /\ alive \in [Actors -> BOOLEAN]
    /\ pending \in [Actors -> BOOLEAN]
    /\ arrSlot \in [Actors -> Slots]
    /\ hasSave \in BOOLEAN

ExactlyOneRoom == \A a \in Actors : Cardinality(inRoom[a]) = 1
DeadNeverCrosses == ~deadCrossed
LockedBlocksPursuit == ~lockedCrossed
PlayerLeftCancels == ~leftCrossed
NoStacking ==
    \A a, b \in Actors :
        (a # b /\ (2 \in inRoom[a]) /\ (2 \in inRoom[b])) => arrSlot[a] # arrSlot[b]

=============================================================================
