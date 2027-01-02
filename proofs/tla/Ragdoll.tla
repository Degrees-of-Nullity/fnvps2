------------------------------ MODULE Ragdoll ------------------------------
(* Corpse state machine and slot pools (runtime/play/people.cpp, laws 19.32   *)
(* and 19.35).                                                                *)
(*                                                                            *)
(* Models 3 corpses sharing RagSlots (2 in code), DataSlots (3 in code), and  *)
(* RestSlots (8 in code, 2 here to hit full-rest-cache paths). Directly       *)
(* covers the Commit 2 bug where unloading ground on a settled ragdoll called *)
(* finish_ragdoll_slot() and then overwrote REST with BLEND_D1 or D1.         *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Change   \* set of rules left out on purpose; {} for the real ones

Has(rule) == rule \in Change

Corpses == {1, 2, 3}
RagSlots == {1, 2}
DataSlots == {1, 2, 3}
RestSlots == {1, 2}
States == {"NONE", "FALLING", "REST", "BLEND_D1", "D1"}

VARIABLES
    st,         \* [Corpses -> States]
    slot,       \* [Corpses -> 0..2] (0 = none)
    dataSlot,   \* [Corpses -> 0..3] (0 = none)
    restSlot,   \* [Corpses -> 0..2] (0 = none)
    seen,       \* [Corpses -> BOOLEAN]
    settledGood,\* [Corpses -> BOOLEAN]
    gliding,    \* [Corpses -> BOOLEAN]
    ragUsed,    \* subset of RagSlots
    dataUsed,   \* subset of DataSlots
    restUsed    \* subset of RestSlots

vars == <<st, slot, dataSlot, restSlot, seen, settledGood, gliding, ragUsed, dataUsed, restUsed>>

Init ==
    /\ st = [c \in Corpses |-> "NONE"]
    /\ slot = [c \in Corpses |-> 0]
    /\ dataSlot = [c \in Corpses |-> 0]
    /\ restSlot = [c \in Corpses |-> 0]
    /\ seen = [c \in Corpses |-> FALSE]
    /\ settledGood = [c \in Corpses |-> FALSE]
    /\ gliding = [c \in Corpses |-> FALSE]
    /\ ragUsed = {}
    /\ dataUsed = {}
    /\ restUsed = {}

FreeOf(all, used) == all \ used

\* Die and allocate a ragdoll slot + data slot (requires both pools have room).
DieStartRagdoll(c) ==
    /\ st[c] = "NONE"
    /\ FreeOf(RagSlots, ragUsed) # {}
    /\ FreeOf(DataSlots, dataUsed) # {}
    /\ \E rs \in FreeOf(RagSlots, ragUsed) :
       \E ds \in FreeOf(DataSlots, dataUsed) :
       \E gl \in {TRUE, FALSE} :
        /\ st' = [st EXCEPT ![c] = "FALLING"]
        /\ slot' = [slot EXCEPT ![c] = rs]
        /\ dataSlot' = [dataSlot EXCEPT ![c] = ds]
        /\ restSlot' = [restSlot EXCEPT ![c] = 0]
        /\ settledGood' = [settledGood EXCEPT ![c] = FALSE]
        /\ gliding' = [gliding EXCEPT ![c] = gl]
        /\ ragUsed' = ragUsed \cup {rs}
        /\ dataUsed' = dataUsed \cup {ds}
        /\ UNCHANGED <<seen, restUsed>>

\* Die directly to D1 (no free slot, creature, or no ground).
DieToD1(c) ==
    /\ st[c] = "NONE"
    /\ st' = [st EXCEPT ![c] = "D1"]
    /\ UNCHANGED <<slot, dataSlot, restSlot, seen, settledGood, gliding, ragUsed, dataUsed, restUsed>>

ToggleSeen(c) ==
    /\ st[c] \in {"FALLING", "REST", "BLEND_D1"}
    /\ seen' = [seen EXCEPT ![c] = ~@]
    /\ UNCHANGED <<st, slot, dataSlot, restSlot, settledGood, gliding, ragUsed, dataUsed, restUsed>>

\* Ragdoll finishes settling on its last substep; finish_ragdoll_slot() is deferred to next picture.
StepSettleGood(c) ==
    /\ st[c] = "FALLING"
    /\ ~settledGood[c]
    /\ settledGood' = [settledGood EXCEPT ![c] = TRUE]
    /\ UNCHANGED <<st, slot, dataSlot, restSlot, seen, gliding, ragUsed, dataUsed, restUsed>>

\* Normal deferred finish_ragdoll_slot() on the next picture with loaded ground.
FinishGood(c) ==
    /\ st[c] = "FALLING"
    /\ settledGood[c]
    /\ LET rs == slot[c]
           ds == dataSlot[c]
           canCache == ~gliding[c] /\ FreeOf(RestSlots, restUsed) # {}
       IN /\ ragUsed' = ragUsed \ {rs}
          /\ slot' = [slot EXCEPT ![c] = 0]
          /\ st' = [st EXCEPT ![c] = "REST"]
          /\ settledGood' = [settledGood EXCEPT ![c] = FALSE]
          /\ IF canCache
             THEN \E k \in FreeOf(RestSlots, restUsed) :
                    /\ restSlot' = [restSlot EXCEPT ![c] = k]
                    /\ restUsed' = restUsed \cup {k}
                    /\ IF Has("keep data after cache")
                       THEN UNCHANGED <<dataSlot, dataUsed>>
                       ELSE /\ dataSlot' = [dataSlot EXCEPT ![c] = 0]
                            /\ dataUsed' = dataUsed \ {ds}
             ELSE UNCHANGED <<restSlot, restUsed, dataSlot, dataUsed>>
    /\ UNCHANGED <<seen, gliding>>

\* Abort due to !ragdoll_good(r): keep data_slot for BLEND_D1 if seen, else release for D1.
AbortBad(c) ==
    /\ st[c] = "FALLING"
    /\ LET rs == slot[c]
           ds == dataSlot[c]
       IN /\ ragUsed' = ragUsed \ {rs}
          /\ slot' = [slot EXCEPT ![c] = 0]
          /\ settledGood' = [settledGood EXCEPT ![c] = FALSE]
          /\ IF seen[c]
             THEN /\ st' = [st EXCEPT ![c] = "BLEND_D1"]
                  /\ UNCHANGED <<dataSlot, dataUsed>>
             ELSE /\ st' = [st EXCEPT ![c] = "D1"]
                  /\ IF Has("keep data on d1")
                     THEN UNCHANGED <<dataSlot, dataUsed>>
                     ELSE /\ dataSlot' = [dataSlot EXCEPT ![c] = 0]
                          /\ dataUsed' = dataUsed \ {ds}
    /\ UNCHANGED <<restSlot, restUsed, seen, gliding>>

\* Ground unloads (!g.room || w->waits) on a falling body (including one that just settled!).
GroundUnloaded(c) ==
    /\ st[c] = "FALLING"
    /\ LET rs == slot[c]
           ds == dataSlot[c]
       IN IF Has("unloaded calls finish") /\ settledGood[c] /\ ~gliding[c] /\ FreeOf(RestSlots, restUsed) # {}
          THEN \E k \in FreeOf(RestSlots, restUsed) :
                \* Reproduces the real Commit 2 bug: calls finish_ragdoll_slot() (allocs rest_slot, frees data_slot)
                \* then overwrites REST with BLEND_D1 or D1 without freeing rest_slot!
                /\ ragUsed' = ragUsed \ {rs}
                /\ slot' = [slot EXCEPT ![c] = 0]
                /\ restSlot' = [restSlot EXCEPT ![c] = k]
                /\ restUsed' = restUsed \cup {k}
                /\ dataSlot' = [dataSlot EXCEPT ![c] = 0]
                /\ dataUsed' = dataUsed \ {ds}
                /\ st' = [st EXCEPT ![c] = IF seen[c] THEN "BLEND_D1" ELSE "D1"]
                /\ settledGood' = [settledGood EXCEPT ![c] = FALSE]
          ELSE /\ ragUsed' = ragUsed \ {rs}
               /\ slot' = [slot EXCEPT ![c] = 0]
               /\ settledGood' = [settledGood EXCEPT ![c] = FALSE]
               /\ IF seen[c]
                  THEN /\ st' = [st EXCEPT ![c] = "BLEND_D1"]
                       /\ UNCHANGED <<dataSlot, dataUsed>>
                  ELSE /\ st' = [st EXCEPT ![c] = "D1"]
                       /\ IF Has("keep data on d1")
                          THEN UNCHANGED <<dataSlot, dataUsed>>
                          ELSE /\ dataSlot' = [dataSlot EXCEPT ![c] = 0]
                               /\ dataUsed' = dataUsed \ {ds}
               /\ UNCHANGED <<restSlot, restUsed>>
    /\ UNCHANGED <<seen, gliding>>

\* Cached resting pose later once gliding finishes and a RestSlot is free.
CacheRestLater(c) ==
    /\ st[c] = "REST"
    /\ restSlot[c] = 0
    /\ dataSlot[c] # 0
    /\ FreeOf(RestSlots, restUsed) # {}
    /\ \E k \in FreeOf(RestSlots, restUsed) :
        /\ restSlot' = [restSlot EXCEPT ![c] = k]
        /\ restUsed' = restUsed \cup {k}
        /\ gliding' = [gliding EXCEPT ![c] = FALSE]
        /\ IF Has("keep data after cache")
           THEN UNCHANGED <<dataSlot, dataUsed>>
           ELSE /\ dataSlot' = [dataSlot EXCEPT ![c] = 0]
                /\ dataUsed' = dataUsed \ {dataSlot[c]}
    /\ UNCHANGED <<st, slot, seen, settledGood, ragUsed>>

BlendDone(c) ==
    /\ st[c] = "BLEND_D1"
    /\ st' = [st EXCEPT ![c] = "D1"]
    /\ IF Has("keep data on d1")
       THEN UNCHANGED <<dataSlot, dataUsed>>
       ELSE /\ dataUsed' = dataUsed \ {dataSlot[c]}
            /\ dataSlot' = [dataSlot EXCEPT ![c] = 0]
    /\ UNCHANGED <<slot, restSlot, seen, settledGood, gliding, ragUsed, restUsed>>

EvictCorpse(c) ==
    /\ st[c] # "NONE"
    /\ st' = [st EXCEPT ![c] = "NONE"]
    /\ seen' = [seen EXCEPT ![c] = FALSE]
    /\ settledGood' = [settledGood EXCEPT ![c] = FALSE]
    /\ gliding' = [gliding EXCEPT ![c] = FALSE]
    /\ IF Has("skip release on evict")
       THEN UNCHANGED <<slot, dataSlot, restSlot, ragUsed, dataUsed, restUsed>>
       ELSE /\ ragUsed' = IF slot[c] # 0 THEN ragUsed \ {slot[c]} ELSE ragUsed
            /\ dataUsed' = IF dataSlot[c] # 0 THEN dataUsed \ {dataSlot[c]} ELSE dataUsed
            /\ restUsed' = IF restSlot[c] # 0 THEN restUsed \ {restSlot[c]} ELSE restUsed
            /\ slot' = [slot EXCEPT ![c] = 0]
            /\ dataSlot' = [dataSlot EXCEPT ![c] = 0]
            /\ restSlot' = [restSlot EXCEPT ![c] = 0]

SaveLoad ==
    /\ \E c \in Corpses : st[c] # "NONE"
    /\ st' = [c \in Corpses |-> IF st[c] = "NONE" THEN "NONE" ELSE "D1"]
    /\ slot' = [c \in Corpses |-> 0]
    /\ dataSlot' = [c \in Corpses |-> 0]
    /\ restSlot' = [c \in Corpses |-> 0]
    /\ settledGood' = [c \in Corpses |-> FALSE]
    /\ gliding' = [c \in Corpses |-> FALSE]
    /\ ragUsed' = {}
    /\ dataUsed' = {}
    /\ restUsed' = IF Has("keep rest on load") THEN restUsed ELSE {}
    /\ UNCHANGED seen

Next ==
    \/ \E c \in Corpses :
        \/ DieStartRagdoll(c)
        \/ DieToD1(c)
        \/ ToggleSeen(c)
        \/ StepSettleGood(c)
        \/ FinishGood(c)
        \/ AbortBad(c)
        \/ GroundUnloaded(c)
        \/ CacheRestLater(c)
        \/ BlendDone(c)
        \/ EvictCorpse(c)
    \/ SaveLoad

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ st \in [Corpses -> States]
    /\ slot \in [Corpses -> 0..2]
    /\ dataSlot \in [Corpses -> 0..3]
    /\ restSlot \in [Corpses -> 0..2]
    /\ seen \in [Corpses -> BOOLEAN]

\* ragUsed matches FALLING corpses 1-to-1.
SlotsBijection ==
    /\ ragUsed = {slot[c] : c \in {x \in Corpses : slot[x] # 0}}
    /\ \A c \in Corpses : (st[c] = "FALLING") <=> (slot[c] # 0)
    /\ \A a, b \in Corpses : a # b /\ slot[a] # 0 => slot[a] # slot[b]

\* dataUsed matches corpses holding a dataSlot 1-to-1.
DataBijection ==
    /\ dataUsed = {dataSlot[c] : c \in {x \in Corpses : dataSlot[x] # 0}}
    /\ \A a, b \in Corpses : a # b /\ dataSlot[a] # 0 => dataSlot[a] # dataSlot[b]

\* restUsed matches REST corpses holding a restSlot 1-to-1.
RestBijection ==
    /\ restUsed = {restSlot[c] : c \in {x \in Corpses : restSlot[x] # 0}}
    /\ \A c \in Corpses : restSlot[c] # 0 => st[c] = "REST"
    /\ \A a, b \in Corpses : a # b /\ restSlot[a] # 0 => restSlot[a] # restSlot[b]

\* BLEND_D1 always holds a valid dataSlot and no ragdoll/rest slot.
BlendHasData ==
    \A c \in Corpses : st[c] = "BLEND_D1" => dataSlot[c] # 0 /\ slot[c] = 0 /\ restSlot[c] = 0

\* REST always holds exactly one of restSlot or dataSlot (never both, never neither).
RestHasPose ==
    \A c \in Corpses : st[c] = "REST" => (restSlot[c] # 0) # (dataSlot[c] # 0)

\* NONE and D1 hold no slot in any pool.
D1HoldsNothing ==
    \A c \in Corpses : st[c] \in {"NONE", "D1"} => slot[c] = 0 /\ dataSlot[c] = 0 /\ restSlot[c] = 0

=============================================================================
