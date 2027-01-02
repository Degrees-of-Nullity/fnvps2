----------------------------- MODULE Challenges -----------------------------
(* Deferred reward exactness, completion-notice survival, and iterative      *)
(* stat-27 cascade (docs/invariants.md chapter 63, law 63.7): completing a   *)
(* challenge queues a reward script to run later, never inside the hit or    *)
(* kill. Across progress, notice delivery, reward delivery, death, saving,   *)
(* and loading, no reward is lost or given twice, non-recurring challenges   *)
(* complete at most once, no reward runs while dead, completion notices are  *)
(* never overwritten by progress, and stat-27 cascades move exactly with     *)
(* completions.                                                              *)
EXTENDS Naturals

CONSTANTS
    Threshold,
    MaxDone,
    Change   \* set of rules left out; {} for the real ones

Has(rule) == rule \in Change
Chals == {"once", "recur"}

VARIABLES prog, done, pending, given, alive, saved, lastRewardAlive,
          noticeKind, toldDone, stat27, cascadeLost
vars == <<prog, done, pending, given, alive, saved, lastRewardAlive,
          noticeKind, toldDone, stat27, cascadeLost>>

Init ==
    /\ prog = [c \in Chals |-> 0]
    /\ done = [c \in Chals |-> 0]
    /\ pending = [c \in Chals |-> 0]
    /\ given = [c \in Chals |-> 0]
    /\ alive = TRUE
    /\ saved = <<>>
    /\ lastRewardAlive = TRUE
    /\ noticeKind = [c \in Chals |-> "none"]
    /\ toldDone = [c \in Chals |-> 0]
    /\ stat27 = 0
    /\ cascadeLost = FALSE

Progress(c) ==
    /\ alive
    /\ done[c] < MaxDone
    /\ (Has("non-recurring stops") \/ c = "recur" \/ done[c] = 0)
    /\ IF prog[c] + 1 < Threshold
       THEN /\ prog' = [prog EXCEPT ![c] = @ + 1]
            /\ noticeKind' =
                IF Has("progress keeps completion notice")
                THEN [noticeKind EXCEPT ![c] = "progress"]
                ELSE IF noticeKind[c] = "complete"
                     THEN noticeKind
                     ELSE [noticeKind EXCEPT ![c] = "progress"]
            /\ UNCHANGED <<done, pending, given, stat27, cascadeLost>>
       ELSE /\ done' = [done EXCEPT ![c] = @ + 1]
            /\ pending' = IF Has("finish queues reward") THEN pending ELSE [pending EXCEPT ![c] = @ + 1]
            /\ prog' = [prog EXCEPT ![c] = IF c = "recur" THEN 0 ELSE Threshold]
            /\ noticeKind' = [noticeKind EXCEPT ![c] = "complete"]
            /\ IF Has("stat27 cascade completes chain") /\ done[c] >= 1
               THEN /\ UNCHANGED stat27
                    /\ cascadeLost' = TRUE
               ELSE /\ stat27' = stat27 + 1
                    /\ UNCHANGED cascadeLost
            /\ UNCHANGED given
    /\ UNCHANGED <<alive, saved, lastRewardAlive, toldDone>>

PopNotice(c) ==
    /\ alive
    /\ noticeKind[c] # "none"
    /\ toldDone' = IF noticeKind[c] = "complete" THEN [toldDone EXCEPT ![c] = @ + 1] ELSE toldDone
    /\ noticeKind' = [noticeKind EXCEPT ![c] = "none"]
    /\ UNCHANGED <<prog, done, pending, given, alive, saved, lastRewardAlive, stat27, cascadeLost>>

RunReward(c) ==
    /\ pending[c] > 0
    /\ (Has("dead runs no reward") \/ alive)
    /\ given' = [given EXCEPT ![c] = @ + 1]
    /\ pending' = IF Has("reward clears pending") THEN pending ELSE [pending EXCEPT ![c] = @ - 1]
    /\ lastRewardAlive' = alive
    /\ UNCHANGED <<prog, done, alive, saved, noticeKind, toldDone, stat27, cascadeLost>>

Save ==
    /\ alive
    /\ saved = <<>>
    /\ saved' = <<[
        prog |-> prog,
        done |-> done,
        pending |-> IF Has("save keeps pending") THEN [c \in Chals |-> 0] ELSE pending,
        given |-> given,
        noticeKind |-> noticeKind,
        toldDone |-> toldDone,
        stat27 |-> stat27
       ]>>
    /\ UNCHANGED <<prog, done, pending, given, alive, lastRewardAlive, noticeKind, toldDone, stat27, cascadeLost>>

Die ==
    /\ alive
    /\ alive' = FALSE
    /\ UNCHANGED <<prog, done, pending, given, saved, lastRewardAlive, noticeKind, toldDone, stat27, cascadeLost>>

Load ==
    /\ saved # <<>>
    /\ prog' = saved[1].prog
    /\ done' = saved[1].done
    /\ pending' = saved[1].pending
    /\ given' = IF Has("load restores given") THEN given ELSE saved[1].given
    /\ noticeKind' = saved[1].noticeKind
    /\ toldDone' = saved[1].toldDone
    /\ stat27' = saved[1].stat27
    /\ alive' = TRUE
    /\ lastRewardAlive' = TRUE
    /\ cascadeLost' = FALSE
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
    /\ noticeKind' = [c \in Chals |-> "none"]
    /\ toldDone' = [c \in Chals |-> 0]
    /\ stat27' = 0
    /\ cascadeLost' = FALSE
    /\ UNCHANGED saved

Next ==
    \/ Save
    \/ Die
    \/ Load
    \/ Restart
    \/ \E c \in Chals : Progress(c) \/ PopNotice(c) \/ RunReward(c)

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
TypeOK ==
    /\ prog \in [Chals -> 0..Threshold]
    /\ done \in [Chals -> 0..MaxDone]
    /\ pending \in [Chals -> Nat]
    /\ given \in [Chals -> Nat]
    /\ alive \in BOOLEAN
    /\ lastRewardAlive \in BOOLEAN
    /\ noticeKind \in [Chals -> {"none", "progress", "complete"}]
    /\ toldDone \in [Chals -> Nat]
    /\ stat27 \in Nat
    /\ cascadeLost \in BOOLEAN

ExactReward == \A c \in Chals : given[c] + pending[c] = done[c]
NoOverReward == \A c \in Chals : given[c] <= done[c]
NonRecurringOnce == done["once"] <= 1
AliveForReward == lastRewardAlive
CompletionTold == \A c \in Chals : done[c] = 0 \/ toldDone[c] > 0 \/ noticeKind[c] = "complete"
Stat27Exact == ~cascadeLost /\ stat27 = done["once"] + done["recur"]
=============================================================================
