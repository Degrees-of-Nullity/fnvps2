------------------------------ MODULE Weather ------------------------------
(* Weather fading, region borders, story orders, doors, and save/load      *)
(* (docs/invariants.md, chapter 64, law 64.7). No place names appear here.   *)
(* Under weak fairness on AdvanceFade and finitely many input disruptions    *)
(* (ops <= MaxOps), every fade always arrives at its target weather.         *)
(* Interrupting a fade back to prev reverses fade (1 - fade); interrupting   *)
(* to a third sky snapshots the mixed state (mixed = TRUE) so nothing jumps. *)
EXTENDS Naturals

CONSTANTS
    Change  \* set of rules left out; {} for the real ones

Has(rule) == rule \in Change
FadeSteps == 2
MaxOps == 4
Weathers == {1, 2, 3}
Regions == {1, 2}
Worlds == {1, 2}

\* Region 1 picks weather 1, region 2 picks weather 2; world 2 picks weather 3.
ListPick(w, r) == IF w = 2 THEN 3 ELSE r

VARIABLES
    world,          \* current worldspace (1..2)
    region,         \* sampled region in current worldspace (1..2)
    current,        \* target/active weather (1..3)
    prev,           \* outgoing weather during fade (0 when settled)
    fade,           \* 0..FadeSteps (FadeSteps when settled)
    mixed,          \* TRUE if outgoing state is a blended snapshot (third sky)
    held,           \* TRUE if script override holds weather
    script_active,  \* TRUE if current weather came from a script order
    saved,          \* <<>> or snapshot record
    ops,            \* 0..MaxOps input disruptions taken
    walk_snapped,   \* fault latch for WalkBorder snapping instead of fading
    door_lost_held, \* fault latch for Door dropping a held override
    load_mismatch,  \* fault latch for Load corrupting saved state
    bad_release,    \* fault latch for ReleaseOverride mutating unheld state
    mid_jump        \* fault latch for reversing/third-sky jumping mid-fade

vars == <<world, region, current, prev, fade, mixed, held, script_active, saved,
          ops, walk_snapped, door_lost_held, load_mismatch, bad_release, mid_jump>>

Init ==
    /\ world = 1
    /\ region = 1
    /\ current = 1
    /\ prev = 0
    /\ fade = FadeSteps
    /\ mixed = FALSE
    /\ held = FALSE
    /\ script_active = FALSE
    /\ saved = <<>>
    /\ ops = 0
    /\ walk_snapped = FALSE
    /\ door_lost_held = FALSE
    /\ load_mismatch = FALSE
    /\ bad_release = FALSE
    /\ mid_jump = FALSE

\* Helper: smooth fade transition from current state to target w.
StartFade(w) ==
    IF w = current /\ prev = 0 /\ ~mixed THEN
        UNCHANGED <<current, prev, fade, mixed, mid_jump>>
    ELSE IF (prev # 0 \/ mixed) /\ w = current THEN
        UNCHANGED <<current, prev, fade, mixed, mid_jump>>
    ELSE IF ~mixed /\ prev # 0 /\ w = prev THEN
        \* Reversing back to outgoing weather: flip fade = 1 - fade.
        IF Has("fade reversal and third-sky smooth") THEN
            /\ prev' = current
            /\ current' = w
            /\ fade' = 0
            /\ UNCHANGED mixed
            /\ mid_jump' = (mid_jump \/ (fade > 0 /\ fade < FadeSteps))
        ELSE
            LET nf == FadeSteps - fade IN
            IF nf >= FadeSteps THEN
                /\ current' = w
                /\ prev' = 0
                /\ fade' = FadeSteps
                /\ mixed' = FALSE
                /\ UNCHANGED mid_jump
            ELSE
                /\ prev' = current
                /\ current' = w
                /\ fade' = nf
                /\ UNCHANGED <<mixed, mid_jump>>
    ELSE IF (prev # 0 \/ mixed) /\ fade > 0 /\ fade < FadeSteps THEN
        \* Third sky mid-fade: snapshot currently shown mixed values.
        IF Has("fade reversal and third-sky smooth") THEN
            /\ prev' = current
            /\ current' = w
            /\ fade' = 0
            /\ UNCHANGED mixed
            /\ mid_jump' = TRUE
        ELSE
            /\ prev' = current
            /\ current' = w
            /\ fade' = 0
            /\ mixed' = TRUE
            /\ UNCHANGED mid_jump
    ELSE IF prev # 0 /\ fade = 0 THEN
        IF ~mixed /\ w = prev THEN
            /\ current' = w
            /\ prev' = 0
            /\ fade' = FadeSteps
            /\ mixed' = FALSE
            /\ UNCHANGED mid_jump
        ELSE
            /\ current' = w
            /\ UNCHANGED <<prev, fade, mixed, mid_jump>>
    ELSE
        /\ prev' = current
        /\ current' = w
        /\ fade' = 0
        /\ mixed' = FALSE
        /\ UNCHANGED mid_jump

AdvanceFade ==
    /\ prev # 0
    /\ ~Has("fade advances")
    /\ IF fade + 1 >= FadeSteps THEN
          /\ fade' = FadeSteps
          /\ prev' = IF Has("fade clears prev") THEN prev ELSE 0
          /\ mixed' = IF Has("fade clears prev") THEN mixed ELSE FALSE
       ELSE
          /\ fade' = fade + 1
          /\ UNCHANGED <<prev, mixed>>
    /\ UNCHANGED <<world, region, current, held, script_active, saved, ops,
                   walk_snapped, door_lost_held, load_mismatch, bad_release, mid_jump>>

WalkBorder(r) ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ world = 1
    /\ r # region
    /\ region' = r
    /\ IF held THEN
          UNCHANGED <<current, prev, fade, mixed, script_active, walk_snapped, mid_jump>>
       ELSE
          LET nextW == ListPick(world, r) IN
          IF nextW = current /\ prev = 0 /\ ~mixed THEN
              UNCHANGED <<current, prev, fade, mixed, script_active, walk_snapped, mid_jump>>
          ELSE IF Has("walk fades") THEN
              /\ current' = nextW
              /\ prev' = 0
              /\ fade' = FadeSteps
              /\ mixed' = FALSE
              /\ script_active' = FALSE
              /\ walk_snapped' = TRUE
              /\ UNCHANGED mid_jump
          ELSE
              /\ StartFade(nextW)
              /\ script_active' = FALSE
              /\ UNCHANGED walk_snapped
    /\ UNCHANGED <<world, held, saved, door_lost_held, load_mismatch, bad_release>>

SetOrder(w, ov) ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ held' = ov
    /\ script_active' = TRUE
    /\ IF prev # 0 /\ Has("set during fade resets") THEN
          /\ current' = w
          /\ prev' = 0
          /\ fade' = 0
          /\ mixed' = FALSE
          /\ UNCHANGED mid_jump
       ELSE
          StartFade(w)
    /\ UNCHANGED <<world, region, saved, walk_snapped, door_lost_held, load_mismatch, bad_release>>

ForceOrder(w, ov) ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ current' = w
    /\ fade' = FadeSteps
    /\ prev' = IF Has("force clears prev") THEN current ELSE 0
    /\ mixed' = FALSE
    /\ held' = ov
    /\ script_active' = TRUE
    /\ UNCHANGED <<world, region, saved, walk_snapped, door_lost_held, load_mismatch, bad_release, mid_jump>>

ReleaseOverride ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ IF held THEN
          LET pick == ListPick(world, region) IN
          /\ held' = FALSE
          /\ script_active' = FALSE
          /\ StartFade(pick)
          /\ UNCHANGED bad_release
       ELSE
          IF Has("release noop unheld") THEN
              /\ StartFade(ListPick(world, region))
              /\ script_active' = FALSE
              /\ bad_release' = TRUE
              /\ UNCHANGED held
          ELSE
              UNCHANGED <<current, prev, fade, mixed, held, script_active, bad_release, mid_jump>>
    /\ UNCHANGED <<world, region, saved, walk_snapped, door_lost_held, load_mismatch>>

Door(newWorld) ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ newWorld # world
    /\ world' = newWorld
    /\ region' = 1
    /\ IF held THEN
          IF Has("held survives door") THEN
              /\ held' = FALSE
              /\ script_active' = FALSE
              /\ current' = ListPick(newWorld, 1)
              /\ prev' = 0
              /\ fade' = FadeSteps
              /\ mixed' = FALSE
              /\ door_lost_held' = TRUE
          ELSE
              UNCHANGED <<current, prev, fade, mixed, held, script_active, door_lost_held>>
       ELSE
          /\ current' = ListPick(newWorld, 1)
          /\ prev' = 0
          /\ fade' = FadeSteps
          /\ mixed' = FALSE
          /\ script_active' = FALSE
          /\ UNCHANGED <<held, door_lost_held>>
    /\ UNCHANGED <<saved, walk_snapped, load_mismatch, bad_release, mid_jump>>

Save ==
    /\ saved = <<>>
    /\ saved' = <<[
        world |-> world,
        region |-> region,
        current |-> current,
        prev |-> prev,
        fade |-> fade,
        mixed |-> mixed,
        held |-> IF Has("save keeps held") THEN FALSE ELSE held,
        script_active |-> script_active
       ]>>
    /\ UNCHANGED <<world, region, current, prev, fade, mixed, held, script_active, ops,
                   walk_snapped, door_lost_held, load_mismatch, bad_release, mid_jump>>

Load ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ saved # <<>>
    /\ LET s == saved[1] IN
       /\ world' = s.world
       /\ region' = s.region
       /\ current' = s.current
       /\ prev' = s.prev
       /\ fade' = s.fade
       /\ mixed' = s.mixed
       /\ held' = s.held
       /\ script_active' = s.script_active
       /\ load_mismatch' = (load_mismatch \/ (Has("save keeps held") /\ held /\ ~s.held))
    /\ UNCHANGED <<saved, walk_snapped, door_lost_held, bad_release, mid_jump>>

Idle ==
    /\ (prev = 0 \/ Has("fade advances"))
    /\ ops = MaxOps
    /\ UNCHANGED vars

Next ==
    \/ AdvanceFade
    \/ \E r \in Regions : WalkBorder(r)
    \/ \E w \in Weathers, ov \in {FALSE, TRUE} : SetOrder(w, ov) \/ ForceOrder(w, ov)
    \/ ReleaseOverride
    \/ \E nw \in Worlds : Door(nw)
    \/ Save
    \/ Load
    \/ Idle

Spec == Init /\ [][Next]_vars /\ WF_vars(AdvanceFade)

-----------------------------------------------------------------------------
TypeOK ==
    /\ world \in Worlds
    /\ region \in Regions
    /\ current \in Weathers
    /\ prev \in {0} \cup Weathers
    /\ fade \in 0..FadeSteps
    /\ mixed \in BOOLEAN
    /\ held \in BOOLEAN
    /\ script_active \in BOOLEAN
    /\ ops \in 0..MaxOps

FadeBounds == fade \in 0..FadeSteps
SettledConsistent == (prev = 0 => fade = FadeSteps /\ ~mixed) /\ (prev # 0 => fade < FadeSteps)
WalkStartsSmooth == ~walk_snapped
HeldSurvivesDoor == ~door_lost_held
SaveLoadExact == ~load_mismatch
ReleaseNoOpUnheld == ~bad_release
NoMidFadeJump == ~mid_jump

AlwaysArrives == [](prev # 0 => <>(prev = 0 /\ fade = FadeSteps))
=============================================================================
