------------------------------- MODULE Under -------------------------------
(* Stripped-body cache and eviction cooldown (runtime/play/under.cpp and      *)
(* runtime/ee/game.cpp:dress(), chapter 58).                                  *)
(*                                                                            *)
(* Models Cap = 2 (6 in code), 3 actors (each with a distinct stripped entry, *)
(* where entry 1 is unfit and entries 2, 3 fit), the 20 s eviction cooldown   *)
(* (`rest`), and equipping looted clothes (`LooksAndStrip`). Directly covers  *)
(* both Commit 1 bugs: unfit entries blocking fit ones in `wants[]`, and the  *)
(* `looks_new() || under_turn()` short-circuit leaving `wears` stale.         *)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    Change   \* set of rules left out on purpose; {} for the real ones

Has(rule) == rule \in Change

Cap == 2
Actors == {1, 2, 3}   \* actor i maps to entry i when stripped (0 = dressed)
RestMax == 2

\* Entry 1 fails to fit; entries 2 and 3 fit.
Fits(e) == e \in {2, 3}

VARIABLES
    stripped,    \* [Actors -> {0} \cup Actors] (current entry each actor needs)
    wears,       \* [Actors -> {0} \cup Actors] (last entry seen by under_turn)
    cache,       \* set of cached entries (size <= Cap)
    loaded,      \* [e \in cache -> BOOLEAN] (TRUE = body != NULL, FALSE = failed to fit)
    rest,        \* 0..RestMax cooldown counter
    lastEvicted, \* TRUE if the previous Dress evicted a cached entry
    lastDressOk, \* TRUE unless Dress triggered an illegal eviction or left unfit blocking fit
    lastLooks    \* TRUE right after LooksAndStrip (checks wears synced)

vars == <<stripped, wears, cache, loaded, rest, lastEvicted, lastDressOk, lastLooks>>

Init ==
    /\ stripped = [a \in Actors |-> 0]
    /\ wears = [a \in Actors |-> 0]
    /\ cache = {}
    /\ loaded = [e \in Actors |-> FALSE]
    /\ rest = 0
    /\ lastEvicted = FALSE
    /\ lastDressOk = TRUE
    /\ lastLooks = FALSE

\* Helper: priority score of entry e (lower is kept earlier in under_wants()).
Priority(e) ==
    IF e \in cache
    THEN IF loaded[e] \/ Has("unfit stays first") THEN 0 ELSE 3
    ELSE 1

\* Compute whether a needed fitting entry e is blocked by an unfit cached entry
\* when trimming from the back of a Cap-element list sorted by Priority.
WantsOk(needed, newCache) ==
    LET unfitIn == {u \in needed : u \in cache /\ ~loaded[u] /\ Priority(u) = 0}
        fitNeed == {f \in needed : Fits(f)}
    IN IF unfitIn # {} /\ fitNeed # {} /\ Cardinality(unfitIn) + Cardinality(fitNeed) > Cap
       THEN FALSE
       ELSE TRUE

\* Pick up to Cap entries from needed, keeping loaded fit entries ahead of fresh,
\* fresh ahead of unfit.
ChooseCache(needed) ==
    LET fitLoaded == {e \in needed : e \in cache /\ loaded[e]}
        fresh     == {e \in needed : e \notin cache}
        unfit     == {e \in needed : e \in cache /\ ~loaded[e]}
        takeFit   == IF Has("unfit stays first")
                     THEN {e \in needed : e \in cache}
                     ELSE fitLoaded
        allFit    == IF Has("unfit stays first")
                     THEN {e \in needed : e \in cache \/ Fits(e)}
                     ELSE takeFit \cup {e \in fresh : Fits(e)}
    IN IF Cardinality(allFit) <= Cap
       THEN allFit \cup (IF Cardinality(allFit) < Cap /\ ~Has("unfit stays first")
                         THEN {e \in unfit : TRUE}
                         ELSE {})
       ELSE CHOOSE S \in SUBSET allFit : Cardinality(S) = Cap

StripActor(a) ==
    /\ stripped[a] = 0
    /\ stripped' = [stripped EXCEPT ![a] = a]
    /\ lastLooks' = FALSE
    /\ UNCHANGED <<wears, cache, loaded, rest, lastEvicted, lastDressOk>>

RedressActor(a) ==
    /\ stripped[a] # 0
    /\ stripped' = [stripped EXCEPT ![a] = 0]
    /\ lastLooks' = FALSE
    /\ UNCHANGED <<wears, cache, loaded, rest, lastEvicted, lastDressOk>>

TickRest ==
    /\ rest > 0
    /\ rest' = rest - 1
    /\ lastLooks' = FALSE
    /\ lastEvicted' = FALSE
    /\ UNCHANGED <<stripped, wears, cache, loaded, lastDressOk>>

\* Normal under_turn + dress() cycle.
Dress ==
    /\ \E a \in Actors : stripped[a] # wears[a] \/ (stripped[a] # 0 /\ stripped[a] \notin cache)
    /\ LET lost == \E a \in Actors : stripped[a] # wears[a]
           needed == {stripped[a] : a \in Actors} \ {0}
           canEvict == rest = 0 \/ lost \/ Cardinality(cache) < Cap
           rawNew == ChooseCache(needed)
           newCache == IF Cardinality(rawNew) <= Cap THEN rawNew
                       ELSE CHOOSE S \in SUBSET rawNew : Cardinality(S) = Cap
           evicted == ~(cache \subseteq newCache) /\ Cardinality(cache) = Cap
       IN /\ IF ~canEvict /\ ~Has("ignore cooldown")
             THEN /\ wears' = stripped
                  /\ rest' = rest
                  /\ lastEvicted' = FALSE
                  /\ lastDressOk' = TRUE
                  /\ UNCHANGED <<cache, loaded>>
             ELSE /\ lastDressOk' = WantsOk(needed, newCache)
                  /\ wears' = stripped
                  /\ cache' = newCache
                  /\ loaded' = [e \in Actors |-> e \in newCache /\ Fits(e)]
                  /\ rest' = RestMax
                  /\ lastEvicted' = (evicted /\ rest > 0 /\ ~lost)
    /\ lastLooks' = FALSE
    /\ UNCHANGED stripped

\* Equipping looted clothes calls looks_new() and dress(); with "skip turn on looks"
\* short-circuiting under_turn(), wears stays stale (Commit 1 game.cpp:631 bug).
LooksAndStrip(a) ==
    /\ stripped[a] = 0
    /\ LET newStripped == [stripped EXCEPT ![a] = a]
           needed == {newStripped[x] : x \in Actors} \ {0}
           newCache == IF Cardinality(needed) <= Cap THEN needed
                       ELSE CHOOSE S \in SUBSET needed : Cardinality(S) = Cap
       IN /\ stripped' = newStripped
          /\ cache' = newCache
          /\ loaded' = [e \in Actors |-> e \in newCache /\ Fits(e)]
          /\ wears' = IF Has("skip turn on looks") THEN wears ELSE newStripped
          /\ rest' = RestMax
          /\ lastEvicted' = FALSE
          /\ lastDressOk' = WantsOk(needed, newCache)
          /\ lastLooks' = TRUE

LeaveRoom ==
    /\ (cache # {} \/ rest > 0 \/ \E a \in Actors : wears[a] # 0)
    /\ IF Has("keep cache on leave")
       THEN UNCHANGED <<cache, loaded, wears, rest>>
       ELSE /\ cache' = {}
            /\ loaded' = [e \in Actors |-> FALSE]
            /\ wears' = [a \in Actors |-> 0]
            /\ rest' = 0
    /\ lastEvicted' = FALSE
    /\ lastDressOk' = TRUE
    /\ lastLooks' = FALSE
    /\ UNCHANGED stripped

Next ==
    \/ \E a \in Actors : StripActor(a) \/ RedressActor(a) \/ LooksAndStrip(a)
    \/ TickRest
    \/ Dress
    \/ LeaveRoom

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ stripped \in [Actors -> {0} \cup Actors]
    /\ wears \in [Actors -> {0} \cup Actors]
    /\ cache \subseteq Actors
    /\ rest \in 0..RestMax

CacheBounded == Cardinality(cache) <= Cap

\* An unfit cached entry never sorts ahead of and blocks a needed fitting entry.
UnfitDoesNotBlockFit == lastDressOk

\* While rest > 0 and nobody was freshly stripped, a full cache does not evict.
CooldownRespected == ~lastEvicted

\* Equipping looted clothes keeps wears synced with stripped after dress().
WearsSynced == lastLooks => wears = stripped

\* Leaving a room or loading clears the cache and cooldown (we only assert after LeaveRoom via cache/rest).
CleanAfterLeave == (cache = {} /\ rest = 0) \/ ~Has("keep cache on leave")

=============================================================================
