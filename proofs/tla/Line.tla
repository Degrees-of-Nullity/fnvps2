------------------------------- MODULE Line --------------------------------
(* A sentence and its recording (docs/invariants.md, 39).                       *)
(* The story counts the own time of a sentence. Its voice comes from the disc, *)
(* which is late, holds, fails or never answers. The player may skip; the      *)
(* speaker may be gone or dead; somebody else may have to speak.               *)
(* A sentence is over when its own time is over and the console says that      *)
(* nothing of its recording is to come; and never later than `Most` ticks      *)
(* after its own time. What is heard, shown and done at its end hangs on that. *)
(* Time is in ticks, one for each picture.                                     *)
(* The code: `talk_goes_on` and `speech_goes_on` in runtime/story/talk.cpp,    *)
(* which end a talk at once whose speaker cannot be seen; what the console     *)
(* says is `stream_left` in runtime/core/stream.cpp.                            *)
EXTENDS Naturals

CONSTANTS
    Len,     \* ticks of a sentence's own time; its recording is as long
    Most,    \* ticks a sentence may wait for its recording after its own time
    Lines,   \* sentences, one after the other
    Change   \* rules left out on purpose; {} for the real ones

Has(rule) == rule \in Change
Min(a, b) == IF a < b THEN a ELSE b

VARIABLES
    saying,               \* 0: none; else which sentence
    next,                 \* which is to be said next
    left,                 \* ticks of its own time
    waited,               \* ticks it has waited for its recording since its own time was over
    age,                  \* ticks since it began; for the laws alone
    voice,                \* "none"; "coming": asked for, the disc has not brought it; "playing"
    to_come,              \* what the console says: ticks of the recording still to be heard
    skipped, gone, other  \* the player skipped it; its speaker is gone or dead; somebody else has to speak

vars == <<saying, next, left, waited, age, voice, to_come, skipped, gone, other>>

Init ==
    /\ saying = 0 /\ next = 1 /\ left = Len /\ waited = 0 /\ age = 0
    /\ voice = "none" /\ to_come = 0
    /\ skipped = FALSE /\ gone = FALSE /\ other = FALSE

\* Its recording is still to be heard and it may wait for it. With that rule left out it ends with its own time, as before.
Waits == ~Has("the story waits for the recording") /\ to_come > 0 /\ ~gone /\ ~other
Limit == ~Has("nobody waits past the limit") /\ waited >= Most
\* This picture is its last: the player skipped it, or its time is over, after its recording or after the limit.
Over == saying # 0 /\ (skipped \/ (left <= 1 /\ (~Waits \/ Limit)))
Begins == next <= Lines

(* One picture. The story looks at what the console said before it. Where one sentence ends, the next begins. *)
Tick ==
    /\ IF Over \/ (saying = 0 /\ Begins)
       THEN /\ IF Begins
              THEN /\ saying' = next /\ next' = next + 1
                   /\ left' = Len /\ waited' = 0 /\ age' = 0
                   /\ skipped' = FALSE /\ gone' = FALSE /\ other' = FALSE
                   /\ voice' = "coming" /\ to_come' = Len    \* the story asks for its recording
              ELSE /\ saying' = 0 /\ voice' = "none" /\ to_come' = 0
                   /\ UNCHANGED <<next, left, waited, age, skipped, gone, other>>
       ELSE /\ saying # 0
            /\ age' = Min(age + 1, Len + Most + 1)      \* stands still there: with the limit left out the model stays small
            /\ IF left > 1
               THEN /\ left' = left - 1 /\ waited' = waited
               ELSE /\ left' = 0 /\ waited' = Min(waited + 1, Most + 1)  \* its own time stands still while it waits
            /\ UNCHANGED <<saying, next, voice, to_come, skipped, gone, other>>

(* --- the world, any number of times between two pictures --- *)
Skip ==        \* CROSS
    /\ saying # 0 /\ ~skipped
    /\ skipped' = TRUE
    /\ UNCHANGED <<saying, next, left, waited, age, voice, to_come, gone, other>>

Leaves ==      \* the speaker is gone, or dead
    /\ saying # 0 /\ ~gone
    /\ gone' = TRUE
    /\ UNCHANGED <<saying, next, left, waited, age, voice, to_come, skipped, other>>

SomeoneElse == \* another line takes the voice
    /\ saying # 0 /\ ~other
    /\ other' = TRUE
    /\ UNCHANGED <<saying, next, left, waited, age, voice, to_come, skipped, gone>>

(* --- the disc; nothing makes it answer, and it may stop at any time --- *)
Brings ==
    /\ voice = "coming"
    /\ voice' = "playing"
    /\ UNCHANGED <<saying, next, left, waited, age, to_come, skipped, gone, other>>

Plays ==
    /\ voice = "playing" /\ to_come > 0
    /\ to_come' = to_come - 1
    /\ voice' = IF to_come' = 0 THEN "none" ELSE "playing"
    /\ UNCHANGED <<saying, next, left, waited, age, skipped, gone, other>>

Fails ==        \* it could not be read, or was given up: nothing is to be heard
    /\ voice # "none"
    /\ voice' = "none" /\ to_come' = 0
    /\ UNCHANGED <<saying, next, left, waited, age, skipped, gone, other>>

Next == Tick \/ Skip \/ Leaves \/ SomeoneElse \/ Brings \/ Plays \/ Fails

\* Time goes on; nothing else has to.
Spec == Init /\ [][Next]_vars /\ WF_vars(Tick)

-----------------------------------------------------------------------------
TypeOK ==
    /\ saying \in 0..Lines /\ next \in 1..Lines + 1
    /\ left \in 0..Len
    /\ waited \in 0..Most + 1 /\ age \in 0..Len + Most + 1
    /\ voice \in {"none", "coming", "playing"} /\ to_come \in 0..Len
    /\ skipped \in BOOLEAN /\ gone \in BOOLEAN /\ other \in BOOLEAN

\* L-1. A sentence is not over, and its voice is not cut, while its recording is still to be heard,
\* unless the player skipped it, the speaker is gone or dead, somebody else has to speak, or the limit is over.
NotCut ==
    [][saying # 0 /\ saying' # saying => to_come = 0 \/ skipped \/ gone \/ other \/ waited >= Most]_vars

\* L-2. Never more than `Most` ticks after its own time, whatever the disc does.
NotLong == saying # 0 => age <= Len + Most

\* L-3. It waits only while the console says that something of its recording is to come: never for nothing.
WaitsOnlyForTheVoice ==
    [][waited' > waited => to_come > 0]_vars

\* L-4. Every sentence ends.
EverySentenceEnds == \A n \in 1..Lines : (saying = n) ~> (saying # n)
=============================================================================
