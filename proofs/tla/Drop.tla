-------------------------------- MODULE Drop --------------------------------
(* What the player has put down (docs/invariants.md, chapter 27): a few       *)
(* places in the save, each for a pile of one thing.                          *)
(*   - what is put down leaves the bag, and what is taken up the place;       *)
(*   - what lies where the player is stays there; what lies elsewhere goes    *)
(*     when the player was away for so long without a break;                  *)
(*   - when all places are taken, the oldest pile elsewhere goes; if all lie  *)
(*     here, the cheapest, and of those the oldest;                           *)
(*   - saving copies bag and places together, dying and loading bring both    *)
(*     back.                                                                  *)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    Places,  \* how many piles there may be
    Rooms,
    Clock,   \* so many ticks away, and it is gone
    Change   \* set of rules left out; {} for the real ones

Has(rule) == rule \in Change
Things == 1..3          \* the number is what one is worth
All == <<2, 1, 1>>      \* how many of each there are

VARIABLES here, bag, laid, gone, saved, why
vars == <<here, bag, laid, gone, saved, why>>

Pile == [t: Things, n: 1..2, r: Rooms, away: 0..Clock, truly: 0..Clock] \* truly: for the laws alone

Init ==
    /\ here \in Rooms
    /\ bag = All
    /\ laid = <<>>
    /\ gone = <<0, 0, 0>>
    /\ saved = <<>>     \* or one copy
    /\ why = <<>>

RECURSIVE Sum(_, _)
Sum(s, t) == IF s = <<>> THEN 0 ELSE (IF Head(s).t = t THEN Head(s).n ELSE 0) + Sum(Tail(s), t)
Without(s, i) == SubSeq(s, 1, i - 1) \o SubSeq(s, i + 1, Len(s))
Least(S) == CHOOSE i \in S : \A k \in S : i <= k

(* The oldest is the first. *)
Goes(s) ==
    LET away == {i \in 1..Len(s) : s[i].r # here}
        cheap == {i \in 1..Len(s) : \A k \in 1..Len(s) : s[i].t <= s[k].t}
    IN IF away # {} /\ ~Has("what is elsewhere goes first") THEN Least(away) ELSE Least(cheap)

Put(t, n) ==
    /\ n <= bag[t]
    /\ bag' = IF Has("what is put down leaves the bag") THEN bag ELSE [bag EXCEPT ![t] = @ - n]
    /\ LET full == Len(laid) = Places
           i == Goes(laid)
           rest == IF full THEN Without(laid, i) ELSE laid
       IN /\ laid' = Append(rest, [t |-> t, n |-> n, r |-> here, away |-> 0, truly |-> 0])
          /\ gone' = IF full THEN [gone EXCEPT ![laid[i].t] = @ + laid[i].n] ELSE gone
          /\ why' = IF full THEN <<"full", laid[i], laid>> ELSE <<>>
    /\ UNCHANGED <<here, saved>>

Take(i) ==
    /\ laid[i].r = here
    /\ bag' = [bag EXCEPT ![laid[i].t] = @ + laid[i].n]
    /\ laid' = IF Has("what is taken leaves its place") THEN laid ELSE Without(laid, i)
    /\ why' = <<>>
    /\ UNCHANGED <<here, gone, saved>>

Later(p) == [p EXCEPT !.away = IF p.r # here \/ Has("only who is away counts") THEN @ + 1 ELSE @, !.truly = IF p.r # here THEN @ + 1 ELSE @]
Tick ==
    LET old == {i \in 1..Len(laid) : Later(laid[i]).away >= Clock}
        kept == SelectSeq([i \in 1..Len(laid) |-> Later(laid[i])], LAMBDA p : p.away < Clock)
    IN /\ laid' = kept
       /\ gone' = [t \in Things |-> gone[t] + Sum(SelectSeq(laid, LAMBDA p : Later(p).away >= Clock), t)]
       /\ why' = IF old = {} THEN <<>> ELSE <<"time", {Later(laid[i]) : i \in old}>>
       /\ UNCHANGED <<here, bag, saved>>

Go(r) ==
    /\ r # here
    /\ here' = r
    /\ laid' = [i \in 1..Len(laid) |-> IF laid[i].r # r THEN laid[i] ELSE [laid[i] EXCEPT !.away = IF Has("coming back starts it anew") THEN @ ELSE 0, !.truly = 0]]
    /\ why' = <<>>
    /\ UNCHANGED <<bag, gone, saved>>

Save ==
    /\ saved' = <<[here |-> here, bag |-> bag, laid |-> laid, gone |-> gone]>>
    /\ why' = <<>>
    /\ UNCHANGED <<here, bag, laid, gone>>

Load == \* or died
    /\ saved # <<>>
    /\ here' = saved[1].here
    /\ bag' = saved[1].bag
    /\ laid' = IF Has("the places are in the save") THEN laid ELSE saved[1].laid
    /\ gone' = saved[1].gone
    /\ why' = <<>>
    /\ UNCHANGED saved

Next == Tick \/ Save \/ Load \/ (\E r \in Rooms : Go(r)) \/ (\E i \in 1..Len(laid) : Take(i)) \/ (\E t \in Things, n \in 1..2 : Put(t, n))
Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
TypeOK == here \in Rooms /\ Len(laid) <= Places /\ (\A i \in 1..Len(laid) : laid[i] \in Pile) /\ (\A t \in Things : bag[t] \in Nat /\ gone[t] \in Nat)

(* Nothing is in two places, and nothing is lost but what is known to be gone. *)
Total == \A t \in Things : bag[t] + Sum(laid, t) + gone[t] = All[t]

(* What goes because of the time was away all of it. *)
InTime == (why # <<>> /\ why[1] = "time") => \A p \in why[2] : p.r # here /\ p.truly >= Clock

(* What goes for want of a place lies elsewhere, or nothing did. *)
ForWant == (why # <<>> /\ why[1] = "full") =>
    \/ why[2].r # here
    \/ \A i \in 1..Len(why[3]) : why[3][i].r = here /\ why[3][i].t >= why[2].t
=============================================================================
