------------------------------- MODULE Bodies -------------------------------
(* Who has one of the few bodies: people_gather and what goes on around it, runtime/play/people.cpp. The story knows everybody; a body is lent    *)
(* to those who are near. In between somebody is hurt or dies, a fight begins, a script sends somebody away, the player looks elsewhere, goes     *)
(* through a door, saves and loads. N1 to N9 are named as in docs/invariants.md, 10.46, and playcheck/tests/crowd.rs.                             *)
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS People, Nobody, Bodies, Fighters, Hits, Saves, Change \* Fighters: have a part in the fight; Hits: at most so many; Change: the rules that are left out

Out(rule) == rule \in Change
Alike == Permutations(Bodies) \cup Permutations(People \ Fighters)
Well == 0  Hurt == 1  Dead == 2
Here == {"near", "far"}   \* from the player; "other": in the other place, "gone": a script has switched them off

VARIABLES
    where, life, \* of each, as the story has it
    body, looks, \* who has it, and how it looks: what is known of whom it shows
    seen,        \* who is in front of the player, whether they have a body or not
    fight, saved \* what lies in the save: life of each, who had a body, the fight; or nothing
vars == <<where, life, body, looks, seen, fight, saved>>
There == {body[b] : b \in Bodies} \ {Nobody}
Of(p) == IF p \in There THEN looks[CHOOSE b \in Bodies : body[b] = p] ELSE life[p]
Near == {p \in People : where[p] \in Here}
Fights(p) == fight /\ p \in Fighters /\ life[p] # Dead

Init ==
    /\ where \in [People -> {"near", "far"}] /\ life = [p \in People |-> Well]
    /\ body = [b \in Bodies |-> Nobody] /\ looks = [b \in Bodies |-> Well] /\ seen = {} /\ fight = FALSE /\ saved = <<>>

\* The lowest come first; among equals anybody. "near" is where nobody may vanish or appear before one's eyes.
Class(p) ==
    IF p \in There \cap seen /\ (where[p] = "near" \/ Out("who is far gives way")) /\ ~Out("who is seen stays") THEN 0
    ELSE IF Fights(p) /\ ~Out("who fights comes first") THEN 1
    ELSE IF p \in seen /\ where[p] = "near" /\ ~Out("who comes in front gets one") THEN 2
    ELSE IF p \in There \cap seen THEN 3 ELSE IF p \in There /\ (where[p] = "near" \/ Out("a body is lent")) THEN 4 \* no quick changes
    ELSE IF where[p] = "near" THEN 5 ELSE IF p \in There THEN 6 ELSE 7

\* Everybody in `all` has a body after it, who had one the same; nobody else has.
Lend(all, had) ==
    LET stays(b) == had[b] \in all \/ (had[b] # Nobody /\ had[b] \notin Near' /\ Out("a body given back is free"))
        come == IF Out("nobody gets a second one") THEN all ELSE all \ {had[b] : b \in Bodies}
    IN /\ body' \in [Bodies -> People \cup {Nobody}]
       /\ \A b \in Bodies : IF stays(b) THEN body'[b] = had[b] ELSE body'[b] \in come \cup {Nobody}
       /\ \A a, b \in Bodies : a # b /\ ~stays(a) /\ ~stays(b) /\ body'[a] = body'[b] => body'[a] = Nobody
       /\ \A p \in come : (\E b \in Bodies : body'[b] = p) \/ \A b \in Bodies : body'[b] # Nobody
       /\ looks' = [b \in Bodies |-> IF stays(b) THEN looks[b] ELSE IF body'[b] = Nobody THEN Well
                    ELSE IF Out("the dead come as the dead") /\ life'[body'[b]] = Dead THEN Well ELSE life'[body'[b]]]

Gather ==
    /\ UNCHANGED <<where, life, seen, fight, saved>> /\ \E all \in SUBSET Near :
        /\ Cardinality(all) = IF Cardinality(Near) < Cardinality(Bodies) THEN Cardinality(Near) ELSE Cardinality(Bodies)
        /\ \A p \in all, q \in Near \ all : Class(p) <= Class(q)
        /\ Lend(all, body)

Walk == \E p \in Near : where' = [where EXCEPT ![p] = IF @ = "near" THEN "far" ELSE "near"] /\ UNCHANGED <<life, body, looks, seen, fight, saved>>
Look == \E s \in SUBSET Near : s # {} /\ seen = {} /\ seen' = s /\ UNCHANGED <<where, life, body, looks, fight, saved>>
LookAway == seen # {} /\ seen' = {} /\ UNCHANGED <<where, life, body, looks, fight, saved>>
Fight == fight' = ~fight /\ UNCHANGED <<where, life, body, looks, seen, saved>>

Wounds == Cardinality({p \in People : life[p] # Well}) + Cardinality({p \in People : life[p] = Dead})
Hit(p) ==
    /\ life[p] # Dead /\ Wounds < Hits /\ looks' = [b \in Bodies |-> IF body[b] = p THEN looks[b] + 1 ELSE looks[b]]
    /\ life' = IF p \in There /\ Out("the story hears of every wound") THEN life ELSE [life EXCEPT ![p] = @ + 1]
    /\ UNCHANGED <<where, body, seen, fight, saved>>

Send(p) == \E w \in {"near", "far", "other", "gone"} \ {where[p]} :
    where' = [where EXCEPT ![p] = w] /\ seen' = seen \ {p} /\ UNCHANGED <<life, body, looks, fight, saved>>

\* Another place: nobody of this one is there, and all of that one.
Door ==
    /\ where' \in [People -> {"near", "far", "other", "gone"}]
    /\ \A p \in People : where'[p] \in CASE where[p] = "gone" -> {"gone"} [] where[p] = "other" -> Here [] OTHER -> {"other"}
    /\ body' = [b \in Bodies |-> Nobody] /\ looks' = [b \in Bodies |-> Well] /\ seen' = {} /\ UNCHANGED <<life, fight, saved>>

Save == Saves /\ saved' = <<life, There, fight>> /\ UNCHANGED <<where, life, body, looks, seen, fight>>
Load ==
    /\ saved # <<>> /\ life' = saved[1] /\ fight' = saved[3] /\ seen' = {} /\ UNCHANGED saved
    /\ where' = [p \in People |-> IF p \in saved[2] THEN "near" ELSE "far"] \* where the others were does not matter here
    /\ \E all \in SUBSET Near' :
        /\ all = saved[2] \/ (Out("a moment has its people") /\ Cardinality(all) = Cardinality(saved[2]))
        /\ Lend(all, IF Out("a load empties the bodies") THEN body ELSE [b \in Bodies |-> Nobody])

Next == Gather \/ Walk \/ Look \/ LookAway \/ Fight \/ Door \/ Save \/ Load \/ \E p \in People : Hit(p) \/ Send(p)
Safe == Init /\ [][Next]_vars
\* Spec: nobody looks at the same ones for ever, again and again it is done while they are out of sight. Stares: somebody may.
Stares == Safe /\ WF_vars(Gather)
Spec == Safe /\ SF_vars(LookAway) /\ SF_vars(Gather /\ seen = {})
TypeOK == where \in [People -> Here \cup {"other", "gone"}] /\ life \in [People -> 0..2] /\ looks \in [Bodies -> 0..2] /\ body \in [Bodies -> People \cup {Nobody}] /\ seen \subseteq People /\ fight \in BOOLEAN
\* Nobody is there twice.
N1 == \A a, b \in Bodies : a # b /\ body[a] = body[b] => body[a] = Nobody
\* Nobody who is dead comes back alive, and hurt stays hurt; only a load turns back, to what was saved.
N2 == [][\A p \in People : Of(p) = Dead => Of(p)' = Dead \/ (Load /\ saved[1][p] # Dead)]_vars
N4 == [][\A p \in People : Of(p)' >= Of(p) \/ (Load /\ Of(p)' = saved[1][p])]_vars
InFront(p) == p \in seen /\ where[p] = "near"
\* Nobody who is near disappears while seen, and a moment that one comes back to has those who were in it.
N3 == [][(Gather => \A p \in There : InFront(p) => p \in There') /\ (Load => saved[2] = There')]_vars
\* Who fights gets a body before all others; none is left only when those have them who fight too or are seen near.
N5 == [][Gather => \A p \in Near : Fights(p) => p \in There' \/ \A b \in Bodies : InFront(body'[b]) \/ Fights(body'[b])]_vars
\* Who is seen near has a body, but for the same reason: so they have it before they are near, and nobody appears there.
N9 == [][Gather => \A p \in Near : InFront(p) => p \in There' \/ \A b \in Bodies : InFront(body'[b]) \/ Fights(body'[b])]_vars
\* A body that is given back is free again: whoever has one is here.
N6 == [][Gather => There' \subseteq Near]_vars
\* Whoever stays near gets one at last, when there are enough for all who are near or fight; and so does who fights.
Owed(p) == p \in Near /\ (Fights(p) \/ (where[p] = "near" /\ Cardinality({q \in Near \ {p} : where[q] = "near" \/ Fights(q)}) < Cardinality(Bodies)))
\* Who fights gets one at last although nobody looks away, unless all are held by who is seen near or fights.
N8 == \A p \in Fighters : <>[](Fights(p) /\ p \in Near /\ Cardinality({q \in People \ {p} : InFront(q) \/ Fights(q)}) < Cardinality(Bodies)) => []<>(p \in There)
N7 == \A p \in People : <>[]Owed(p) => []<>(p \in There)
=============================================================================
