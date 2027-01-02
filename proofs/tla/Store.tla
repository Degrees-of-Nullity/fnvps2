------------------------------- MODULE Store -------------------------------
(* The store of shapes of docs/map.md, before there is code for it. One drive reads, one unpacker writes, two pictures are on their way to  *)
(* the graphics chip, and somebody walks between some places. A level of a shape takes one block. S1 to S5 are named as in that page.       *)
(* With Pace = FALSE, this is the 3-place base store. With Pace = TRUE (Count = 5, Span = 1, Blocks = {1, 2}), it also models directional   *)
(* two-step Ahead(place, dir), way 5 (finishing table hold), and way 6 (aim-ahead target hold), each with its release rule.                 *)
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS Blocks, Pictures, Count, Span, Pace, Change \* Count: of places and shapes; Span: shapes per place; Pace: TRUE enables Ahead/finishing/aim; Change: rules left out

Places == 1..Count
Of(p) == {((p - 1 + k) % Count) + 1 : k \in 0..(Span - 1)} \* the shapes on the list of a place; every list wants their level 2, and 1 is the coarse one
Step(p, d) == ((p - 1 + d + Count) % Count) + 1
Near(a, b) == a = b \/ a = Step(b, 1) \/ a = Step(b, -1)
Ahead(p, d) == IF ~Pace THEN {} ELSE {Step(Step(p, d), d)} \* the place two steps ahead in direction d
None == <<0, 0>>
Out(rule) == rule \in Change

VARIABLES
    here,        \* where the walker's feet are
    dir,         \* which way they move: 1 or -1 (constant 1 when ~Pace)
    aim,         \* the place aimed for by way 6 (equals here when ~Pace)
    place,       \* the place currently requested by roam (equals here when ~Pace)
    list,        \* the place whose list is drawn
    making,      \* TRUE while a switch table for place is being built (only when Pace)
    finishing,   \* TRUE while way 5 holds place fixed for the table being built (only when Pace)
    state,       \* of each block: free, read (its bytes are on their way), filled (they are unpacked into it), there, going (thrown away)
    unit,        \* what is in it or will be: shape and level
    drive,       \* the block that is read for; 0: nothing
    pictures,    \* on their way, the oldest first: sets of block and whether it was whole
    ahead_early  \* TRUE once a read began for Ahead while the current place still had wishes
vars == <<here, dir, aim, place, list, making, finishing, state, unit, drive, pictures, ahead_early>>

There(s) == {b \in Blocks : state[b] = "there" /\ unit[b][1] = s}
Comes(u) == \E b \in Blocks : state[b] \in {"read", "filled", "there"} /\ unit[b] = u
Drawn(b) == \E k \in 1..Len(pictures) : \E r \in pictures[k] : r[1] = b

\* What to ask for: first some level of everything, then the fine ones.
Bare == {s \in Of(place) : There(s) = {} /\ ~Comes(<<s, 1>>) /\ ~Comes(<<s, 2>>)}
Wishes == IF Bare # {} THEN {<<s, 1>> : s \in Bare} ELSE {<<s, 2>> : s \in {s \in Of(place) : ~Comes(<<s, 2>>)}}

\* Shapes two steps ahead that are not already wanted by the current place.
AheadShapes == (UNION {Of(q) : q \in Ahead(place, dir)}) \ Of(place)
AheadBare == {s \in AheadShapes : There(s) = {} /\ ~Comes(<<s, 1>>) /\ ~Comes(<<s, 2>>)}
AheadWishes == IF AheadBare # {} THEN {<<s, 1>> : s \in AheadBare} ELSE {<<s, 2>> : s \in {s \in AheadShapes : ~Comes(<<s, 2>>)}}
PickWishes == IF Out("ahead waits for current") THEN Wishes \cup AheadWishes ELSE IF Wishes # {} THEN Wishes ELSE AheadWishes

Needed(b) == LET s == unit[b][1] IN
    \/ unit[b][2] = 2 /\ (s \in Of(place) \/ Out("old wishes are forgotten") \/ (Out("ahead gives way to current") /\ s \in AheadShapes))
    \/ s \in Of(place) \cup Of(list) /\ There(s) = {b} /\ ~Out("the last level stays")

Init ==
    /\ here = 1 /\ dir = 1 /\ aim = 1 /\ place = 1 /\ list = 1
    /\ making = FALSE /\ finishing = FALSE
    /\ drive = 0 /\ pictures = <<>> /\ ahead_early = FALSE
    /\ state = [b \in Blocks |-> IF b <= Span THEN "there" ELSE "free"]
    /\ unit = [b \in Blocks |-> IF b <= Span THEN <<b, 2>> ELSE None]

WalkBase ==
    /\ ~Pace
    /\ \E p \in Places \ {here} : here' = p /\ aim' = p /\ place' = p
    /\ UNCHANGED <<dir, list, making, finishing, state, unit, drive, pictures, ahead_early>>

WalkPace ==
    /\ Pace
    /\ \E d \in {-1, 1} :
        LET h == Step(here, d) IN
        /\ here' = h /\ dir' = d
        /\ aim' \in IF aim = h \/ aim = list \/ ~Near(aim, h) \/ (~Out("aim lets go on turn or stop") /\ Step(h, d) # aim)
                    THEN {h, Step(h, d)}
                    ELSE {aim}
    /\ UNCHANGED <<place, list, making, finishing, state, unit, drive, pictures, ahead_early>>

Turn ==
    /\ Pace /\ aim = Step(here, dir)
    /\ dir' = -dir
    /\ aim' = IF Out("aim lets go on turn or stop") THEN aim ELSE here
    /\ UNCHANGED <<here, place, list, making, finishing, state, unit, drive, pictures, ahead_early>>

LetGoAim ==
    /\ Pace /\ aim # here
    /\ ~Near(aim, here) \/ ~Out("aim lets go on turn or stop")
    /\ aim' = here
    /\ UNCHANGED <<here, dir, place, list, making, finishing, state, unit, drive, pictures, ahead_early>>

RoamAt ==
    /\ Pace /\ ~finishing /\ place # aim
    /\ place' = aim
    /\ UNCHANGED <<here, dir, aim, list, making, finishing, state, unit, drive, pictures, ahead_early>>

BeginTable ==
    /\ Pace /\ ~making /\ ~finishing /\ list # place
    /\ (\A s \in Of(place) : There(s) # {}) \/ Out("the list waits for its shapes")
    /\ making' = TRUE /\ finishing' = TRUE
    /\ UNCHANGED <<here, dir, aim, place, list, state, unit, drive, pictures, ahead_early>>

TableFails ==
    /\ Pace /\ making
    /\ making' = FALSE
    /\ finishing' = IF Out("an unfinished table lets go") THEN finishing ELSE FALSE
    /\ UNCHANGED <<here, dir, aim, place, list, state, unit, drive, pictures, ahead_early>>

Switch ==
    /\ list # place
    /\ IF Pace THEN making \/ Out("the list waits for its shapes")
       ELSE (\A s \in Of(place) : There(s) # {}) \/ Out("the list waits for its shapes")
    /\ list' = place /\ making' = FALSE /\ finishing' = FALSE
    /\ UNCHANGED <<here, dir, aim, place, state, unit, drive, pictures, ahead_early>>

Throw(b) ==
    /\ state[b] = "there"
    /\ \A c \in Blocks : state[c] \notin {"free", "going"}
    /\ \/ (Wishes # {} /\ ~Needed(b))
       \/ (Pace /\ AheadWishes # {} /\ ~Needed(b) /\ unit[b][1] \notin AheadShapes)
       \/ (Out("ahead never evicts list") /\ AheadWishes # {} /\ unit[b][1] \in Of(list))
    /\ state' = [state EXCEPT ![b] = "going"]
    /\ UNCHANGED <<here, dir, aim, place, list, making, finishing, unit, drive, pictures, ahead_early>>

Free(b) ==
    /\ state[b] = "going"
    /\ ~Drawn(b) \/ Out("a block waits for its pictures")
    /\ state' = [state EXCEPT ![b] = "free"] /\ unit' = [unit EXCEPT ![b] = None]
    /\ UNCHANGED <<here, dir, aim, place, list, making, finishing, drive, pictures, ahead_early>>

Read(b) ==
    /\ drive = 0 /\ state[b] = "free"
    /\ \E u \in PickWishes :
        /\ unit' = [unit EXCEPT ![b] = u]
        /\ ahead_early' = (ahead_early \/ (Wishes # {} /\ u \notin Wishes))
    /\ state' = [state EXCEPT ![b] = "read"] /\ drive' = b
    /\ UNCHANGED <<here, dir, aim, place, list, making, finishing, pictures>>

ReadEnds ==
    /\ drive # 0
    /\ state' = [state EXCEPT ![drive] = "filled"] /\ drive' = 0
    /\ UNCHANGED <<here, dir, aim, place, list, making, finishing, unit, pictures, ahead_early>>

ReadFails ==
    /\ drive # 0 /\ drive' = 0
    /\ IF Out("a failed read gives its block back") THEN UNCHANGED <<state, unit>>
       ELSE state' = [state EXCEPT ![drive] = "free"] /\ unit' = [unit EXCEPT ![drive] = None]
    /\ UNCHANGED <<here, dir, aim, place, list, making, finishing, pictures, ahead_early>>

Unpacked(b) ==
    /\ state[b] = "filled"
    /\ state' = [state EXCEPT ![b] = "there"]
    /\ UNCHANGED <<here, dir, aim, place, list, making, finishing, unit, drive, pictures, ahead_early>>

\* The finest level of each shape on the list.
May(s) == There(s) \cup IF Out("only what is whole is drawn") THEN {b \in Blocks : state[b] = "filled" /\ unit[b][1] = s} ELSE {}
Best(s) == {CHOOSE b \in May(s) : \A c \in May(s) : unit[c][2] <= unit[b][2]}
Build ==
    /\ Len(pictures) < Pictures
    /\ pictures' = Append(pictures, UNION {IF May(s) = {} THEN {} ELSE {<<b, state[b] = "there">> : b \in Best(s)} : s \in Of(list)})
    /\ UNCHANGED <<here, dir, aim, place, list, making, finishing, state, unit, drive, ahead_early>>

PictureEnds == pictures # <<>> /\ pictures' = Tail(pictures) /\ UNCHANGED <<here, dir, aim, place, list, making, finishing, state, unit, drive, ahead_early>>

Next ==
    \/ WalkBase \/ WalkPace \/ Turn \/ LetGoAim \/ RoamAt \/ BeginTable \/ TableFails \/ Switch
    \/ ReadEnds \/ ReadFails \/ Build \/ PictureEnds
    \/ \E b \in Blocks : Throw(b) \/ Free(b) \/ Read(b) \/ Unpacked(b)
Safe == Init /\ [][Next]_vars
\* A read may fail, but not for ever; a table may fail, but not for ever; a block is free now and then for as long as it takes to use it.
Spec == Safe /\ WF_vars(Switch)
    /\ SF_vars(ReadEnds) /\ WF_vars(Build) /\ WF_vars(PictureEnds)
    /\ \A b \in Blocks : WF_vars(Throw(b)) /\ SF_vars(Free(b)) /\ WF_vars(Read(b)) /\ WF_vars(Unpacked(b))
SpecPace == Safe /\ WF_vars(LetGoAim) /\ WF_vars(RoamAt) /\ WF_vars(BeginTable) /\ SF_vars(Switch)
    /\ SF_vars(ReadEnds) /\ WF_vars(Build) /\ WF_vars(PictureEnds)
    /\ \A b \in Blocks : WF_vars(Throw(b)) /\ SF_vars(Free(b)) /\ WF_vars(Read(b)) /\ WF_vars(Unpacked(b))

TypeOK ==
    /\ here \in Places /\ dir \in {-1, 1} /\ aim \in Places /\ place \in Places /\ list \in Places
    /\ making \in BOOLEAN /\ finishing \in BOOLEAN
    /\ drive \in Blocks \cup {0} /\ Len(pictures) <= Pictures /\ ahead_early \in BOOLEAN
    /\ \A b \in Blocks : state[b] \in {"free", "read", "filled", "there", "going"} /\ (state[b] = "free") = (unit[b] = None)
S1 == \A b \in Blocks : state[b] \in {"read", "filled"} => ~Drawn(b)
S2 == \A k \in 1..Len(pictures) : \A r \in pictures[k] : r[2]
S3 == \A s \in Of(list) : There(s) # {}
S5 == \A b \in Blocks : (state[b] = "read") = (drive = b)
AheadAfterCurrent == ~ahead_early
Settled(p) == list = p /\ \A s \in Of(p) : \E b \in There(s) : unit[b][2] = 2
S4 == \A p \in Places : (<>[](here = p)) => <>[]Settled(p)
Returns == \A b \in Blocks : (state[b] = "going") ~> (state[b] # "going")
=============================================================================
