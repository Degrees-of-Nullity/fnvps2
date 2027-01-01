------------------------------ MODULE DayFade ------------------------------
(* Rest/wait fade state machine for outdoor day and night (law 34.3).        *)
(* Models one dark moment when HOUR jumps by more than 0.25 h, and guarantees *)
(* that disabling day/night, entering an interior, or traveling never leaves  *)
(* the screen stuck dark, and that every fade finishes in finite ticks.       *)
EXTENDS Naturals

CONSTANTS
    HalfSteps,  \* ticks from clear to dark peak (e.g. 2)
    Change      \* intentional faults caught by TLC

Out(rule) == rule \in Change

VARIABLES
    active,     \* BOOLEAN: enabled /\ outdoors /\ ~travels
    phase,      \* "idle", "dark", "bright"
    timer,      \* 0..(2 * HalfSteps)
    swapped,    \* BOOLEAN: shown hour updated to target at dark peak
    jumpPending \* BOOLEAN: a jump happened while idle/dark

vars == <<active, phase, timer, swapped, jumpPending>>

Init ==
    /\ active = TRUE
    /\ phase = "idle"
    /\ timer = 0
    /\ swapped = TRUE
    /\ jumpPending = FALSE

TypeOK ==
    /\ active \in BOOLEAN
    /\ phase \in {"idle", "dark", "bright"}
    /\ timer \in 0..(2 * HalfSteps)
    /\ swapped \in BOOLEAN
    /\ jumpPending \in BOOLEAN

\* Disabling day/night, going indoors, or starting a room load clears any fade.
TurnOff ==
    /\ active
    /\ active' = FALSE
    /\ IF Out("off keeps dark")
       THEN UNCHANGED <<phase, timer, swapped, jumpPending>>
       ELSE /\ phase' = "idle"
            /\ timer' = 0
            /\ swapped' = TRUE
            /\ jumpPending' = FALSE

TurnOn ==
    /\ ~active
    /\ active' = TRUE
    /\ phase' = "idle"
    /\ timer' = 0
    /\ swapped' = TRUE
    /\ jumpPending' = FALSE

\* Large HOUR jump (rest/wait or script SetGameHour).
HourJump ==
    /\ active
    /\ IF phase = "idle"
       THEN /\ phase' = "dark"
            /\ timer' = 0
            /\ swapped' = FALSE
            /\ jumpPending' = TRUE
       ELSE IF phase = "dark"
            THEN /\ jumpPending' = TRUE
                 /\ UNCHANGED <<phase, timer, swapped>>
            ELSE /\ swapped' = TRUE
                 /\ UNCHANGED <<phase, timer, jumpPending>>
    /\ UNCHANGED active

\* One frame advances the fade timer. At HalfSteps the hour snaps to target.
Tick ==
    /\ active
    /\ phase # "idle"
    /\ ~Out("tick stalls")
    /\ IF phase = "dark"
       THEN IF timer + 1 >= HalfSteps
            THEN /\ timer' = HalfSteps
                 /\ phase' = "bright"
                 /\ swapped' = IF Out("miss swap") THEN swapped ELSE TRUE
                 /\ jumpPending' = FALSE
            ELSE /\ timer' = timer + 1
                 /\ UNCHANGED <<phase, swapped, jumpPending>>
       ELSE IF timer + 1 >= 2 * HalfSteps
            THEN /\ timer' = 0
                 /\ phase' = "idle"
                 /\ UNCHANGED <<swapped, jumpPending>>
            ELSE /\ timer' = timer + 1
                 /\ UNCHANGED <<phase, swapped, jumpPending>>
    /\ UNCHANGED active

Done ==
    /\ UNCHANGED vars

Next ==
    \/ TurnOff \/ TurnOn \/ HourJump \/ Tick \/ Done

\* Only Tick is fair: a fade must clear even without further input or jumps.
Spec == Init /\ [][Next]_vars /\ WF_vars(Tick)

\* --- Safety invariants ---
NeverDarkWhenOff ==
    ~active => (phase = "idle" /\ timer = 0)

SwapBeforeClear ==
    phase = "bright" => swapped

SwapWhenIdle ==
    phase = "idle" => swapped

\* --- Liveness property ---
FadeEnds ==
    [](phase # "idle" => <>(phase = "idle"))
=============================================================================
