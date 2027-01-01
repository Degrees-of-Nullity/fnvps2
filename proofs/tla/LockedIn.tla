------------------------------ MODULE LockedIn ------------------------------
(* Can the player be locked in for good? The rules of format/story.md and     *)
(* runtime/story for doors, locks, keys, pins and scripts, in every small     *)
(* world: Init chooses the world, so TLC goes through all of them.            *)
EXTENDS Naturals, FiniteSets, TLC
CONSTANTS Places, Doors, Keys, Scripts, None,
    BothWays,  \* a door leads back and has one lock (invariants 13.5); FALSE: what the file format alone allows
    MayLock,   \* scripts may lock doors
    MayHard,   \* some locks cannot be picked
    Fair       \* scripts lock only doors that no pin opens, and the key lies where they do it
Start == 0
VARIABLES w, locked, ran, has, at, pins
vars == <<w, locked, ran, has, at, pins>>

Worlds == [from: [Doors -> Places], to: [Doors -> Places], key: [Doors -> Keys \cup {None}], hard: SUBSET (IF MayHard THEN Doors ELSE {}),
           lies: [Keys -> Places], waits: [Scripts -> Places], locks: [Scripts -> SUBSET (IF MayLock THEN Doors ELSE {})], unlocks: [Scripts -> SUBSET Doors]]
Good(v) == /\ \A d \in Doors : IF BothWays THEN v.from[d] < v.to[d] ELSE v.from[d] # v.to[d]
           /\ \A s \in Scripts : v.locks[s] \cap v.unlocks[s] = {}
           /\ Fair => \A s \in Scripts : \A d \in v.locks[s] : d \in v.hard /\ v.key[d] # None /\ v.lies[v.key[d]] = v.waits[s]
Init == /\ w \in {v \in Worlds : Good(v)} /\ locked \in SUBSET Doors
        /\ ran = {} /\ has = {} /\ at = Start /\ pins = TRUE

Leads(d, a, b) == (w.from[d] = a /\ w.to[d] = b) \/ (BothWays /\ w.from[d] = b /\ w.to[d] = a)
Walk == \E d \in Doors, p \in Places : /\ Leads(d, at, p) /\ (d \in locked => w.key[d] \in has)
                                       /\ at' = p /\ locked' = locked \ {d} /\ UNCHANGED <<w, ran, has, pins>>
Pick == \E d \in locked \ w.hard, p \in Places : /\ pins /\ Leads(d, at, p) /\ locked' = locked \ {d}
                                                 /\ pins' \in BOOLEAN /\ UNCHANGED <<w, ran, has, at>>
Break == pins /\ pins' = FALSE /\ UNCHANGED <<w, locked, ran, has, at>>
Take == \E k \in Keys \ has : w.lies[k] = at /\ has' = has \cup {k} /\ UNCHANGED <<w, locked, ran, at, pins>>
Run == \E s \in Scripts \ ran : /\ w.waits[s] = at /\ ran' = ran \cup {s}
                                /\ locked' = (locked \cup w.locks[s]) \ w.unlocks[s] /\ UNCHANGED <<w, has, at, pins>>
Next == Walk \/ Pick \/ Break \/ Take \/ Run
Spec == Init /\ [][Next]_vars

(* Some places around the player, not that of the beginning, out of which nothing leads whatever is done in them. *)
Shut(d, here) == /\ d \in locked /\ (w.key[d] = None \/ (w.key[d] \notin has /\ w.lies[w.key[d]] \notin here))
                 /\ (d \in w.hard \/ ~pins) /\ ~\E s \in Scripts \ ran : w.waits[s] \in here /\ d \in w.unlocks[s]
Stuck == \E here \in SUBSET (Places \ {Start}) : /\ at \in here
             /\ \A d \in Doors, a \in here, b \in Places \ here : Leads(d, a, b) => Shut(d, here)
NeverLockedIn == ~Stuck
Same == Permutations(Doors) \cup Permutations(Keys) \cup Permutations(Scripts)
=============================================================================
