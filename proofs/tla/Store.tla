------------------------------- MODULE Store -------------------------------
(* The store of shapes of docs/map.md, before there is code for it. One drive reads, one unpacker writes, two pictures are on their way to  *)
(* the graphics chip, and somebody walks between some places. A level of a shape takes one block. S1 to S5 are named as in that page.       *)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Blocks, Pictures, Count, Change \* Count: of places, and of shapes; Change: the rules that are left out

Places == 1..Count
Of(p) == {p, (p % Count) + 1}  \* the shapes on the list of a place; every list wants their level 2, and 1 is the coarse one
None == <<0, 0>>
Out(rule) == rule \in Change

VARIABLES
    place,    \* where somebody is
    list,     \* the place whose list is drawn
    state,    \* of each block: free, read (its bytes are on their way), filled (they are unpacked into it), there, going (thrown away)
    unit,     \* what is in it or will be: shape and level
    drive,    \* the block that is read for; 0: nothing
    pictures  \* on their way, the oldest first: sets of block and whether it was whole
vars == <<place, list, state, unit, drive, pictures>>

There(s) == {b \in Blocks : state[b] = "there" /\ unit[b][1] = s}
Comes(u) == \E b \in Blocks : state[b] \in {"read", "filled", "there"} /\ unit[b] = u
Drawn(b) == \E k \in 1..Len(pictures) : \E r \in pictures[k] : r[1] = b

\* What to ask for: first some level of everything, then the fine ones.
Bare == {s \in Of(place) : There(s) = {} /\ ~Comes(<<s, 1>>) /\ ~Comes(<<s, 2>>)}
Wishes == IF Bare # {} THEN {<<s, 1>> : s \in Bare} ELSE {<<s, 2>> : s \in {s \in Of(place) : ~Comes(<<s, 2>>)}}

Needed(b) == LET s == unit[b][1] IN
    \/ unit[b][2] = 2 /\ (s \in Of(place) \/ Out("old wishes are forgotten"))
    \/ s \in Of(place) \cup Of(list) /\ There(s) = {b} /\ ~Out("the last level stays")

Init ==
    /\ place = 1 /\ list = 1 /\ drive = 0 /\ pictures = <<>>
    /\ state = [b \in Blocks |-> IF b <= 2 THEN "there" ELSE "free"]
    /\ unit = [b \in Blocks |-> IF b <= 2 THEN <<b, 2>> ELSE None]

Walk == \E p \in Places \ {place} : place' = p /\ UNCHANGED <<list, state, unit, drive, pictures>>

Switch ==
    /\ list # place
    /\ (\A s \in Of(place) : There(s) # {}) \/ Out("the list waits for its shapes")
    /\ list' = place
    /\ UNCHANGED <<place, state, unit, drive, pictures>>

Throw(b) ==
    /\ state[b] = "there" /\ ~Needed(b)
    /\ Wishes # {} /\ \A c \in Blocks : state[c] \notin {"free", "going"}
    /\ state' = [state EXCEPT ![b] = "going"]
    /\ UNCHANGED <<place, list, unit, drive, pictures>>

Free(b) ==
    /\ state[b] = "going"
    /\ ~Drawn(b) \/ Out("a block waits for its pictures")
    /\ state' = [state EXCEPT ![b] = "free"] /\ unit' = [unit EXCEPT ![b] = None]
    /\ UNCHANGED <<place, list, drive, pictures>>

Read(b) ==
    /\ drive = 0 /\ state[b] = "free"
    /\ \E u \in Wishes : unit' = [unit EXCEPT ![b] = u]
    /\ state' = [state EXCEPT ![b] = "read"] /\ drive' = b
    /\ UNCHANGED <<place, list, pictures>>

ReadEnds ==
    /\ drive # 0
    /\ state' = [state EXCEPT ![drive] = "filled"] /\ drive' = 0
    /\ UNCHANGED <<place, list, unit, pictures>>

ReadFails ==
    /\ drive # 0 /\ drive' = 0
    /\ IF Out("a failed read gives its block back") THEN UNCHANGED <<state, unit>>
       ELSE state' = [state EXCEPT ![drive] = "free"] /\ unit' = [unit EXCEPT ![drive] = None]
    /\ UNCHANGED <<place, list, pictures>>

Unpacked(b) ==
    /\ state[b] = "filled"
    /\ state' = [state EXCEPT ![b] = "there"]
    /\ UNCHANGED <<place, list, unit, drive, pictures>>

\* The finest level of each shape on the list.
May(s) == There(s) \cup IF Out("only what is whole is drawn") THEN {b \in Blocks : state[b] = "filled" /\ unit[b][1] = s} ELSE {}
Best(s) == {CHOOSE b \in May(s) : \A c \in May(s) : unit[c][2] <= unit[b][2]}
Build ==
    /\ Len(pictures) < Pictures
    /\ pictures' = Append(pictures, UNION {IF May(s) = {} THEN {} ELSE {<<b, state[b] = "there">> : b \in Best(s)} : s \in Of(list)})
    /\ UNCHANGED <<place, list, state, unit, drive>>

PictureEnds == pictures # <<>> /\ pictures' = Tail(pictures) /\ UNCHANGED <<place, list, state, unit, drive>>

Next == Walk \/ Switch \/ ReadEnds \/ ReadFails \/ Build \/ PictureEnds \/ \E b \in Blocks : Throw(b) \/ Free(b) \/ Read(b) \/ Unpacked(b)
Safe == Init /\ [][Next]_vars
\* A read may fail, but not for ever; a block is free now and then for as long as it takes to use it.
Spec == Safe /\ WF_vars(Switch) /\ SF_vars(ReadEnds) /\ WF_vars(Build) /\ WF_vars(PictureEnds)
    /\ \A b \in Blocks : WF_vars(Throw(b)) /\ SF_vars(Free(b)) /\ WF_vars(Read(b)) /\ WF_vars(Unpacked(b))

TypeOK ==
    /\ place \in Places /\ list \in Places /\ drive \in Blocks \cup {0} /\ Len(pictures) <= Pictures
    /\ \A b \in Blocks : state[b] \in {"free", "read", "filled", "there", "going"} /\ (state[b] = "free") = (unit[b] = None)
S1 == \A b \in Blocks : state[b] \in {"read", "filled"} => ~Drawn(b)
S2 == \A k \in 1..Len(pictures) : \A r \in pictures[k] : r[2]
S3 == \A s \in Of(list) : There(s) # {}
S5 == \A b \in Blocks : (state[b] = "read") = (drive = b)
Settled(p) == list = p /\ \A s \in Of(p) : \E b \in There(s) : unit[b][2] = 2
S4 == \A p \in Places : (<>[](place = p)) => <>[]Settled(p)
Returns == \A b \in Blocks : (state[b] = "going") ~> (state[b] # "going")
=============================================================================
