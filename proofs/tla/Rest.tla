-------------------------------- MODULE Rest --------------------------------
(* Sleeping and waiting (docs/invariants.md, chapter 28): who moves the time, *)
(* and who waits for it.                                                      *)
(*   - play moves the calendar a little with every step; a rest moves it by   *)
(*     whole hours, and the world stands still meanwhile;                     *)
(*   - a script may set the hour, in play and while a rest goes on;           *)
(*   - for the time wait: the goods (every midnight), a plan (every hour), an *)
(*     effect (seconds of play, and what an hour stands for), a timer         *)
(*     (seconds of play alone);                                               *)
(*   - an hour of a rest is several things one after the other, and nobody    *)
(*     else gets between them.                                                *)
(* Two times: `hour` is what the clock shows, `days` is what has gone by      *)
(* since the beginning. A script sets the first one alone.                    *)
EXTENDS Naturals, Sequences

CONSTANTS
    Day,     \* hours of a day
    Asked,   \* the longest rest
    Most,    \* steps after which nobody looks any more
    Lasts,   \* steps that the effect lasts
    Change   \* set of rules left out; {} for the real ones

Has(rule) == rule \in Change
Hour == 2    \* steps of play in an hour

VARIABLES
    hour, days,           \* in steps: of the day; since the beginning
    goods, plan, left, timer, \* who waits: how often filled; for which hour; steps left; steps counted
    does,                 \* "play", or what of an hour comes next: "asks", "time", "effects", "plans"
    asked, gone,          \* hours of this rest
    enemy,                \* one who would attack is near
    played, rested,       \* for the laws alone
    again,                \* a script set the clock since the plan was chosen
    missed,               \* hours of a rest for which no plan was chosen; for the laws alone
    saved
now == <<hour, days, goods, plan, left, timer, again, played, rested, missed>>
vars == <<hour, days, goods, plan, left, timer, does, asked, gone, enemy, again, played, rested, missed, saved>>

Init ==
    /\ hour = 0 /\ days = 0 /\ goods = 0 /\ plan = 0 /\ left = Lasts /\ timer = 0
    /\ does = "play" /\ asked = 0 /\ gone = 0
    /\ enemy = FALSE /\ again = FALSE
    /\ played = 0 /\ rested = 0 /\ missed = 0
    /\ saved = <<>>

Min(a, b) == IF a < b THEN a ELSE b
Less(a, b) == IF a < b THEN 0 ELSE a - b
Midnights(from, to) == IF Has("every midnight counts") THEN (IF to \div (Day * Hour) # from \div (Day * Hour) THEN 1 ELSE 0)
                       ELSE to \div (Day * Hour) - from \div (Day * Hour)

(* The one place that moves the calendar. *)
Moves(n) ==
    /\ hour' = (hour + n) % (Day * Hour)
    /\ days' = days + n
    /\ goods' = goods + Midnights(days, days + n)

Step ==
    /\ does = "play" \/ Has("the world stands still")
    /\ days < Most
    /\ Moves(1)
    /\ left' = Less(left, 1)
    /\ timer' = timer + 1
    /\ plan' = hour' \div Hour /\ again' = FALSE
    /\ played' = played + 1
    /\ UNCHANGED <<does, asked, gone, enemy, rested, missed, saved>>

Comes == \* or goes
    /\ does = "play"
    /\ enemy' = ~enemy
    /\ UNCHANGED <<now, does, asked, gone, saved>>

(* A quest's script; it runs in play only. *)
Sets(h) ==
    /\ does = "play"
    /\ hour' = h * Hour
    /\ again' = TRUE
    /\ UNCHANGED <<days, goods, plan, left, timer, does, asked, gone, enemy, played, rested, missed, saved>>

Begins(n) ==
    /\ does = "play" /\ ~enemy /\ days < Most
    /\ does' = "time" /\ asked' = n /\ gone' = 0
    /\ UNCHANGED <<now, enemy, saved>>

(* --- one hour --- *)
Time ==
    /\ does = "time"
    /\ IF Has("hours one by one") THEN Moves(asked * Hour) ELSE Moves(Hour)
    /\ gone' = IF Has("hours one by one") THEN asked ELSE gone + 1
    /\ rested' = rested + (IF Has("hours one by one") THEN asked ELSE 1)
    /\ missed' = missed + (IF Has("hours one by one") THEN asked - 1 ELSE 0)
    /\ does' = "effects"
    /\ UNCHANGED <<plan, left, timer, asked, enemy, again, played, saved>>

Effects ==
    /\ does = "effects"
    /\ left' = IF Has("effects go on") THEN left ELSE Less(left, (IF Has("hours one by one") THEN asked ELSE 1) * Hour)
    /\ timer' = IF Has("timers stand still") THEN timer + Hour ELSE timer
    /\ does' = "plans"
    /\ UNCHANGED <<hour, days, goods, plan, asked, gone, enemy, again, played, rested, missed, saved>>

(* The script of the plan that begins may set the clock, and who gets to where the plan leads may be an enemy. *)
Plans ==
    /\ does = "plans"
    /\ plan' = (IF Has("plans after the clock") THEN hour + (Day - 1) * Hour ELSE hour) \div Hour % Day
    /\ \E sets \in BOOLEAN, h \in 0..Day - 1 : hour' = (IF sets THEN h * Hour ELSE hour) /\ again' = sets
    /\ enemy' \in BOOLEAN
    /\ does' = "asks"
    /\ UNCHANGED <<days, goods, left, timer, asked, gone, played, rested, missed, saved>>

Asks ==
    /\ does = "asks"
    /\ LET over == IF Has("it counts hours") THEN hour \div Hour = asked % Day ELSE gone >= asked
           stop == enemy /\ ~Has("asked at every hour")
       IN \/ (over \/ stop) /\ does' = "play"
          \/ ~over /\ ~stop /\ days < Most + Asked * Hour /\ does' = "time"
    /\ UNCHANGED <<now, asked, gone, enemy, saved>>

Stops == \* the player
    /\ does = "asks" \/ (does \in {"time", "effects", "plans"} /\ Has("an hour is whole"))
    /\ does' = "play"
    /\ UNCHANGED <<now, asked, gone, enemy, saved>>

Save ==
    /\ does \in {"play", "asks"} \/ Has("an hour is whole")
    /\ saved' = <<[hour |-> hour, days |-> days, goods |-> goods, plan |-> plan, left |-> left, timer |-> timer, again |-> again, played |-> played, rested |-> rested, missed |-> missed]>>
    /\ UNCHANGED <<now, does, asked, gone, enemy>>

Load ==
    /\ saved # <<>>
    /\ hour' = saved[1].hour /\ days' = saved[1].days /\ goods' = saved[1].goods /\ plan' = saved[1].plan
    /\ left' = saved[1].left /\ timer' = saved[1].timer /\ again' = saved[1].again /\ played' = saved[1].played /\ rested' = saved[1].rested /\ missed' = saved[1].missed
    /\ does' = "play" /\ asked' = 0 /\ gone' = 0 /\ enemy' = FALSE
    /\ UNCHANGED saved

Rests == Time \/ Effects \/ Plans \/ Asks
Next == Step \/ Comes \/ Rests \/ Stops \/ Save \/ Load \/ (\E h \in 0..Day - 1 : Sets(h)) \/ (\E n \in 1..Asked : Begins(n))
Spec == Init /\ [][Next]_vars /\ WF_vars(Rests)

-----------------------------------------------------------------------------
TypeOK == /\ hour \in 0..Day * Hour - 1
          /\ does \in {"play", "asks", "time", "effects", "plans"}
          /\ left \in 0..Lasts

(* Between two things that are whole, everybody has had the time that has gone by. *)
Whole == does \in {"play", "asks"}
Midnight == Whole => goods = days \div (Day * Hour)
Effect == Whole => left = Less(Lasts, played + Hour * rested)
Days == Whole => days = played + Hour * rested
Timer == timer = played
Plan == Whole /\ ~again => plan = hour \div Hour
EveryHour == missed = 0
AsLong == does # "play" => gone <= asked
NoEnemy == does = "time" => ~enemy
Still == [][does # "play" /\ does' # "play" => played' = played]_vars
Ends == (does = "asks") ~> (does = "play")
=============================================================================
