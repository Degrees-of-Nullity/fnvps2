----------------------------- MODULE Challenges -----------------------------
(* Deferred reward exactness for challenges (docs/invariants.md chapter 63,   *)
(* law 63.7): completing a challenge queues a reward script to run later,    *)
(* never inside the hit or kill. Across progress, reward delivery, death,    *)
(* saving, and loading, no reward is lost or given twice, non-recurring      *)
(* challenges complete at most once, and no reward runs while dead.          *)
EXTENDS Naturals

CONSTANTS
    Threshold,
    MaxDone,
    Change   \* set of rules left out; {} for the real ones

Has(rule) == rule \in Change
Chals == {"once", "recur"}

VARIABLES prog, done, pending, given, alive, saved, lastRewardAlive
vars == <<prog, done, pending, given, alive, saved, lastRewardAlive>>

Init ==
    /\ prog = [c \in Chals |-> 0]
    /\ done = [c \in Chals |-> 0]
    /\ pending = [c \in Chals |-> 0]
    /\ given = [c \in Chals |-> 0]
    /\ alive = TRUE
    /\ saved = <<>>
    /\ lastRewardAlive = TRUE

Progress(c) ==
    /\ alive
    /\ done[c] < MaxDone
    /\ (Has("non-recurring stops") \/ c = "recur" \/ done[c] = 0)
    /\ IF prog[c] + 1 < Threshold
       THEN /\ prog' = [prog EXCEPT ![c] = @ + 1]
            /\ UNCHANGED <<done, pending, given>>
       ELSE /\ done' = [done EXCEPT ![c] = @ + 1]
            /\ pending' = IF Has("finish queues reward") THEN pending ELSE [pending EXCEPT ![c] = @ + 1]
            /\ prog' = [prog EXCEPT ![c] = IF c = "recur" THEN 0 ELSE Threshold]
            /\ UNCHANGED given
    /\ UNCHANGED <<alive, saved, lastRewardAlive>>

RunReward(c) ==
    /\ pending[c] > 0
    /\ (Has("dead runs no reward") \/ alive)
    /\ given' = [given EXCEPT ![c] = @ + 1]
    /\ pending' = IF Has("reward clears pending") THEN pending ELSE [pending EXCEPT ![c] = @ - 1]
    /\ lastRewardAlive' = alive
    /\ UNCHANGED <<prog, done, alive, saved>>

Save ==
    /\ alive
    /\ saved = <<>>
    /\ saved' = <<[
        prog |-> prog,
        done |-> done,
        pending |-> IF Has("save keeps pending") THEN [c \in Chals |-> 0] ELSE pending,
        given |-> given
       ]>>
    /\ UNCHANGED <<prog, done, pending, given, alive, lastRewardAlive>>

Die ==
    /\ alive
    /\ alive' = FALSE
    /\ UNCHANGED <<prog, done, pending, given, saved, lastRewardAlive>>

Load ==
    /\ saved # <<>>
    /\ prog' = saved[1].prog
    /\ done' = saved[1].done
    /\ pending' = saved[1].pending
    /\ given' = IF Has("load restores given") THEN given ELSE saved[1].given
    /\ alive' = TRUE
    /\ lastRewardAlive' = TRUE
    /\ UNCHANGED saved

Restart ==
    /\ ~alive
    /\ saved = <<>>
    /\ prog' = [c \in Chals |-> 0]
    /\ done' = [c \in Chals |-> 0]
    /\ pending' = [c \in Chals |-> 0]
    /\ given' = [c \in Chals |-> 0]
    /\ alive' = TRUE
    /\ lastRewardAlive' = TRUE
    /\ UNCHANGED saved

Next ==
    \/ Save
    \/ Die
    \/ Load
    \/ Restart
    \/ \E c \in Chals : Progress(c) \/ RunReward(c)

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
TypeOK ==
    /\ prog \in [Chals -> 0..Threshold]
    /\ done \in [Chals -> 0..MaxDone]
    /\ pending \in [Chals -> Nat]
    /\ given \in [Chals -> Nat]
    /\ alive \in BOOLEAN
    /\ lastRewardAlive \in BOOLEAN

ExactReward == \A c \in Chals : given[c] + pending[c] = done[c]

NoOverReward == \A c \in Chals : given[c] <= done[c]

NonRecurringOnce == done["once"] <= 1

AliveForReward == lastRewardAlive
=============================================================================
