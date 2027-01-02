---------------------------- MODULE WiderRespawn ----------------------------
\* Formal model of encounter zone level locking, cell respawn, protected actors,
\* safe storage, and save/load consistency (laws 66.1, 66.3, 66.4).
\* Small world: 2 cells, 2 zones (zone 2 has Never Resets), 2 actors in cell 1
\* (actor 1 respawns unless holding a corpse quest item; actor 2 is quest-important),
\* 3 containers (1 respawning in cell 1, 2 player-safe in cell 1, 3 respawning in cell 2).
EXTENDS Integers, FiniteSets

CONSTANTS
    MaxT,       \* discrete clock bound
    Delay,      \* respawn delay in clock steps (represents 72 h)
    MaxLv,      \* player level bound
    Bug         \* "" for valid model; one rule name omitted for mutant runs

Cells == {1, 2}
Zones == {1, 2}
Actors == {1, 2}
Conts == {1, 2, 3}

CellZone == [c \in Cells |-> c]
NeverResets == [z \in Zones |-> z = 2]
ZoneMin == [z \in Zones |-> 1]
ActorCell == [a \in Actors |-> 1]
ActorRespawns == [a \in Actors |-> TRUE]
ActorQuestImportant == [a \in Actors |-> a = 2]
ContCell == [k \in Conts |-> IF k = 3 THEN 2 ELSE 1]
ContRespawns == [k \in Conts |-> TRUE]
ContSafe == [k \in Conts |-> k = 2]

VARIABLES
    now,            \* 0..MaxT
    playerLv,       \* 1..MaxLv
    atCell,         \* 0 (outside) or c \in Cells
    visited,        \* [Cells -> BOOLEAN]
    lastLeft,       \* [Cells -> -1..MaxT], -1 if never left
    zoneLocked,     \* [Zones -> BOOLEAN]
    zoneLv,         \* [Zones -> 0..MaxLv]
    actorAlive,     \* [Actors -> BOOLEAN]
    corpseQuest,    \* [Actors -> BOOLEAN]
    actorLv,        \* [Actors -> 0..MaxLv]
    contChanged,    \* [Conts -> BOOLEAN]
    hasSave,        \* BOOLEAN
    snap,           \* saved mutable state (record or "none")
    resetCell,      \* 0 or cell that just reset
    resetWhileIn,   \* BOOLEAN: reset fired while player was inside
    resetBeforeDue, \* BOOLEAN: reset fired before lastLeft + Delay
    resetNeverCell, \* BOOLEAN: reset fired on a Never Resets zone
    didLoad,        \* BOOLEAN: last step was Load
    zoneUnlockSeen, \* BOOLEAN: a locked zone changed its level
    questWiped,     \* BOOLEAN: a protected actor was revived on reset
    safeWiped       \* BOOLEAN: a safe container was cleared on reset

vars == <<now, playerLv, atCell, visited, lastLeft, zoneLocked, zoneLv,
          actorAlive, corpseQuest, actorLv, contChanged, hasSave, snap,
          resetCell, resetWhileIn, resetBeforeDue, resetNeverCell,
          didLoad, zoneUnlockSeen, questWiped, safeWiped>>

ClearFlags ==
    /\ resetCell' = 0
    /\ resetWhileIn' = FALSE
    /\ resetBeforeDue' = FALSE
    /\ resetNeverCell' = FALSE
    /\ didLoad' = FALSE
    /\ zoneUnlockSeen' = FALSE
    /\ questWiped' = FALSE
    /\ safeWiped' = FALSE

ZoneEnterLv(z, lv) == IF lv >= ZoneMin[z] THEN lv ELSE ZoneMin[z]

CanResetActor(a) ==
    /\ ActorRespawns[a]
    /\ ~ActorQuestImportant[a]
    /\ (actorAlive[a] \/ ~corpseQuest[a])

WillResetActor(a) ==
    IF Bug = "keep quest corpse"
    THEN ActorRespawns[a]
    ELSE CanResetActor(a)

CanResetCont(k) == ContRespawns[k] /\ ~ContSafe[k]

WillResetCont(k) ==
    IF Bug = "keep safe container"
    THEN ContRespawns[k]
    ELSE CanResetCont(k)

DueForReset(c) ==
    /\ visited[c]
    /\ lastLeft[c] >= 0
    /\ (Bug = "never resets flag" \/ ~NeverResets[CellZone[c]])
    /\ (Bug = "delay check" \/ now >= lastLeft[c] + Delay)

DoReset(c, wasInside, newZoneLv) ==
    /\ resetCell' = c
    /\ resetWhileIn' = wasInside
    /\ resetBeforeDue' = (lastLeft[c] < 0 \/ now < lastLeft[c] + Delay)
    /\ resetNeverCell' = NeverResets[CellZone[c]]
    /\ didLoad' = FALSE
    /\ zoneUnlockSeen' = (zoneLocked[CellZone[c]] /\ newZoneLv[CellZone[c]] # zoneLv[CellZone[c]])
    /\ actorAlive' = [a \in Actors |->
         IF ActorCell[a] = c /\ WillResetActor(a) THEN TRUE ELSE actorAlive[a]]
    /\ actorLv' = [a \in Actors |->
         IF ActorCell[a] = c /\ WillResetActor(a) THEN newZoneLv[CellZone[c]] ELSE actorLv[a]]
    /\ corpseQuest' = [a \in Actors |->
         IF ActorCell[a] = c /\ WillResetActor(a) THEN FALSE ELSE corpseQuest[a]]
    /\ contChanged' = [k \in Conts |->
         IF ContCell[k] = c /\ WillResetCont(k) THEN FALSE ELSE contChanged[k]]
    /\ questWiped' = (\E a \in Actors : ActorCell[a] = c /\ WillResetActor(a) /\ ~CanResetActor(a))
    /\ safeWiped' = (\E k \in Conts : ContCell[k] = c /\ WillResetCont(k) /\ contChanged[k] /\ ~CanResetCont(k))

Init ==
    /\ now = 0
    /\ playerLv = 1
    /\ atCell = 0
    /\ visited = [c \in Cells |-> FALSE]
    /\ lastLeft = [c \in Cells |-> -1]
    /\ zoneLocked = [z \in Zones |-> FALSE]
    /\ zoneLv = [z \in Zones |-> 0]
    /\ actorAlive = [a \in Actors |-> TRUE]
    /\ corpseQuest = [a \in Actors |-> FALSE]
    /\ actorLv = [a \in Actors |-> 0]
    /\ contChanged = [k \in Conts |-> FALSE]
    /\ hasSave = FALSE
    /\ snap = "none"
    /\ resetCell = 0
    /\ resetWhileIn = FALSE
    /\ resetBeforeDue = FALSE
    /\ resetNeverCell = FALSE
    /\ didLoad = FALSE
    /\ zoneUnlockSeen = FALSE
    /\ questWiped = FALSE
    /\ safeWiped = FALSE

Tick ==
    /\ now < MaxT
    /\ now' = now + 1
    /\ IF Bug = "must be away" /\ atCell # 0 /\ visited[atCell]
       THEN /\ DoReset(atCell, TRUE, zoneLv)
            /\ UNCHANGED <<playerLv, atCell, visited, lastLeft, zoneLocked, zoneLv, hasSave, snap>>
       ELSE /\ ClearFlags
            /\ UNCHANGED <<playerLv, atCell, visited, lastLeft, zoneLocked, zoneLv,
                           actorAlive, corpseQuest, actorLv, contChanged, hasSave, snap>>

LevelUp ==
    /\ playerLv < MaxLv
    /\ playerLv' = playerLv + 1
    /\ ClearFlags
    /\ UNCHANGED <<now, atCell, visited, lastLeft, zoneLocked, zoneLv,
                   actorAlive, corpseQuest, actorLv, contChanged, hasSave, snap>>

EnterCell(c) ==
    /\ atCell = 0
    /\ LET z == CellZone[c]
           lockNow == ~zoneLocked[z]
           newZLv == IF lockNow \/ Bug = "zone locks level"
                     THEN [zoneLv EXCEPT ![z] = ZoneEnterLv(z, playerLv)]
                     ELSE zoneLv
           newZLock == [zoneLocked EXCEPT ![z] = TRUE]
       IN /\ atCell' = c
          /\ visited' = [visited EXCEPT ![c] = TRUE]
          /\ zoneLocked' = newZLock
          /\ zoneLv' = newZLv
          /\ IF DueForReset(c)
             THEN /\ DoReset(c, FALSE, newZLv)
                  /\ UNCHANGED <<now, playerLv, lastLeft, hasSave, snap>>
             ELSE /\ resetCell' = 0
                  /\ resetWhileIn' = FALSE
                  /\ resetBeforeDue' = FALSE
                  /\ resetNeverCell' = FALSE
                  /\ didLoad' = FALSE
                  /\ questWiped' = FALSE
                  /\ safeWiped' = FALSE
                  /\ zoneUnlockSeen' = (zoneLocked[z] /\ newZLv[z] # zoneLv[z])
                  /\ IF ~visited[c]
                     THEN /\ actorLv' = [a \in Actors |-> IF ActorCell[a] = c THEN newZLv[z] ELSE actorLv[a]]
                          /\ UNCHANGED <<now, playerLv, lastLeft, actorAlive, corpseQuest, contChanged, hasSave, snap>>
                     ELSE /\ UNCHANGED <<now, playerLv, lastLeft, actorAlive, corpseQuest, actorLv, contChanged, hasSave, snap>>

LeaveCell ==
    /\ atCell # 0
    /\ lastLeft' = [lastLeft EXCEPT ![atCell] = now]
    /\ atCell' = 0
    /\ ClearFlags
    /\ UNCHANGED <<now, playerLv, visited, zoneLocked, zoneLv,
                   actorAlive, corpseQuest, actorLv, contChanged, hasSave, snap>>

KillActor(a, withQuest) ==
    /\ atCell = ActorCell[a]
    /\ actorAlive[a]
    /\ actorAlive' = [actorAlive EXCEPT ![a] = FALSE]
    /\ corpseQuest' = [corpseQuest EXCEPT ![a] = withQuest]
    /\ ClearFlags
    /\ UNCHANGED <<now, playerLv, atCell, visited, lastLeft, zoneLocked, zoneLv,
                   actorLv, contChanged, hasSave, snap>>

LootQuest(a) ==
    /\ atCell = ActorCell[a]
    /\ ~actorAlive[a]
    /\ corpseQuest[a]
    /\ corpseQuest' = [corpseQuest EXCEPT ![a] = FALSE]
    /\ ClearFlags
    /\ UNCHANGED <<now, playerLv, atCell, visited, lastLeft, zoneLocked, zoneLv,
                   actorAlive, actorLv, contChanged, hasSave, snap>>

TouchCont(k) ==
    /\ atCell = ContCell[k]
    /\ ~contChanged[k]
    /\ contChanged' = [contChanged EXCEPT ![k] = TRUE]
    /\ ClearFlags
    /\ UNCHANGED <<now, playerLv, atCell, visited, lastLeft, zoneLocked, zoneLv,
                   actorAlive, corpseQuest, actorLv, hasSave, snap>>

Save ==
    /\ ~hasSave
    /\ hasSave' = TRUE
    /\ snap' = [now |-> now, playerLv |-> playerLv, atCell |-> atCell,
                visited |-> visited, lastLeft |-> lastLeft,
                zoneLocked |-> zoneLocked, zoneLv |-> zoneLv,
                actorAlive |-> actorAlive, corpseQuest |-> corpseQuest,
                actorLv |-> actorLv, contChanged |-> contChanged]
    /\ ClearFlags
    /\ UNCHANGED <<now, playerLv, atCell, visited, lastLeft, zoneLocked, zoneLv,
                   actorAlive, corpseQuest, actorLv, contChanged>>

Load ==
    /\ hasSave
    /\ now' = snap.now
    /\ playerLv' = snap.playerLv
    /\ atCell' = snap.atCell
    /\ visited' = snap.visited
    /\ lastLeft' = snap.lastLeft
    /\ zoneLocked' = snap.zoneLocked
    /\ zoneLv' = snap.zoneLv
    /\ actorAlive' = snap.actorAlive
    /\ corpseQuest' = snap.corpseQuest
    /\ actorLv' = snap.actorLv
    /\ contChanged' = snap.contChanged
    /\ ClearFlags
    /\ didLoad' = TRUE
    /\ UNCHANGED <<hasSave, snap>>

Next ==
    \/ Tick
    \/ LevelUp
    \/ \E c \in Cells : EnterCell(c)
    \/ LeaveCell
    \/ \E a \in Actors : KillActor(a, FALSE) \/ KillActor(a, TRUE) \/ LootQuest(a)
    \/ \E k \in Conts : TouchCont(k)
    \/ Save
    \/ Load

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ now \in 0..MaxT
    /\ playerLv \in 1..MaxLv
    /\ atCell \in 0..2
    /\ visited \in [Cells -> BOOLEAN]
    /\ lastLeft \in [Cells -> -1..MaxT]
    /\ zoneLocked \in [Zones -> BOOLEAN]
    /\ zoneLv \in [Zones -> 0..MaxLv]
    /\ actorAlive \in [Actors -> BOOLEAN]
    /\ corpseQuest \in [Actors -> BOOLEAN]
    /\ actorLv \in [Actors -> 0..MaxLv]
    /\ contChanged \in [Conts -> BOOLEAN]
    /\ hasSave \in BOOLEAN

ZoneLevelLocked == ~zoneUnlockSeen
NoResetWhilePresent == ~resetWhileIn
NeverResetsObeyed == ~resetNeverCell
SafeStoragePreserved == ~safeWiped
QuestProtected == ~questWiped
NoPrematureReset == ~resetBeforeDue
SaveLoadConsistent ==
    didLoad =>
        /\ now = snap.now
        /\ playerLv = snap.playerLv
        /\ atCell = snap.atCell
        /\ visited = snap.visited
        /\ lastLeft = snap.lastLeft
        /\ zoneLocked = snap.zoneLocked
        /\ zoneLv = snap.zoneLv
        /\ actorAlive = snap.actorAlive
        /\ corpseQuest = snap.corpseQuest
        /\ actorLv = snap.actorLv
        /\ contChanged = snap.contChanged

=============================================================================
