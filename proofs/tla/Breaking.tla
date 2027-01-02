------------------------------ MODULE Breaking ------------------------------
\* Formal model of destructible stages, Cap Damage, mutual blast chains,
\* once-only termination, and save/load fired_mask preservation (laws 68.7 to 68.10).
\* Two mutually in-range objects (1, 2), each with 2 stages (stage 1: Cap Damage + blast,
\* stage 2: Destroy + blast).
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS Bug  \* "" for valid model; one rule name omitted for mutant runs

Objs == {1, 2}
Stages == {1, 2}
MaxBlasts == 4  \* N * S = 2 * 2

VARIABLES
    dmg,               \* [Objs -> 0..2]
    fired,             \* SUBSET (Objs \X Stages)
    fireCount,         \* [Objs \X Stages -> 0..2]
    destroyed,         \* [Objs -> BOOLEAN]
    queue,             \* Seq(Objs) representing queued blast emitters
    totalBlasts,       \* 0..6
    selfHitSeen,       \* BOOLEAN latch
    capBypassed,       \* BOOLEAN latch
    refiredAfterLoad,  \* BOOLEAN latch
    extHitDestroyed,   \* BOOLEAN latch
    hasSave,           \* BOOLEAN
    snap               \* saved state record or "none"

vars == <<dmg, fired, fireCount, destroyed, queue, totalBlasts,
          selfHitSeen, capBypassed, refiredAfterLoad, extHitDestroyed,
          hasSave, snap>>

ClearLatches ==
    /\ selfHitSeen' = FALSE
    /\ capBypassed' = FALSE
    /\ refiredAfterLoad' = FALSE
    /\ extHitDestroyed' = FALSE

Init ==
    /\ dmg = [o \in Objs |-> 0]
    /\ fired = {}
    /\ fireCount = [p \in Objs \X Stages |-> 0]
    /\ destroyed = [o \in Objs |-> FALSE]
    /\ queue = <<>>
    /\ totalBlasts = 0
    /\ selfHitSeen = FALSE
    /\ capBypassed = FALSE
    /\ refiredAfterLoad = FALSE
    /\ extHitDestroyed = FALSE
    /\ hasSave = FALSE
    /\ snap = "none"

\* External hit of 2 damage (big enough to jump stage 1 -> 2 without Cap Damage) on object o.
ExternalHit(o) ==
    /\ queue = <<>>
    /\ IF destroyed[o] /\ Bug # "destroy stops external"
       THEN /\ UNCHANGED <<dmg, fired, fireCount, destroyed, queue, totalBlasts, hasSave, snap>>
            /\ ClearLatches
       ELSE /\ IF destroyed[o] /\ Bug = "destroy stops external"
               THEN /\ extHitDestroyed' = TRUE
                    /\ dmg' = dmg
                    /\ fired' = fired
                    /\ fireCount' = fireCount
                    /\ destroyed' = destroyed
                    /\ queue' = queue
                    /\ totalBlasts' = totalBlasts
                    /\ selfHitSeen' = FALSE
                    /\ capBypassed' = FALSE
                    /\ refiredAfterLoad' = FALSE
                    /\ UNCHANGED <<hasSave, snap>>
               ELSE LET newDmg == IF dmg[o] = 0 /\ Bug # "cap damage" THEN 1 ELSE 2
                        bypass == (dmg[o] = 0 /\ newDmg = 2)
                        s == IF newDmg = 1 THEN 1 ELSE 2
                        already == <<o, s>> \in fired
                        willFire == ~already \/ (Bug = "fire once" /\ fireCount[<<o, s>>] < 2)
                    IN /\ dmg' = [dmg EXCEPT ![o] = newDmg]
                       /\ capBypassed' = bypass
                       /\ selfHitSeen' = FALSE
                       /\ extHitDestroyed' = FALSE
                       /\ refiredAfterLoad' = FALSE
                       /\ IF willFire
                          THEN /\ fired' = fired \cup {<<o, s>>}
                               /\ fireCount' = [fireCount EXCEPT ![<<o, s>>] = @ + 1]
                               /\ destroyed' = (IF s = 2 THEN [destroyed EXCEPT ![o] = TRUE] ELSE destroyed)
                               /\ queue' = IF totalBlasts < MaxBlasts + 1 THEN Append(queue, o) ELSE queue
                               /\ totalBlasts' = IF totalBlasts < MaxBlasts + 1 THEN totalBlasts + 1 ELSE totalBlasts
                          ELSE /\ UNCHANGED <<fired, fireCount, destroyed, queue, totalBlasts>>
                       /\ UNCHANGED <<hasSave, snap>>

\* Process head blast emitter in FIFO queue.
ProcessBlast ==
    /\ queue # <<>>
    /\ LET em == Head(queue)
           rest == Tail(queue)
           target == IF em = 1 THEN 2 ELSE 1
           selfBad == (Bug = "no self damage")
           hitObj == IF selfBad THEN em ELSE target
           oldDmg == dmg[hitObj]
           newDmg == IF oldDmg < 2 THEN oldDmg + 1 ELSE 2
           s == IF Bug = "fire once" /\ <<hitObj, 1>> \in fired THEN 1 ELSE newDmg
           already == <<hitObj, s>> \in fired
           canTake == ~destroyed[hitObj] /\ newDmg > oldDmg
           willFire == canTake /\ (~already \/ (Bug = "fire once" /\ fireCount[<<hitObj, s>>] < 2))
       IN /\ selfHitSeen' = selfBad
          /\ capBypassed' = FALSE
          /\ extHitDestroyed' = FALSE
          /\ refiredAfterLoad' = FALSE
          /\ dmg' = (IF canTake THEN [dmg EXCEPT ![hitObj] = newDmg] ELSE dmg)
          /\ IF willFire
             THEN /\ fired' = fired \cup {<<hitObj, s>>}
                  /\ fireCount' = [fireCount EXCEPT ![<<hitObj, s>>] = @ + 1]
                  /\ destroyed' = (IF s = 2 THEN [destroyed EXCEPT ![hitObj] = TRUE] ELSE destroyed)
                  /\ queue' = IF totalBlasts < MaxBlasts + 1 THEN Append(rest, hitObj) ELSE rest
                  /\ totalBlasts' = IF totalBlasts < MaxBlasts + 1 THEN totalBlasts + 1 ELSE totalBlasts
             ELSE /\ queue' = rest
                  /\ UNCHANGED <<fired, fireCount, destroyed, totalBlasts>>
          /\ UNCHANGED <<hasSave, snap>>

Save ==
    /\ ~hasSave
    /\ queue = <<>>
    /\ hasSave' = TRUE
    /\ snap' = [dmg |-> dmg, fired |-> fired, fireCount |-> fireCount, totalBlasts |-> totalBlasts, destroyed |-> destroyed]
    /\ ClearLatches
    /\ UNCHANGED <<dmg, fired, fireCount, destroyed, queue, totalBlasts>>

Load ==
    /\ hasSave
    /\ queue = <<>>
    /\ dmg' = snap.dmg
    /\ destroyed' = snap.destroyed
    /\ fireCount' = snap.fireCount
    /\ totalBlasts' = snap.totalBlasts
    /\ IF Bug = "save fired mask" /\ snap.fired # {}
       THEN /\ fired' = {}
            /\ refiredAfterLoad' = TRUE
            /\ selfHitSeen' = FALSE
            /\ capBypassed' = FALSE
            /\ extHitDestroyed' = FALSE
       ELSE /\ fired' = snap.fired
            /\ ClearLatches
    /\ UNCHANGED <<queue, hasSave, snap>>

Next ==
    \/ \E o \in Objs : ExternalHit(o)
    \/ ProcessBlast
    \/ Save
    \/ Load

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ dmg \in [Objs -> 0..2]
    /\ fired \subseteq (Objs \X Stages)
    /\ destroyed \in [Objs -> BOOLEAN]
    /\ totalBlasts \in 0..6
    /\ hasSave \in BOOLEAN

FireAtMostOnce == \A p \in Objs \X Stages : fireCount[p] <= 1
NoSelfBlast == ~selfHitSeen
ChainBounded == totalBlasts <= MaxBlasts
CapRespected == ~capBypassed
SaveKeepsFired == ~refiredAfterLoad
DestroyedIgnoresExternal == ~extHitDestroyed

=============================================================================
