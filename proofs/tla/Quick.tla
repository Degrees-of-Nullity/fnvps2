------------------------------- MODULE Quick -------------------------------
\* The places for weapons on left and right (law 24.16), written before the code (runtime/play/quick.cpp). The player chooses; nothing fills by itself. Weapons are kinds.
\* Saving is no step here: the places and `last` are saved and come back as they are; a test holds that.
EXTENDS Integers, FiniteSets
CONSTANTS K, N, Bug              \* K kinds of weapons, N places; Bug: the rule that is left out ("" none)
VARIABLES slot, has, broken, hand, last, did
vars == <<slot, has, broken, hand, last, did>>
Kinds == 1..K   Places == 1..N   Held == {slot[i] : i \in Places} \ {0}
At(w) == {i \in Places : w # 0 /\ slot[i] = w}   One(S) == CHOOSE x \in S : TRUE
Usable(i) == slot[i] # 0 /\ (Bug = "gone" \/ slot[i] \in has) /\ slot[i] \notin broken
Step(i, d) == ((i - 1 + d + N) % N) + 1
RECURSIVE Go(_, _, _)
Go(i, d, n) == IF n = 0 THEN 0 ELSE LET j == Step(i, d) IN IF Usable(j) THEN j ELSE Go(j, d, n - 1)
\* P1 from a weapon with a place: the next usable one that way. P2 from any other, or bare hands: back to the last place used; if that cannot be used, the next one that way
Goes(w, d) == IF At(w) # {} THEN Go(One(At(w)), d, N) ELSE IF Usable(last) /\ Bug # "forgets" THEN last ELSE Go(last, d, N)

Init == slot = [i \in Places |-> 0] /\ has = {} /\ broken = {} /\ hand = 0 /\ last = 1 /\ did = "begin"
Gain(w) == w \notin has /\ has' = has \cup {w} /\ did' = "gain" /\ UNCHANGED <<slot, broken, hand, last>>
\* L1 sold, put down, thrown away: its place waits for it, dark, and is passed over
Lose(w) == /\ w \in has /\ has' = has \ {w} /\ broken' = broken \ {w} /\ hand' = (IF hand = w THEN 0 ELSE hand) /\ did' = "lose"
           /\ slot' = (IF Bug = "empties" THEN [i \in Places |-> IF slot[i] = w THEN 0 ELSE slot[i]] ELSE slot) /\ UNCHANGED last
Break(w) == w \in has \ broken /\ broken' = broken \cup {w} /\ did' = "break" /\ UNCHANGED <<slot, has, hand, last>>
Mend(w) == w \in broken /\ broken' = broken \ {w} /\ did' = "mend" /\ UNCHANGED <<slot, has, hand, last>>
Press(d) == LET j == Goes(hand, d) IN j # 0 /\ hand' = slot[j] /\ last' = j /\ did' = "press" /\ UNCHANGED <<slot, has, broken>>
Book(w) == w \in has \ broken /\ hand' = w /\ last' = (IF At(w) # {} THEN One(At(w)) ELSE last) /\ did' = "book" /\ UNCHANGED <<slot, has, broken>>
\* C1 the player gives weapon w the place i. Whoever was there has none any more; if w had another place, that one is empty now
Give(w, i) == w \in has /\ slot[i] # w /\ slot' = [k \in Places |-> IF k = i THEN w ELSE IF slot[k] = w /\ Bug # "twice" THEN 0 ELSE slot[k]] /\ did' = "choose" /\ UNCHANGED <<has, broken, hand, last>>
\* C2 or takes it away again, also from a weapon that is gone
Free(i) == slot[i] # 0 /\ slot' = [slot EXCEPT ![i] = 0] /\ did' = "choose" /\ UNCHANGED <<has, broken, hand, last>>
Next == (\E w \in Kinds : Gain(w) \/ Lose(w) \/ Break(w) \/ Mend(w) \/ Book(w) \/ \E i \in Places : Give(w, i)) \/ (\E i \in Places : Free(i)) \/ (\E d \in {1, -1} : Press(d))
Spec == Init /\ [][Next]_vars

Once == \A i, j \in Places : i # j /\ slot[i] # 0 => slot[i] # slot[j]                                   \* Q1 no weapon has two places
Round == \A i \in Places : (hand # 0 /\ slot[i] = hand /\ Usable(i)) => LET j == Go(i, 1, N) IN j # 0 /\ Go(j, -1, N) = i  \* Q2 right, then left: the same again
All == \A i, j \in Places : Usable(i) /\ Usable(j) => \E n \in 1..N :                                    \* Q3 every usable place is reached within N presses
         LET G[m \in 0..N] == IF m = 0 THEN i ELSE Go(G[m-1], 1, N) IN G[n] = j
Dead == (\A d \in {1, -1} : Goes(hand, d) = 0) => ~\E i \in Places : Usable(i)                            \* Q4 a press does nothing only when no place can be used
Mine == [][did' # "choose" => slot' = slot]_vars                                                         \* Q5 only the player changes a place
Only == [][did' = "press" => hand' \in Held /\ hand' \in has \ broken]_vars                               \* Q6 a press never gives what has no place, is gone or broken
Back == [][did' = "press" /\ At(hand) = {} /\ Usable(last) => hand' = slot[last]]_vars                    \* Q7 from outside, the first press goes back to where one was
=============================================================================
