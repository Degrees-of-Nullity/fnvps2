------------------------------ MODULE Weather ------------------------------
(* Weather fading, region borders, story orders, doors, and save/load      *)
(* (docs/invariants.md, chapter 64, law 64.7). No place names appear here.   *)
(* Under weak fairness on AdvanceFade and finitely many input disruptions    *)
(* (ops <= MaxOps), every fade always arrives at its target weather.         *)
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
    held,           \* TRUE if script override holds weather
    script_active,  \* TRUE if current weather came from a script order
    saved,          \* <<>> or snapshot record
    ops,            \* 0..MaxOps input disruptions taken
    walk_snapped,   \* fault latch for WalkBorder snapping instead of fading
    door_lost_held, \* fault latch for Door dropping a held override
    load_mismatch,  \* fault latch for Load corrupting saved state
    bad_release     \* fault latch for ReleaseOverride mutating unheld state

vars == <<world, region, current, prev, fade, held, script_active, saved, ops,
          walk_snapped, door_lost_held, load_mismatch, bad_release>>

Init ==
    /\ world = 1
    /\ region = 1
    /\ current = 1
    /\ prev = 0
    /\ fade = FadeSteps
    /\ held = FALSE
    /\ script_active = FALSE
    /\ saved = <<>>
    /\ ops = 0
    /\ walk_snapped = FALSE
    /\ door_lost_held = FALSE
    /\ load_mismatch = FALSE
    /\ bad_release = FALSE

AdvanceFade ==
    /\ prev # 0
    /\ ~Has("fade advances")
    /\ IF fade + 1 >= FadeSteps THEN
          /\ fade' = FadeSteps
          /\ prev' = IF Has("fade clears prev") THEN prev ELSE 0
       ELSE
          /\ fade' = fade + 1
          /\ UNCHANGED prev
    /\ UNCHANGED <<world, region, current, held, script_active, saved, ops,
                   walk_snapped, door_lost_held, load_mismatch, bad_release>>

WalkBorder(r) ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ world = 1
    /\ r # region
    /\ region' = r
    /\ IF held THEN
          UNCHANGED <<current, prev, fade, script_active, walk_snapped>>
       ELSE
          LET nextW == ListPick(world, r) IN
          IF nextW = current THEN
              UNCHANGED <<current, prev, fade, script_active, walk_snapped>>
          ELSE IF Has("walk fades") THEN
              /\ current' = nextW
              /\ prev' = 0
              /\ fade' = FadeSteps
              /\ script_active' = FALSE
              /\ walk_snapped' = TRUE
          ELSE
              /\ prev' = current
              /\ current' = nextW
              /\ fade' = 0
              /\ script_active' = FALSE
              /\ UNCHANGED walk_snapped
    /\ UNCHANGED <<world, held, saved, door_lost_held, load_mismatch, bad_release>>

SetOrder(w, ov) ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ held' = ov
    /\ script_active' = TRUE
    /\ IF w = current /\ prev = 0 THEN
          UNCHANGED <<current, prev, fade>>
       ELSE IF prev # 0 /\ Has("set during fade resets") THEN
          /\ current' = w
          /\ prev' = 0
          /\ fade' = 0
       ELSE
          /\ prev' = current
          /\ current' = w
          /\ fade' = 0
    /\ UNCHANGED <<world, region, saved, walk_snapped, door_lost_held, load_mismatch, bad_release>>

ForceOrder(w, ov) ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ current' = w
    /\ fade' = FadeSteps
    /\ prev' = IF Has("force clears prev") THEN current ELSE 0
    /\ held' = ov
    /\ script_active' = TRUE
    /\ UNCHANGED <<world, region, saved, walk_snapped, door_lost_held, load_mismatch, bad_release>>

ReleaseOverride ==
    /\ ops < MaxOps
    /\ ops' = ops + 1
    /\ IF held THEN
          LET pick == ListPick(world, region) IN
          /\ held' = FALSE
          /\ script_active' = FALSE
          /\ IF pick = current /\ prev = 0 THEN
                UNCHANGED <<current, prev, fade>>
             ELSE
                /\ prev' = current
                /\ current' = pick
                /\ fade' = 0
          /\ UNCHANGED bad_release
       ELSE
          IF Has("release noop unheld") THEN
              /\ prev' = current
              /\ current' = ListPick(world, region)
              /\ fade' = 0
              /\ script_active' = FALSE
              /\ bad_release' = TRUE
              /\ UNCHANGED held
          ELSE
              UNCHANGED <<current, prev, fade, held, script_active, bad_release>>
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
              /\ door_lost_held' = TRUE
          ELSE
              UNCHANGED <<current, prev, fade, held, script_active, door_lost_held>>
       ELSE
          /\ current' = ListPick(newWorld, 1)
          /\ prev' = 0
          /\ fade' = FadeSteps
          /\ script_active' = FALSE
          /\ UNCHANGED <<held, door_lost_held>>
    /\ UNCHANGED <<saved, walk_snapped, load_mismatch, bad_release>>

Save ==
    /\ saved = <<>>
    /\ saved' = <<[
        world |-> world,
        region |-> region,
        current |-> current,
        prev |-> prev,
        fade |-> fade,
        held |-> IF Has("save keeps held") THEN FALSE ELSE held,
        script_active |-> script_active
       ]>>
    /\ UNCHANGED <<world, region, current, prev, fade, held, script_active, ops,
                   walk_snapped, door_lost_held, load_mismatch, bad_release>>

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
       /\ held' = s.held
       /\ script_active' = s.script_active
       /\ load_mismatch' = (load_mismatch \/ (Has("save keeps held") /\ held /\ ~s.held))
    /\ UNCHANGED <<saved, walk_snapped, door_lost_held, bad_release>>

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
    /\ held \in BOOLEAN
    /\ script_active \in BOOLEAN
    /\ ops \in 0..MaxOps

FadeBounds == fade \in 0..FadeSteps
SettledConsistent == (prev = 0 => fade = FadeSteps) /\ (prev # 0 => fade < FadeSteps)
WalkStartsSmooth == ~walk_snapped
HeldSurvivesDoor == ~door_lost_held
SaveLoadExact == ~load_mismatch
ReleaseNoOpUnheld == ~bad_release

AlwaysArrives == [](prev # 0 => <>(prev = 0 /\ fade = FadeSteps))
=============================================================================
