------------------------------ MODULE Keeper ------------------------------
(* Memory-card save, load, and format state machine (docs/invariants.md,     *)
(* chapter 12; runtime/play/keeper.cpp).                                      *)
(*                                                                            *)
(* Models one card-job lifecycle on a single card slot with two save places   *)
(* (1 and 2), card removal/swap (tracked by generation `gen`), player         *)
(* confirmation (`shows` / `agrees` / `agreed`), raw-card emptiness check     *)
(* before formatting, mid-write power cut/failure, and read-back verification *)
(* (`PROVES`).                                                                *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Change   \* set of rules left out on purpose; {} for the real ones

Has(rule) == rule \in Change

Slots == {1, 2}
CardKinds == {"none", "raw_empty", "raw_used", "formatted"}
SlotKinds == {"NOTHING", "BAD", "OTHER", "GOOD"}
Steps == {"REST", "LOOKS", "READS", "KNOWS", "READY", "STILL", "WRITES", "PROVES", "RAWS", "FORMATS", "DONE", "FAILED"}

VARIABLES
    step,
    job,         \* "NONE" | "SAVE" | "FORMAT"
    thenStep,    \* "WRITES" | "FORMATS" | "REST"
    cardKind,    \* CardKinds
    gen,         \* physical card generation (increments on swap)
    seenGen,     \* generation seen by the last LOOK
    disk,        \* [Slots -> [what: SlotKinds, serial: 0..3]]
    known,       \* [Slots -> [what: SlotKinds, serial: 0..3]]
    slotIdx,     \* next slot to read or target slot to write
    shows,       \* TRUE when the player must confirm before overwriting
    agrees,      \* TRUE after keeper_agree()
    agreed,      \* [slot: Slots, what: SlotKinds, serial: 0..3, gen: 0..2]
    rawChecked,  \* TRUE once RAWS proved the raw card holds nothing
    formats,     \* "NO" | "MAY" | "DONE"
    newSerial,   \* serial assigned to the save being written
    lastSerial,  \* last committed serial known by the keeper
    over,        \* card-swap retries (bounded by TRIES = 3)
    swaps,       \* physical swaps performed (bounded to keep graph small)
    writeOk,     \* whether the last WRITES completed intact on disk
    beforeBest,  \* newest GOOD slot on the active card when WRITES begins (0 if none)
    beforeGen    \* generation of the active card when WRITES begins

vars == <<step, job, thenStep, cardKind, gen, seenGen, disk, known, slotIdx,
          shows, agrees, agreed, rawChecked, formats, newSerial, lastSerial,
          over, swaps, writeOk, beforeBest, beforeGen>>

EmptySlot == [what |-> "NOTHING", serial |-> 0]
OtherSlot == [what |-> "OTHER", serial |-> 1]
GoodSlot(s) == [what |-> "GOOD", serial |-> s]

\* Newest GOOD slot in a 2-slot map (0 if none).
BestGood(d) ==
    LET g1 == d[1].what = "GOOD"
        g2 == d[2].what = "GOOD"
    IN IF g1 /\ g2 THEN IF d[2].serial > d[1].serial THEN 2 ELSE 1
       ELSE IF g1 THEN 1
       ELSE IF g2 THEN 2
       ELSE 0

\* Older / worse slot to replace (matches keeper.cpp chooses()).
Rank(w) ==
    IF w = "NOTHING" THEN 0
    ELSE IF w = "BAD" THEN 1
    ELSE IF w = "OTHER" THEN 2
    ELSE 3

PickTarget(d) ==
    LET best == BestGood(d)
    IN IF best # 0 THEN
           IF Has("overwrite newest") THEN best ELSE (3 - best)
       ELSE IF Rank(d[2].what) < Rank(d[1].what)
               \/ (d[2].what = d[1].what /\ d[2].serial < d[1].serial)
            THEN 2
            ELSE 1

Init ==
    /\ step = "REST"
    /\ job = "NONE"
    /\ thenStep = "REST"
    /\ cardKind \in {"formatted", "raw_empty", "raw_used"}
    /\ gen = 0
    /\ seenGen = 0
    /\ disk \in (IF cardKind = "formatted"
                 THEN { <<EmptySlot, EmptySlot>>,
                        <<GoodSlot(1), EmptySlot>>,
                        <<GoodSlot(1), GoodSlot(2)>>,
                        <<OtherSlot, GoodSlot(2)>> }
                 ELSE { <<EmptySlot, EmptySlot>> })
    /\ known = <<EmptySlot, EmptySlot>>
    /\ slotIdx = 1
    /\ shows \in {TRUE, FALSE}
    /\ agrees = FALSE
    /\ agreed = [slot |-> 1, what |-> "NOTHING", serial |-> 0, gen |-> 0]
    /\ rawChecked = FALSE
    /\ formats = "NO"
    /\ newSerial = 0
    /\ lastSerial = 1
    /\ over = 0
    /\ swaps = 0
    /\ writeOk = FALSE
    /\ beforeBest = 0
    /\ beforeGen = 0

StartSave ==
    /\ step = "REST"
    /\ job' = "SAVE"
    /\ step' = "LOOKS"
    /\ thenStep' = "REST"
    /\ known' = <<EmptySlot, EmptySlot>>
    /\ slotIdx' = 1
    /\ agrees' = FALSE
    /\ rawChecked' = FALSE
    /\ formats' = "NO"
    /\ over' = 0
    /\ writeOk' = FALSE
    /\ UNCHANGED <<cardKind, gen, seenGen, disk, shows, agreed, newSerial, lastSerial, swaps, beforeBest, beforeGen>>

\* Physical card swap at any point (bounded to 1 swap to keep state space tiny).
SwapCard ==
    /\ step \in {"READS", "KNOWS", "READY", "STILL", "RAWS"}
    /\ swaps < 1
    /\ \E ck \in CardKinds :
        \E nd \in (IF ck = "formatted"
                   THEN { <<EmptySlot, EmptySlot>>,
                          <<GoodSlot(2), GoodSlot(1)>>,
                          <<OtherSlot, EmptySlot>> }
                   ELSE { <<EmptySlot, EmptySlot>> }) :
        /\ (ck # cardKind \/ nd # disk)
        /\ cardKind' = ck
        /\ disk' = nd
        /\ gen' = gen + 1
        /\ swaps' = swaps + 1
        /\ UNCHANGED <<step, job, thenStep, seenGen, known, slotIdx, shows, agrees,
                       agreed, rawChecked, formats, newSerial, lastSerial, over,
                       writeOk, beforeBest, beforeGen>>

Look ==
    /\ step = "LOOKS"
    /\ seenGen' = gen
    /\ IF cardKind = "formatted"
       THEN /\ step' = "READS"
            /\ slotIdx' = 1
            /\ rawChecked' = FALSE
            /\ UNCHANGED <<thenStep, over>>
       ELSE IF cardKind \in {"raw_empty", "raw_used"} /\ job = "SAVE"
            THEN /\ step' = "RAWS"
                 /\ rawChecked' = FALSE
                 /\ UNCHANGED <<slotIdx, thenStep, over>>
            ELSE /\ step' = "FAILED"
                 /\ UNCHANGED <<slotIdx, thenStep, rawChecked, over>>
    /\ UNCHANGED <<job, cardKind, gen, disk, known, shows, agrees, agreed,
                   formats, newSerial, lastSerial, swaps, writeOk, beforeBest, beforeGen>>

ReadSlot ==
    /\ step = "READS"
    /\ IF cardKind # "formatted"
       THEN /\ step' = "FAILED"
            /\ UNCHANGED <<known, slotIdx>>
       ELSE /\ known' = [known EXCEPT ![slotIdx] = disk[slotIdx]]
            /\ IF slotIdx = 1
               THEN /\ slotIdx' = 2
                    /\ step' = "READS"
               ELSE /\ step' = "KNOWS"
                    /\ UNCHANGED slotIdx
    /\ UNCHANGED <<job, thenStep, cardKind, gen, seenGen, disk, shows, agrees, agreed,
                   rawChecked, formats, newSerial, lastSerial, over, swaps, writeOk, beforeBest, beforeGen>>

Knows ==
    /\ step = "KNOWS"
    /\ LET target == PickTarget(known)
           best == BestGood(known)
           maxSer == IF best # 0 /\ known[best].serial > lastSerial THEN known[best].serial ELSE lastSerial
           same == agrees /\ agreed.slot = target /\ agreed.what = known[target].what
                   /\ agreed.serial = known[target].serial /\ agreed.gen = seenGen
       IN /\ slotIdx' = target
          /\ newSerial' = IF maxSer < 3 THEN maxSer + 1 ELSE 3
          /\ IF shows /\ ~same /\ ~Has("skip seen check")
             THEN /\ agreed' = [slot |-> target, what |-> known[target].what,
                                serial |-> known[target].serial, gen |-> seenGen]
                  /\ step' = "READY"
                  /\ UNCHANGED thenStep
             ELSE /\ step' = IF Has("skip still check") THEN "WRITES" ELSE "STILL"
                  /\ thenStep' = "WRITES"
                  /\ UNCHANGED agreed
    /\ UNCHANGED <<job, cardKind, gen, seenGen, disk, known, shows, agrees, rawChecked,
                   formats, lastSerial, over, swaps, writeOk, beforeBest, beforeGen>>

PlayerAgree ==
    /\ step = "READY"
    /\ agrees' = TRUE
    /\ step' = "LOOKS"
    /\ known' = <<EmptySlot, EmptySlot>>
    /\ slotIdx' = 1
    /\ over' = 0
    /\ UNCHANGED <<job, thenStep, cardKind, gen, seenGen, disk, shows, agreed,
                   rawChecked, formats, newSerial, lastSerial, swaps, writeOk, beforeBest, beforeGen>>

ScanRaw ==
    /\ step = "RAWS"
    /\ IF cardKind = "raw_empty" \/ Has("skip raw check")
       THEN /\ rawChecked' = TRUE
            /\ IF formats = "DONE"
               THEN /\ step' = "FAILED"
                    /\ UNCHANGED thenStep
               ELSE /\ step' = IF Has("skip still check") THEN "FORMATS" ELSE "STILL"
                    /\ thenStep' = "FORMATS"
       ELSE /\ step' = "FAILED"
            /\ UNCHANGED <<rawChecked, thenStep>>
    /\ UNCHANGED <<job, cardKind, gen, seenGen, disk, known, slotIdx, shows, agrees,
                   agreed, formats, newSerial, lastSerial, over, swaps, writeOk, beforeBest, beforeGen>>

CheckStill ==
    /\ step = "STILL"
    /\ IF gen = seenGen
       THEN /\ step' = thenStep
            /\ IF thenStep = "WRITES"
               THEN /\ beforeBest' = BestGood(disk)
                    /\ beforeGen' = gen
               ELSE UNCHANGED <<beforeBest, beforeGen>>
            /\ UNCHANGED <<over, known, slotIdx>>
       ELSE IF over + 1 >= 3
            THEN /\ step' = "FAILED"
                 /\ over' = over + 1
                 /\ UNCHANGED <<known, slotIdx, beforeBest, beforeGen>>
            ELSE /\ step' = "LOOKS"
                 /\ over' = over + 1
                 /\ known' = <<EmptySlot, EmptySlot>>
                 /\ slotIdx' = 1
                 /\ UNCHANGED <<beforeBest, beforeGen>>
    /\ UNCHANGED <<job, thenStep, cardKind, gen, seenGen, disk, shows, agrees, agreed,
                   rawChecked, formats, newSerial, lastSerial, swaps, writeOk>>

FormatCard ==
    /\ step = "FORMATS"
    /\ cardKind' = "formatted"
    /\ disk' = <<EmptySlot, EmptySlot>>
    /\ formats' = "DONE"
    /\ step' = "LOOKS"
    /\ known' = <<EmptySlot, EmptySlot>>
    /\ slotIdx' = 1
    /\ rawChecked' = FALSE
    /\ UNCHANGED <<job, thenStep, gen, seenGen, shows, agrees, agreed, newSerial,
                   lastSerial, over, swaps, writeOk, beforeBest, beforeGen>>

WriteSave ==
    /\ step = "WRITES"
    /\ \E ok \in {TRUE, FALSE} :
        /\ IF cardKind = "formatted"
           THEN disk' = [disk EXCEPT ![slotIdx] = IF ok THEN GoodSlot(newSerial)
                                                        ELSE [what |-> "BAD", serial |-> 0]]
           ELSE disk' = disk
        /\ writeOk' = ok
        /\ step' = "PROVES"
    /\ UNCHANGED <<job, thenStep, cardKind, gen, seenGen, known, slotIdx, shows, agrees,
                   agreed, rawChecked, formats, newSerial, lastSerial, over, swaps, beforeBest, beforeGen>>

ProveSave ==
    /\ step = "PROVES"
    /\ IF cardKind = "formatted" /\ disk[slotIdx] = GoodSlot(newSerial)
       THEN /\ step' = "DONE"
            /\ lastSerial' = newSerial
       ELSE IF Has("accept bad prove") /\ writeOk = FALSE
            THEN /\ step' = "DONE"
                 /\ lastSerial' = newSerial
            ELSE /\ step' = "FAILED"
                 /\ UNCHANGED lastSerial
    /\ UNCHANGED <<job, thenStep, cardKind, gen, seenGen, disk, known, slotIdx, shows,
                   agrees, agreed, rawChecked, formats, newSerial, over, swaps, writeOk, beforeBest, beforeGen>>

StutterDone ==
    /\ step \in {"DONE", "FAILED"}
    /\ UNCHANGED vars

Next ==
    \/ StartSave
    \/ SwapCard
    \/ Look
    \/ ReadSlot
    \/ Knows
    \/ PlayerAgree
    \/ ScanRaw
    \/ CheckStill
    \/ FormatCard
    \/ WriteSave
    \/ ProveSave
    \/ StutterDone

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ step \in Steps
    /\ cardKind \in CardKinds
    /\ slotIdx \in Slots
    /\ gen \in 0..2
    /\ seenGen \in 0..2
    /\ over \in 0..3
    /\ swaps \in 0..1

\* Law 12.5/12.6: writing to a formatted card never targets its newest GOOD slot.
NeverOverwritesNewestGood ==
    step = "WRITES" /\ cardKind = "formatted" /\ BestGood(disk) # 0 /\ gen = seenGen
        => slotIdx # BestGood(disk)

\* Law 12.5: after a failed write on the same card generation, the previously newest GOOD save is still intact.
CrashLeavesGoodSave ==
    step = "PROVES" /\ ~writeOk /\ gen = beforeGen /\ beforeBest # 0
        => disk[beforeBest].what = "GOOD"

\* Law 12.20/12.21: formatting never touches a card with anything on it.
NeverFormatsNonEmpty ==
    step = "FORMATS" => cardKind = "raw_empty"

\* Law 12.30/12.31: when confirmation is enabled, WRITES only replaces the exact shown slot on the same card.
OnlyReplacesShown ==
    step = "WRITES" /\ shows
        => /\ agrees
           /\ gen = agreed.gen
           /\ slotIdx = agreed.slot
           /\ disk[slotIdx].what = agreed.what
           /\ disk[slotIdx].serial = agreed.serial

\* Read-back verification never reports DONE unless the written save is intact on disk.
ProvedMatchesWritten ==
    step = "DONE" => cardKind = "formatted" /\ disk[slotIdx] = GoodSlot(newSerial) /\ writeOk

=============================================================================
