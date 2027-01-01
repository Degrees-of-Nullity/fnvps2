------------------------------- MODULE LockOn -------------------------------
(* Hold-L1 target lock (law 24.6):                                         *)
(*   - locked only while L1 is held, option on, valid gun, alive, no page,   *)
(*     and not in VATS (reloading keeps the lock, #62.2);                    *)
(*   - only onto a living enemy of this place (never a friend, never a       *)
(*     recycled body slot holding another form);                             *)
(*   - never switches or re-acquires by itself: only a fresh L1 press or a   *)
(*     stick flick while locked or within 2 s of losing the target (#62.1);  *)
(*   - after VATS, a page, invalid weapon, option toggle, player death,      *)
(*     or load, a fresh L1 press is required (even a flick is refused);      *)
(*   - after target death, leaving reach, or 1 s unseen, nothing re-locks    *)
(*     by itself (only a fresh L1 press, or a flick within 2 s);             *)
(*   - a target staying out of sight eventually loses the lock (#62.4).      *)
EXTENDS Naturals, TLC

CONSTANTS
    Slots,   \* body slots in People::list
    Forms,   \* NPC form IDs (distinct identities, recycled across slots)
    None,    \* model value for no slot / no form
    Change   \* set of deliberate mutant names; {} for the real rule

Has(name) == name \in Change

VARIABLES
    \* World: People::list slots and each occupant's dynamic combat state
    slot_who, slot_alive, slot_enemy, slot_reach, slot_seen,
    \* Player, options, input, and blocking UI states
    opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed, after_drop,
    \* Active lock state and unseen-timer stage (0: seen, 1: <1 s, 2: >=1 s)
    lock_slot, lock_who, unseen

world == <<slot_who, slot_alive, slot_enemy, slot_reach, slot_seen>>
ui == <<opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed, after_drop>>
lock == <<lock_slot, lock_who, unseen>>
vars == <<world, ui, lock>>

Init ==
    /\ slot_who = [s \in Slots |-> None]
    /\ slot_alive = [s \in Slots |-> FALSE]
    /\ slot_enemy = [s \in Slots |-> FALSE]
    /\ slot_reach = [s \in Slots |-> FALSE]
    /\ slot_seen = [s \in Slots |-> FALSE]
    /\ opt_lock = TRUE
    /\ gun_ok = TRUE
    /\ reloading = FALSE
    /\ alive = TRUE
    /\ page = FALSE
    /\ vats = FALSE
    /\ vats_who = None
    /\ l1 = FALSE
    /\ flick_armed = TRUE
    /\ after_drop = "none"
    /\ lock_slot = None
    /\ lock_who = None
    /\ unseen = 0

----------------------------------------------------------------------------
(* Helpers.                                                                  *)

CanLock == opt_lock /\ gun_ok /\ alive /\ ~page /\ ~vats
UsedForms == {slot_who[s] : s \in Slots}

CandidateIn(s, who_m, alive_m, enemy_m, reach_m, seen_m) ==
    /\ who_m[s] # None
    /\ alive_m[s]
    /\ (Has("lock friend") \/ enemy_m[s])
    /\ reach_m[s]
    /\ seen_m[s]

HardAfter == IF l1 THEN "hard" ELSE "none"
WorldAfter == IF l1 THEN (IF after_drop = "hard" THEN "hard" ELSE "world") ELSE "none"

DropHard ==
    /\ lock_slot' = None /\ lock_who' = None /\ unseen' = 0 /\ after_drop' = HardAfter
DropWorld ==
    /\ lock_slot' = None /\ lock_who' = None /\ unseen' = 0 /\ after_drop' = WorldAfter

Revalidate(who_m, alive_m, enemy_m, reach_m, seen_m, unseen_v) ==
    IF lock_slot = None THEN
        /\ UNCHANGED <<lock, after_drop>>
    ELSE IF /\ (Has("slot only") \/ who_m[lock_slot] = lock_who)
            /\ who_m[lock_slot] # None
            /\ alive_m[lock_slot]
            /\ enemy_m[lock_slot]
            /\ reach_m[lock_slot]
            /\ (Has("keep after sight lost") \/ unseen_v < 2)
    THEN
        /\ lock_slot' = lock_slot
        /\ lock_who' = lock_who
        /\ unseen' = unseen_v
        /\ UNCHANGED after_drop
    ELSE IF Has("auto relock") /\ CanLock /\ l1 /\ \E t \in Slots : CandidateIn(t, who_m, alive_m, enemy_m, reach_m, seen_m)
    THEN
        \E t \in {u \in Slots : CandidateIn(u, who_m, alive_m, enemy_m, reach_m, seen_m)} :
            /\ lock_slot' = t /\ lock_who' = who_m[t] /\ unseen' = 0 /\ after_drop' = "none"
    ELSE
        DropWorld

----------------------------------------------------------------------------
(* Player input and UI / game-state actions.                                 *)

(* Raise < 1 (#91.2): while the gun is only still raising, PressL1 is kept  *)
(* disabled so l1 stays FALSE and after_drop stays "none" until gun_ok is    *)
(* TRUE (no extra button state variable needed; GunUnavailable covers blade, *)
(* hands, thrown, scope, or holstered weapons).                              *)
PressL1 ==
    /\ ~l1
    /\ l1' = TRUE
    /\ after_drop' = IF CanLock THEN "none" ELSE "hard"
    /\ IF CanLock /\ \E s \in Slots : CandidateIn(s, slot_who, slot_alive, slot_enemy, slot_reach, slot_seen)
       THEN \/ \E s \in {t \in Slots : CandidateIn(t, slot_who, slot_alive, slot_enemy, slot_reach, slot_seen)} :
                   /\ lock_slot' = s /\ lock_who' = slot_who[s] /\ unseen' = 0
            \/ /\ lock_slot' = None /\ lock_who' = None /\ unseen' = 0 \* none inside the 20 deg cone
       ELSE /\ lock_slot' = None /\ lock_who' = None /\ unseen' = 0
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, flick_armed>>

ReleaseL1 ==
    /\ l1
    /\ l1' = FALSE
    /\ after_drop' = "none"
    /\ IF Has("keep after release")
       THEN UNCHANGED lock
       ELSE /\ lock_slot' = None /\ lock_who' = None /\ unseen' = 0
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, flick_armed>>

StickReturn ==
    /\ ~flick_armed
    /\ flick_armed' = TRUE
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, after_drop, lock>>

Flick ==
    /\ l1
    /\ flick_armed
    /\ CanLock
    /\ (Has("flick grabs free aim") \/ lock_who # None \/ after_drop = "world" \/ (Has("rearm in place") /\ after_drop = "hard"))
    /\ (Has("rearm in place") \/ after_drop # "hard")
    /\ \E s \in {t \in Slots : t # lock_slot /\ CandidateIn(t, slot_who, slot_alive, slot_enemy, slot_reach, slot_seen)} :
           /\ lock_slot' = s /\ lock_who' = slot_who[s] /\ unseen' = 0
    /\ flick_armed' = FALSE
    /\ after_drop' = "none"
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1>>

StartReload == \* reloading keeps the lock (#62.2)
    /\ ~reloading /\ CanLock
    /\ reloading' = TRUE
    /\ IF Has("reload drops") THEN DropHard ELSE UNCHANGED <<lock, after_drop>>
    /\ UNCHANGED <<world, opt_lock, gun_ok, alive, page, vats, vats_who, l1, flick_armed>>

EndReload ==
    /\ reloading
    /\ reloading' = FALSE
    /\ UNCHANGED <<world, opt_lock, gun_ok, alive, page, vats, vats_who, l1, flick_armed, after_drop, lock>>

WorldDropExpires == \* 2 s after target died, left reach, or was unseen 1 s (#62.1)
    /\ lock_slot = None
    /\ after_drop = "world"
    /\ after_drop' = "none"
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed, lock>>

OpenVats ==
    /\ ~vats /\ alive /\ ~page
    /\ vats' = TRUE
    /\ vats_who' = IF Has("vats loses target") THEN None ELSE lock_who
    /\ reloading' = FALSE
    /\ IF Has("no vats drop") THEN UNCHANGED <<lock, after_drop>> ELSE DropHard
    /\ UNCHANGED <<world, opt_lock, gun_ok, alive, page, l1, flick_armed>>

CloseVats ==
    /\ vats
    /\ vats' = FALSE
    /\ vats_who' = None
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, alive, page, l1, flick_armed, after_drop, lock>>

OpenPage ==
    /\ ~page
    /\ page' = TRUE
    /\ reloading' = FALSE
    /\ IF Has("no page drop") THEN UNCHANGED <<lock, after_drop>> ELSE DropHard
    /\ UNCHANGED <<world, opt_lock, gun_ok, alive, vats, vats_who, l1, flick_armed>>

ClosePage ==
    /\ page
    /\ page' = FALSE
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, alive, vats, vats_who, l1, flick_armed, after_drop, lock>>

GunUnavailable == \* scope, thrown weapon, blade, bare hands, or holstered (not reload, #62.2)
    /\ gun_ok
    /\ gun_ok' = FALSE
    /\ reloading' = FALSE
    /\ DropHard
    /\ UNCHANGED <<world, opt_lock, alive, page, vats, vats_who, l1, flick_armed>>

GunReady ==
    /\ ~gun_ok
    /\ gun_ok' = TRUE
    /\ UNCHANGED <<world, opt_lock, reloading, alive, page, vats, vats_who, l1, flick_armed, after_drop, lock>>

ToggleOption ==
    /\ opt_lock' = ~opt_lock
    /\ reloading' = IF ~opt_lock' THEN FALSE ELSE reloading
    /\ IF ~opt_lock' THEN DropHard ELSE UNCHANGED <<lock, after_drop>>
    /\ UNCHANGED <<world, gun_ok, alive, page, vats, vats_who, l1, flick_armed>>

PlayerDies ==
    /\ alive
    /\ alive' = FALSE
    /\ reloading' = FALSE
    /\ DropHard
    /\ UNCHANGED <<world, opt_lock, gun_ok, page, vats, vats_who, l1, flick_armed>>

PlayerRespawns ==
    /\ ~alive
    /\ alive' = TRUE
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, page, vats, vats_who, l1, flick_armed, after_drop, lock>>

Load == \* load a save or travel through a door (l1 may remain held)
    /\ slot_who' = [s \in Slots |-> None]
    /\ slot_alive' = [s \in Slots |-> FALSE]
    /\ slot_enemy' = [s \in Slots |-> FALSE]
    /\ slot_reach' = [s \in Slots |-> FALSE]
    /\ slot_seen' = [s \in Slots |-> FALSE]
    /\ reloading' = FALSE
    /\ page' = FALSE
    /\ vats' = FALSE
    /\ vats_who' = None
    /\ alive' = TRUE
    /\ flick_armed' = TRUE
    /\ IF Has("no load drop") THEN UNCHANGED <<lock, after_drop>> ELSE DropHard
    /\ UNCHANGED <<opt_lock, gun_ok, l1>>

----------------------------------------------------------------------------
(* World / NPC slot actions.                                                 *)

SlotClear(s) ==
    /\ slot_who[s] # None
    /\ slot_who' = [slot_who EXCEPT ![s] = None]
    /\ slot_alive' = [slot_alive EXCEPT ![s] = FALSE]
    /\ slot_enemy' = [slot_enemy EXCEPT ![s] = FALSE]
    /\ slot_reach' = [slot_reach EXCEPT ![s] = FALSE]
    /\ slot_seen' = [slot_seen EXCEPT ![s] = FALSE]
    /\ Revalidate(slot_who', slot_alive', slot_enemy', slot_reach', slot_seen', unseen)
    /\ UNCHANGED <<opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed>>

SlotFill(s) ==
    /\ slot_who[s] = None
    /\ \E f \in Forms \ UsedForms, a, e, r, sn \in BOOLEAN :
           LET who_m == [slot_who EXCEPT ![s] = f]
               alive_m == [slot_alive EXCEPT ![s] = a]
               enemy_m == [slot_enemy EXCEPT ![s] = e]
               reach_m == [slot_reach EXCEPT ![s] = r]
               seen_m == [slot_seen EXCEPT ![s] = sn]
           IN /\ slot_who' = who_m
              /\ slot_alive' = alive_m
              /\ slot_enemy' = enemy_m
              /\ slot_reach' = reach_m
              /\ slot_seen' = seen_m
              /\ Revalidate(who_m, alive_m, enemy_m, reach_m, seen_m, unseen)
    /\ UNCHANGED <<opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed>>

SlotReplace(s) == \* body slot recycled immediately for another form
    /\ slot_who[s] # None
    /\ \E f \in Forms \ UsedForms, a, e, r, sn \in BOOLEAN :
           LET who_m == [slot_who EXCEPT ![s] = f]
               alive_m == [slot_alive EXCEPT ![s] = a]
               enemy_m == [slot_enemy EXCEPT ![s] = e]
               reach_m == [slot_reach EXCEPT ![s] = r]
               seen_m == [slot_seen EXCEPT ![s] = sn]
           IN /\ slot_who' = who_m
              /\ slot_alive' = alive_m
              /\ slot_enemy' = enemy_m
              /\ slot_reach' = reach_m
              /\ slot_seen' = seen_m
              /\ Revalidate(who_m, alive_m, enemy_m, reach_m, seen_m, unseen)
    /\ UNCHANGED <<opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed>>

NpcDie(s) ==
    /\ slot_who[s] # None /\ slot_alive[s]
    /\ slot_alive' = [slot_alive EXCEPT ![s] = FALSE]
    /\ Revalidate(slot_who, slot_alive', slot_enemy, slot_reach, slot_seen, unseen)
    /\ UNCHANGED <<slot_who, slot_enemy, slot_reach, slot_seen, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed>>

NpcToggleEnemy(s) ==
    /\ slot_who[s] # None
    /\ slot_enemy' = [slot_enemy EXCEPT ![s] = ~slot_enemy[s]]
    /\ Revalidate(slot_who, slot_alive, slot_enemy', slot_reach, slot_seen, unseen)
    /\ UNCHANGED <<slot_who, slot_alive, slot_reach, slot_seen, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed>>

NpcToggleReach(s) ==
    /\ slot_who[s] # None
    /\ slot_reach' = [slot_reach EXCEPT ![s] = ~slot_reach[s]]
    /\ Revalidate(slot_who, slot_alive, slot_enemy, slot_reach', slot_seen, unseen)
    /\ UNCHANGED <<slot_who, slot_alive, slot_enemy, slot_seen, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed>>

NpcToggleSeen(s) ==
    /\ slot_who[s] # None
    /\ LET seen_m == [slot_seen EXCEPT ![s] = ~slot_seen[s]]
           next_unseen ==
               IF lock_slot = s THEN
                   IF seen_m[s] THEN 0 ELSE IF unseen = 0 THEN 1 ELSE unseen
               ELSE unseen
       IN /\ slot_seen' = seen_m
          /\ Revalidate(slot_who, slot_alive, slot_enemy, slot_reach, seen_m, next_unseen)
    /\ UNCHANGED <<slot_who, slot_alive, slot_enemy, slot_reach, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed>>

SightTimerExpires == \* locked target stays unseen for 1 s
    /\ lock_slot # None
    /\ ~slot_seen[lock_slot]
    /\ unseen = 1
    /\ Revalidate(slot_who, slot_alive, slot_enemy, slot_reach, slot_seen, 2)
    /\ UNCHANGED <<world, opt_lock, gun_ok, reloading, alive, page, vats, vats_who, l1, flick_armed>>

Next ==
    \/ PressL1 \/ ReleaseL1 \/ StickReturn \/ Flick
    \/ StartReload \/ EndReload \/ WorldDropExpires
    \/ OpenVats \/ CloseVats \/ OpenPage \/ ClosePage
    \/ GunUnavailable \/ GunReady \/ ToggleOption
    \/ PlayerDies \/ PlayerRespawns \/ Load
    \/ SightTimerExpires
    \/ \E s \in Slots :
           SlotClear(s) \/ SlotFill(s) \/ SlotReplace(s)
           \/ NpcDie(s) \/ NpcToggleEnemy(s) \/ NpcToggleReach(s) \/ NpcToggleSeen(s)

Spec == Init /\ [][Next]_vars
LiveSpec == Spec /\ WF_vars(SightTimerExpires)

----------------------------------------------------------------------------
(* Laws.                                                                     *)

TypeOK ==
    /\ slot_who \in [Slots -> Forms \cup {None}]
    /\ slot_alive \in [Slots -> BOOLEAN]
    /\ slot_enemy \in [Slots -> BOOLEAN]
    /\ slot_reach \in [Slots -> BOOLEAN]
    /\ slot_seen \in [Slots -> BOOLEAN]
    /\ \A s \in Slots : slot_who[s] = None => (~slot_alive[s] /\ ~slot_enemy[s] /\ ~slot_reach[s] /\ ~slot_seen[s])
    /\ \A s, t \in Slots : (s # t /\ slot_who[s] # None) => slot_who[s] # slot_who[t]
    /\ opt_lock \in BOOLEAN /\ gun_ok \in BOOLEAN /\ reloading \in BOOLEAN /\ alive \in BOOLEAN
    /\ (~CanLock => ~reloading)
    /\ page \in BOOLEAN /\ vats \in BOOLEAN /\ vats_who \in Forms \cup {None}
    /\ (~vats => vats_who = None)
    /\ l1 \in BOOLEAN /\ flick_armed \in BOOLEAN /\ after_drop \in {"none", "world", "hard"}
    /\ lock_slot \in Slots \cup {None} /\ lock_who \in Forms \cup {None}
    /\ (lock_slot = None <=> lock_who = None)
    /\ unseen \in 0..2

HeldOnly == lock_slot # None => (l1 /\ opt_lock /\ gun_ok /\ alive)
OffWhenBlocked == (vats \/ page) => lock_slot = None
ValidTarget ==
    lock_slot # None =>
        /\ slot_who[lock_slot] = lock_who
        /\ slot_who[lock_slot] # None
        /\ slot_alive[lock_slot]
        /\ slot_enemy[lock_slot]
        /\ slot_reach[lock_slot]
SightCurrent == lock_slot # None => unseen < 2

LockStaysOrAsked ==
    [][(lock_who' # None /\ lock_who' # lock_who) =>
           \/ (~l1 /\ l1')
           \/ (l1 /\ l1' /\ flick_armed /\ ~flick_armed')]_vars

HardDropRespected ==
    [][after_drop = "hard" => lock_who' = None]_vars

FreeAimStaysFree ==
    [][(l1 /\ l1' /\ lock_who = None /\ after_drop = "none") => lock_who' = None]_vars

ReloadKeepsLock ==
    [][(~reloading /\ reloading' /\ lock_who # None) => lock_who' = lock_who]_vars

VatsTakesLocked ==
    [][(~vats /\ vats') => vats_who' = lock_who]_vars

UnseenLetsGo ==
    []((lock_slot # None /\ ~slot_seen[lock_slot]) => <>(lock_slot = None \/ slot_seen[lock_slot]))

Same == Permutations(Slots) \cup Permutations(Forms)
=============================================================================
