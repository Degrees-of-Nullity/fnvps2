------------------------------- MODULE StoreAny -------------------------------
(* Store.tla of branch `map`, with types, so that Apalache can read it, and with any lists in place of one ring of them. To be joined with it.  *)
(* Ind holds at the start and is kept by every step, so S1, S2, S3 and S5 hold for ever, at this size: 4 blocks, 4 places, 4 shapes.          *)
(* apalache-mc check --cinit=AnyAll --init=Init    --inv=Ind    --length=0 --no-deadlock=true StoreAny.tla                                   *)
(* apalache-mc check --cinit=AnyAll --init=IndInit --inv=Ind    --length=1 --no-deadlock=true StoreAny.tla                                   *)
(* apalache-mc check --cinit=AnyAll --init=IndInit --inv=Wanted --length=0 --no-deadlock=true StoreAny.tla                                   *)
(* Out0 to Out4 in place of AnyAll leave out one rule each: the second question must then fail.                                              *)
EXTENDS Integers, Sequences, FiniteSets, Apalache

Blocks == 1..4
Pictures == 2
Count == 4
CONSTANTS
    \* @type: Set(Str);
    Change,
    \* @type: Int -> Set(Int);
    Lists

Places == 1..4
Of(p) == Lists[p]  \* the shapes on the list of a place; every list wants their level 2, and 1 is the coarse one
\* @type: <<Int, Int>>;
None == <<0, 0>>
Out(rule) == rule \in Change

VARIABLES
    \* @type: Int;
    place,    \* where somebody is
    \* @type: Int;
    list,     \* the place whose list is drawn
    \* @type: Int -> Str;
    state,    \* of each block: free, read (its bytes are on their way), filled (they are unpacked into it), there, going (thrown away)
    \* @type: Int -> <<Int, Int>>;
    unit,     \* what is in it or will be: shape and level
    \* @type: Int;
    drive,    \* the block that is read for; 0: nothing
    \* @type: Seq(Set(<<Int, Bool>>));
    pictures  \* on their way, the oldest first: sets of block and whether it was whole
vars == <<place, list, state, unit, drive, pictures>>

There(s) == {b \in Blocks : state[b] = "there" /\ unit[b][1] = s}
\* @type: (<<Int, Int>>) => Bool;
Comes(u) == \E b \in Blocks : state[b] \in {"read", "filled", "there"} /\ unit[b] = u
Drawn(b) == \E k \in DOMAIN pictures : \E r \in pictures[k] : r[1] = b

\* What to ask for: first some level of everything, then the fine ones.
Bare == {s \in Of(place) : There(s) = {} /\ ~Comes(<<s, 1>>) /\ ~Comes(<<s, 2>>)}
\* @type: Set(<<Int, Int>>);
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
TypeOK ==
    /\ place \in Places /\ list \in Places /\ drive \in Blocks \cup {0} /\ Len(pictures) <= Pictures
    /\ \A b \in Blocks : state[b] \in {"free", "read", "filled", "there", "going"} /\ (state[b] = "free") = (unit[b] = None)
S1 == \A b \in Blocks : state[b] \in {"read", "filled"} => ~Drawn(b)
S2 == \A k \in DOMAIN pictures : \A r \in pictures[k] : r[2]
S3 == \A s \in Of(list) : There(s) # {}
S5 == \A b \in Blocks : (state[b] = "read") = (drive = b)

Ring == [p \in 1..4 |-> {p, (p % Count) + 1}]
\* The first two shapes lie in the first two blocks at the start, so the first list may ask for no more.
Any == Lists \in [1..4 -> SUBSET (1..4)] /\ Lists[1] \subseteq {1, 2}

IndTypes ==
    /\ place \in Places /\ list \in Places /\ drive \in Blocks \cup {0} /\ Len(pictures) <= Pictures
    /\ \A b \in Blocks : (state[b] = "free" /\ unit[b] = None) \/ (state[b] # "free" /\ unit[b][1] \in Places /\ unit[b][2] \in {1, 2})
IndDrawn == \A b \in Blocks : Drawn(b) => state[b] \in {"there", "going"}
Ind == IndTypes /\ IndDrawn /\ S2 /\ S3 /\ S5
IndInit ==
    /\ place \in Places /\ list \in Places /\ drive \in Blocks \cup {0}
    /\ state \in [Blocks -> {"free", "read", "filled", "there", "going"}]
    /\ unit \in [Blocks -> (0..4) \X (0..2)]
    /\ pictures = Gen(6)
    /\ Ind
Wanted == S1 /\ S2 /\ S3 /\ S5
RingAll == Change = {} /\ Lists = Ring
AnyAll == Change = {} /\ Any
Out0 == Change = {"a block waits for its pictures"} /\ Any
Out1 == Change = {"only what is whole is drawn"} /\ Any
Out2 == Change = {"the list waits for its shapes"} /\ Any
Out3 == Change = {"the last level stays"} /\ Any
Out4 == Change = {"a failed read gives its block back"} /\ Any
=============================================================================
