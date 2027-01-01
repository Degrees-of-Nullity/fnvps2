-------------------------------- MODULE Film --------------------------------
(* Opening film playback before the first room (laws 24.12-24.14). *)
(* The disc fills ring slots, the decoder empties them in order, a player may     *)
(* skip with two presses at any moment (hint 3 s, then CROSS/START), and once     *)
(* draining completes the region is returned for the first room.                  *)
(* Gain (LeaveEarly, V-FILM #1): models early caller exit (bad stream, alloc/IPU  *)
(* fail); without transitioning "playing" -> "draining", NoStandstill fails.      *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Slots,   \* number of ring buffer slots (e.g. 2 or 3)
    Chunks,  \* total chunks in the film (e.g. 3)
    Change   \* set of intentional faults to test that TLC catches them

Out(rule) == rule \in Change
SlotIds == 1..Slots

VARIABLES
    mem,         \* "film" or "room"
    state,       \* "playing", "draining", or "done"
    slot,        \* [SlotIds -> {"free", "queued", "reading", "full", "decoding"}]
    slotChunk,   \* [SlotIds -> 0..Chunks]
    nextRead,    \* 1..(Chunks + 1)
    nextDec,     \* 1..(Chunks + 1)
    drive,       \* 0 or slot id currently being DMA'd
    hint,        \* BOOLEAN: skip hint is visible for 3 s
    skipped,     \* BOOLEAN: player ended the film with the second press
    skipAllowed, \* BOOLEAN: whether skip happened while hint was shown
    readFailed,  \* BOOLEAN: a fatal disc read error ended playback gracefully
    leftEarly    \* BOOLEAN: caller left playback early (bad stream, alloc/IPU fail)

vars == <<mem, state, slot, slotChunk, nextRead, nextDec, drive, hint, skipped, skipAllowed, readFailed, leftEarly>>

Init ==
    /\ mem = "film"
    /\ state = "playing"
    /\ slot = [s \in SlotIds |-> "free"]
    /\ slotChunk = [s \in SlotIds |-> 0]
    /\ nextRead = 1
    /\ nextDec = 1
    /\ drive = 0
    /\ hint = FALSE
    /\ skipped = FALSE
    /\ skipAllowed = TRUE
    /\ readFailed = FALSE
    /\ leftEarly = FALSE

TypeOK ==
    /\ mem \in {"film", "room"}
    /\ state \in {"playing", "draining", "done"}
    /\ slot \in [SlotIds -> {"free", "queued", "reading", "full", "decoding"}]
    /\ slotChunk \in [SlotIds -> 0..Chunks]
    /\ nextRead \in 1..(Chunks + 1)
    /\ nextDec \in 1..(Chunks + 1)
    /\ drive \in 0..Slots
    /\ hint \in BOOLEAN
    /\ skipped \in BOOLEAN
    /\ skipAllowed \in BOOLEAN
    /\ readFailed \in BOOLEAN
    /\ leftEarly \in BOOLEAN

\* Ask the disc for the next chunk (Reads keeps at most one READ_FILE request at a time).
AskRead(s) ==
    /\ state = "playing"
    /\ ~leftEarly
    /\ nextRead <= Chunks
    /\ slot[s] = "free"
    /\ \A t \in SlotIds : slot[t] \notin {"queued", "reading"}
    /\ slot' = [slot EXCEPT ![s] = "queued"]
    /\ slotChunk' = [slotChunk EXCEPT ![s] = nextRead]
    /\ nextRead' = nextRead + 1
    /\ UNCHANGED <<mem, state, nextDec, drive, hint, skipped, skipAllowed, readFailed, leftEarly>>

\* Drive accepts the queued request and starts DMA into slot s.
DriveStart(s) ==
    /\ drive = 0
    /\ slot[s] = "queued"
    /\ (state = "playing" \/ ~Out("draining ignores queued"))
    /\ slot' = [slot EXCEPT ![s] = "reading"]
    /\ drive' = s
    /\ UNCHANGED <<mem, state, slotChunk, nextRead, nextDec, hint, skipped, skipAllowed, readFailed, leftEarly>>

\* In-flight DMA completes. If draining, discard it and free the slot; else mark full.
DriveComplete ==
    /\ drive # 0
    /\ slot' = [slot EXCEPT ![drive] = IF state = "playing" THEN "full" ELSE "free"]
    /\ slotChunk' = IF state = "playing" THEN slotChunk ELSE [slotChunk EXCEPT ![drive] = 0]
    /\ drive' = 0
    /\ UNCHANGED <<mem, state, nextRead, nextDec, hint, skipped, skipAllowed, readFailed, leftEarly>>

\* In-flight DMA fails permanently after retries: game still starts (law 24.12).
DriveFail ==
    /\ drive # 0
    /\ drive' = 0
    /\ slot' = [slot EXCEPT ![drive] = "free"]
    /\ slotChunk' = [slotChunk EXCEPT ![drive] = 0]
    /\ IF Out("fail keeps playing")
       THEN UNCHANGED <<state, readFailed>>
       ELSE /\ state' = "draining"
            /\ readFailed' = TRUE
    /\ UNCHANGED <<mem, nextRead, nextDec, hint, skipped, skipAllowed, leftEarly>>

\* Caller leaves playback early (early sequence end, bad slice, alloc/IPU fail).
\* Must enter "draining" via film_leave() before waiting for film_memory_free().
LeaveEarly ==
    /\ state = "playing"
    /\ ~leftEarly
    /\ leftEarly' = TRUE
    /\ IF Out("leaves without draining")
       THEN UNCHANGED state
       ELSE state' = "draining"
    /\ UNCHANGED <<mem, slot, slotChunk, nextRead, nextDec, drive, hint, skipped, skipAllowed, readFailed>>

\* Decoder begins consuming the next chunk in order.
DecodeStart(s) ==
    /\ state = "playing"
    /\ ~leftEarly
    /\ slot[s] = "full"
    /\ slotChunk[s] = nextDec
    /\ \A t \in SlotIds : slot[t] # "decoding"
    /\ slot' = [slot EXCEPT ![s] = "decoding"]
    /\ UNCHANGED <<mem, state, slotChunk, nextRead, nextDec, drive, hint, skipped, skipAllowed, readFailed, leftEarly>>

\* Decoder finishes a chunk. After the last chunk, drain and return memory.
DecodeEnd(s) ==
    /\ slot[s] = "decoding"
    /\ ~Out("decode never ends")
    /\ slot' = [slot EXCEPT ![s] = "free"]
    /\ slotChunk' = [slotChunk EXCEPT ![s] = 0]
    /\ nextDec' = nextDec + 1
    /\ state' = IF state = "playing" /\ nextDec + 1 > Chunks THEN "draining" ELSE state
    /\ UNCHANGED <<mem, nextRead, drive, hint, skipped, skipAllowed, readFailed, leftEarly>>

\* Cancel an unstarted queued read while draining (reads_drop returning true).
DropQueued(s) ==
    /\ state = "draining"
    /\ slot[s] = "queued"
    /\ ~Out("draining ignores queued")
    /\ slot' = [slot EXCEPT ![s] = "free"]
    /\ slotChunk' = [slotChunk EXCEPT ![s] = 0]
    /\ UNCHANGED <<mem, state, nextRead, nextDec, drive, hint, skipped, skipAllowed, readFailed, leftEarly>>

\* Discard any decoded-ready unread chunks while draining.
DiscardFull(s) ==
    /\ state = "draining"
    /\ slot[s] = "full"
    /\ slot' = [slot EXCEPT ![s] = "free"]
    /\ slotChunk' = [slotChunk EXCEPT ![s] = 0]
    /\ UNCHANGED <<mem, state, nextRead, nextDec, drive, hint, skipped, skipAllowed, readFailed, leftEarly>>

\* Law 24.13: first press shows the hint for 3 s without ending the film.
PressFirst ==
    /\ state = "playing"
    /\ ~leftEarly
    /\ ~hint
    /\ hint' = TRUE
    /\ UNCHANGED <<mem, state, slot, slotChunk, nextRead, nextDec, drive, skipped, skipAllowed, readFailed, leftEarly>>

HintExpire ==
    /\ hint
    /\ hint' = FALSE
    /\ UNCHANGED <<mem, state, slot, slotChunk, nextRead, nextDec, drive, skipped, skipAllowed, readFailed, leftEarly>>

\* Law 24.13: second press (CROSS or START) while the hint is visible skips the film.
PressConfirm ==
    /\ state = "playing"
    /\ ~leftEarly
    /\ (hint \/ Out("skip on first press"))
    /\ skipped' = TRUE
    /\ skipAllowed' = hint
    /\ state' = "draining"
    /\ UNCHANGED <<mem, slot, slotChunk, nextRead, nextDec, drive, hint, readFailed, leftEarly>>

\* Return region memory to the first room once no read or decode uses it.
GiveBackMemory ==
    /\ state = "draining"
    /\ (drive = 0 \/ Out("free while reading"))
    /\ (\A s \in SlotIds : slot[s] # "queued" \/ Out("free while queued"))
    /\ \A s \in SlotIds : slot[s] # "decoding"
    /\ state' = "done"
    /\ mem' = "room"
    /\ UNCHANGED <<slot, slotChunk, nextRead, nextDec, drive, hint, skipped, skipAllowed, readFailed, leftEarly>>

Done ==
    /\ state = "done"
    /\ UNCHANGED vars

Next ==
    \/ \E s \in SlotIds : AskRead(s) \/ DriveStart(s) \/ DecodeStart(s) \/ DecodeEnd(s) \/ DropQueued(s) \/ DiscardFull(s)
    \/ DriveComplete \/ DriveFail \/ LeaveEarly
    \/ PressFirst \/ HintExpire \/ PressConfirm
    \/ GiveBackMemory
    \/ Done

\* Progress fairness: drive, decoder, draining, and memory return proceed.
\* Player presses are optional (film must terminate even with zero input).
Fair ==
    /\ \A s \in SlotIds : WF_vars(AskRead(s))
    /\ \A s \in SlotIds : WF_vars(DriveStart(s))
    /\ WF_vars(DriveComplete)
    /\ \A s \in SlotIds : WF_vars(DecodeStart(s))
    /\ \A s \in SlotIds : WF_vars(DecodeEnd(s))
    /\ \A s \in SlotIds : WF_vars(DropQueued(s))
    /\ \A s \in SlotIds : WF_vars(DiscardFull(s))
    /\ WF_vars(GiveBackMemory)

Spec == Init /\ [][Next]_vars /\ Fair

\* --- Safety invariants ---
NoWriteToFreed ==
    mem = "room" => (drive = 0 /\ \A s \in SlotIds : slot[s] \notin {"queued", "reading", "decoding"})

AtMostOneOnQueue ==
    Cardinality({s \in SlotIds : slot[s] \in {"queued", "reading"}}) <= 1

DriveMatchesSlot ==
    drive # 0 => slot[drive] = "reading"

NoDecoderOutOfOrder ==
    \A s \in SlotIds : slot[s] = "decoding" => slotChunk[s] = nextDec

TwoPressSkip ==
    skipped => skipAllowed

CleanExit ==
    state = "done" => (skipped \/ readFailed \/ leftEarly \/ nextDec > Chunks)

\* --- Liveness properties ---
NoStandstill == <>(state = "done" /\ mem = "room")

QueueAlwaysDrained ==
    \A s \in SlotIds : [](slot[s] = "queued" => <>(slot[s] # "queued"))
=============================================================================
