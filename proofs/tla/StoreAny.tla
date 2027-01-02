------------------------------- MODULE StoreAny -------------------------------
(* Store.tla of branch `map`, with types, so that Apalache can read it, and with any lists and any Ahead prefetch sets in place of one ring *)
(* of them. Ind holds at the start and is kept by every step, so S1, S2, S3, S5 and AheadAfterCurrent hold for ever, at this size: 4 blocks, *)
(* 4 places, 4 shapes.                                                                                                                      *)
(* apalache-mc check --cinit=AnyAll --init=Init    --inv=Ind    --length=0 --no-deadlock=true StoreAny.tla                                   *)
(* apalache-mc check --cinit=AnyAll --init=IndInit --inv=Ind    --length=1 --no-deadlock=true StoreAny.tla                                   *)
(* apalache-mc check --cinit=AnyAll --init=IndInit --inv=Wanted --length=0 --no-deadlock=true StoreAny.tla                                   *)
(* Out0 to Out6 in place of AnyAll leave out one rule each: the second question must then fail.                                              *)
EXTENDS Integers, Sequences, FiniteSets, Apalache

Blocks == 1..4
Pictures == 2
Count == 4
CONSTANTS
    \* @type: Set(Str);
    Change,
    \* @type: Int -> Set(Int);
    Lists,
    \* @type: Int -> Set(Int);
    AheadLists

Places == 1..4
Of(p) == Lists[p]  \* the shapes on the list of a place; every list wants their level 2, and 1 is the coarse one
\* @type: <<Int, Int>>;
None == <<0, 0>>
Out(rule) == rule \in Change

VARIABLES
    \* @type: Int;
    place,       \* where somebody is
    \* @type: Int;
    list,        \* the place whose list is drawn
    \* @type: Int -> Str;
    state,       \* of each block: free, read (its bytes are on their way), filled (they are unpacked into it), there, going (thrown away)
    \* @type: Int -> <<Int, Int>>;
    unit,        \* what is in it or will be: shape and level
    \* @type: Int;
    drive,       \* the block that is read for; 0: nothing
    \* @type: Seq(Set(<<Int, Bool>>));
    pictures,    \* on their way, the oldest first: sets of block and whether it was whole
    \* @type: Bool;
    ahead_early  \* TRUE once a read began for Ahead while the current place still had wishes
vars == <<place, list, state, unit, drive, pictures, ahead_early>>

There(s) == {b \in Blocks : state[b] = "there" /\ unit[b][1] = s}
\* @type: (<<Int, Int>>) => Bool;
Comes(u) == \E b \in Blocks : state[b] \in {"read", "filled", "there"} /\ unit[b] = u
Drawn(b) == \E k \in DOMAIN pictures : \E r \in pictures[k] : r[1] = b

\* What to ask for: first some level of everything, then the fine ones.
Bare == {s \in Of(place) : There(s) = {} /\ ~Comes(<<s, 1>>) /\ ~Comes(<<s, 2>>)}
\* @type: Set(<<Int, Int>>);
Wishes == IF Bare # {} THEN {<<s, 1>> : s \in Bare} ELSE {<<s, 2>> : s \in {s \in Of(place) : ~Comes(<<s, 2>>)}}

AheadShapes == {s \in AheadLists[place] : s \notin Of(place)}
AheadBare == {s \in AheadShapes : There(s) = {} /\ ~Comes(<<s, 1>>) /\ ~Comes(<<s, 2>>)}
\* @type: Set(<<Int, Int>>);
AheadWishes == IF AheadBare # {} THEN {<<s, 1>> : s \in AheadBare} ELSE {<<s, 2>> : s \in {s \in AheadShapes : ~Comes(<<s, 2>>)}}
\* @type: Set(<<Int, Int>>);
PickWishes == IF Out("ahead waits for current") THEN Wishes \cup AheadWishes ELSE IF Wishes # {} THEN Wishes ELSE AheadWishes

Needed(b) == LET s == unit[b][1] IN
    \/ unit[b][2] = 2 /\ (s \in Of(place) \/ Out("old wishes are forgotten"))
    \/ s \in Of(place) \cup Of(list) /\ There(s) = {b} /\ ~Out("the last level stays")

Init ==
    /\ place = 1 /\ list = 1 /\ drive = 0 /\ pictures = <<>> /\ ahead_early = FALSE
    /\ state = [b \in Blocks |-> IF b <= 2 THEN "there" ELSE "free"]
    /\ unit = [b \in Blocks |-> IF b <= 2 THEN <<b, 2>> ELSE None]

Walk == \E p \in Places \ {place} : place' = p /\ UNCHANGED <<list, state, unit, drive, pictures, ahead_early>>

Switch ==
    /\ list # place
    /\ (\A s \in Of(place) : There(s) # {}) \/ Out("the list waits for its shapes")
    /\ list' = place
    /\ UNCHANGED <<place, state, unit, drive, pictures, ahead_early>>

Throw(b) ==
    /\ state[b] = "there"
    /\ \A c \in Blocks : state[c] \notin {"free", "going"}
    /\ \/ (Wishes # {} /\ ~Needed(b))
       \/ (AheadWishes # {} /\ ~Needed(b) /\ unit[b][1] \notin AheadShapes)
       \/ (Out("ahead never evicts list") /\ AheadWishes # {} /\ unit[b][1] \in Of(list))
    /\ state' = [state EXCEPT ![b] = "going"]
    /\ UNCHANGED <<place, list, unit, drive, pictures, ahead_early>>

Free(b) ==
    /\ state[b] = "going"
    /\ ~Drawn(b) \/ Out("a block waits for its pictures")
    /\ state' = [state EXCEPT ![b] = "free"] /\ unit' = [unit EXCEPT ![b] = None]
    /\ UNCHANGED <<place, list, drive, pictures, ahead_early>>

Read(b) ==
    /\ drive = 0 /\ state[b] = "free"
    /\ \E u \in PickWishes :
        /\ unit' = [unit EXCEPT ![b] = u]
        /\ ahead_early' = (ahead_early \/ (Wishes # {} /\ u \notin Wishes))
    /\ state' = [state EXCEPT ![b] = "read"] /\ drive' = b
    /\ UNCHANGED <<place, list, pictures>>

ReadEnds ==
    /\ drive # 0
    /\ state' = [state EXCEPT ![drive] = "filled"] /\ drive' = 0
    /\ UNCHANGED <<place, list, unit, pictures, ahead_early>>

ReadFails ==
    /\ drive # 0 /\ drive' = 0
    /\ IF Out("a failed read gives its block back") THEN UNCHANGED <<state, unit>>
       ELSE state' = [state EXCEPT ![drive] = "free"] /\ unit' = [unit EXCEPT ![drive] = None]
    /\ UNCHANGED <<place, list, pictures, ahead_early>>

Unpacked(b) ==
    /\ state[b] = "filled"
    /\ state' = [state EXCEPT ![b] = "there"]
    /\ UNCHANGED <<place, list, unit, drive, pictures, ahead_early>>

\* The finest level of each shape on the list.
May(s) == There(s) \cup IF Out("only what is whole is drawn") THEN {b \in Blocks : state[b] = "filled" /\ unit[b][1] = s} ELSE {}
Best(s) == {CHOOSE b \in May(s) : \A c \in May(s) : unit[c][2] <= unit[b][2]}
Build ==
    /\ Len(pictures) < Pictures
    /\ pictures' = Append(pictures, UNION {IF May(s) = {} THEN {} ELSE {<<b, state[b] = "there">> : b \in Best(s)} : s \in Of(list)})
    /\ UNCHANGED <<place, list, state, unit, drive, ahead_early>>

PictureEnds == pictures # <<>> /\ pictures' = Tail(pictures) /\ UNCHANGED <<place, list, state, unit, drive, ahead_early>>

Next == Walk \/ Switch \/ ReadEnds \/ ReadFails \/ Build \/ PictureEnds \/ \E b \in Blocks : Throw(b) \/ Free(b) \/ Read(b) \/ Unpacked(b)
Safe == Init /\ [][Next]_vars
TypeOK ==
    /\ place \in Places /\ list \in Places /\ drive \in Blocks \cup {0} /\ Len(pictures) <= Pictures
    /\ ahead_early \in BOOLEAN
    /\ \A b \in Blocks : state[b] \in {"free", "read", "filled", "there", "going"} /\ (state[b] = "free") = (unit[b] = None)
S1 == \A b \in Blocks : state[b] \in {"read", "filled"} => ~Drawn(b)
S2 == \A k \in DOMAIN pictures : \A r \in pictures[k] : r[2]
S3 == \A s \in Of(list) : There(s) # {}
S5 == \A b \in Blocks : (state[b] = "read") = (drive = b)
AheadAfterCurrent == ~ahead_early

Ring == [p \in 1..4 |-> {p, (p % Count) + 1}]
\* The first two shapes lie in the first two blocks at the start, so the first list may ask for no more.
Any == Lists \in [1..4 -> SUBSET (1..4)] /\ Lists[1] \subseteq {1, 2} /\ AheadLists \in [1..4 -> SUBSET (1..4)]

IndTypes ==
    /\ place \in Places /\ list \in Places /\ drive \in Blocks \cup {0} /\ Len(pictures) <= Pictures
    /\ ahead_early \in BOOLEAN
    /\ \A b \in Blocks : (state[b] = "free" /\ unit[b] = None) \/ (state[b] # "free" /\ unit[b][1] \in Places /\ unit[b][2] \in {1, 2})
IndDrawn == \A b \in Blocks : Drawn(b) => state[b] \in {"there", "going"}
Ind == IndTypes /\ IndDrawn /\ S2 /\ S3 /\ S5 /\ AheadAfterCurrent
IndInit ==
    /\ place \in Places /\ list \in Places /\ drive \in Blocks \cup {0}
    /\ state \in [Blocks -> {"free", "read", "filled", "there", "going"}]
    /\ unit \in [Blocks -> (0..4) \X (0..2)]
    /\ pictures = Gen(6)
    /\ ahead_early \in BOOLEAN
    /\ Ind
Wanted == S1 /\ S2 /\ S3 /\ S5 /\ AheadAfterCurrent
RingAll == Change = {} /\ Lists = Ring /\ AheadLists = Ring
AnyAll == Change = {} /\ Any
Out0 == Change = {"a block waits for its pictures"} /\ Any
Out1 == Change = {"only what is whole is drawn"} /\ Any
Out2 == Change = {"the list waits for its shapes"} /\ Any
Out3 == Change = {"the last level stays"} /\ Any
Out4 == Change = {"a failed read gives its block back"} /\ Any
Out5 == Change = {"ahead waits for current"} /\ Any
Out6 == Change = {"ahead never evicts list"} /\ Any
=============================================================================
