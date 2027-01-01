-------------------------------- MODULE Aim --------------------------------
(* Aimed fire: its states (runtime/play/aiming.cpp). *)
(* `Picture` is what the engine does by itself in one picture, `Press` the    *)
(* player's buttons, `World` whatever else may happen between two pictures.   *)
EXTENDS Integers, Sequences, FiniteSets
CONSTANTS Foes, Rounds, Points, Most, Burst, Wait, Change \* Most: shots in the queue; Change: the rules that are left out
Out(rule) == rule \in Change
None == "none"
VARIABLES
    mode,    \* off, draws, looks (the world stands, and in each picture one enemy is looked at), chooses, plays
    foe,     \* of each enemy: seen, hidden, dead
    unknown, \* enemies that are still to be looked at
    chosen, queue,
    part,    \* rounds of the first shot in the queue that have left
    shut,    \* pictures that shots of this queue have waited for a line that something stands in
    wait,    \* pictures that have been waited for; in "looks" 0: the picture in which it opened is not over
    gun,     \* which weapon, its rounds, and how many of them one round of fire takes
    asked,   \* the weapon when L2 was pressed
    able,    \* the weapon can fire now: not on a seat, not falling, no blow on the way; and who strikes is near enough, or runs there
    flies,   \* something that this queue has thrown or launched has not gone off yet
    shows,   \* pictures for which the hit is still shown, more slowly; nothing leaves meanwhile
    points, open, alive,
    held,    \* half speed, less damage, buttons off
    event    \* what happened last
vars == <<mode, foe, unknown, chosen, queue, part, shut, wait, gun, asked, able, flies, shows, points, open, alive, held, event>>

Guns == [name: {1, 2}, loaded: 0..Rounds, uses: {1, 2}]
Seen == {f \in Foes : foe[f] = "seen"}
There == {f \in Foes : foe[f] # "dead"} \* on the screen; whether a line to them is free is only known when they are looked at
CanFire == gun.loaded >= gun.uses

TypeOK == /\ mode \in {"off", "draws", "looks", "chooses", "plays"} /\ foe \in [Foes -> {"seen", "hidden", "dead"}]
          /\ unknown \subseteq Foes /\ chosen \in Foes \cup {None} /\ Len(queue) <= Most /\ part \in 0..Burst /\ wait \in 0..Wait /\ shut \in 0..Wait
          /\ gun \in Guns /\ able \in BOOLEAN /\ points \in -1..Points /\ alive \in BOOLEAN /\ held \in BOOLEAN /\ flies \in BOOLEAN /\ shows \in 0..Wait

Init == /\ mode = "off" /\ foe \in [Foes -> {"seen", "hidden"}] /\ unknown = {} /\ chosen = None /\ queue = <<>> /\ part = 0 /\ wait = 0 /\ shut = 0
        /\ gun \in {g \in Guns : g.name = 1} /\ asked = 1 /\ able = TRUE /\ points = Points /\ open = None /\ alive = TRUE
        /\ held = FALSE /\ flies = FALSE /\ shows = 0 /\ event = "begin"

\* Every way out goes through here.
Off == mode' = "off" /\ unknown' = {} /\ chosen' = None /\ queue' = <<>> /\ part' = 0 /\ wait' = 0 /\ shut' = 0 /\ held' = FALSE /\ flies' = FALSE /\ shows' = 0
Broken == IF mode = "off" THEN UNCHANGED <<mode, unknown, chosen, queue, part, wait, held, shut, flies, shows>>
          ELSE Off
Same == UNCHANGED <<foe, gun, asked, able, points, open, alive>>

----------------------------------------------------------------------------
Free(n) == /\ n < Most /\ n < points
           /\ IF Out("rounds are counted by what one takes") THEN gun.loaded > n * Burst ELSE gun.loaded - n * Burst * gun.uses >= gun.uses

Open == mode' = "looks" /\ unknown' = There /\ chosen' = None /\ wait' = 0
L2 == /\ mode = "off" /\ open = None /\ alive /\ There # {} /\ CanFire /\ points > 0
      /\ \/ able /\ Open \* it is in the hand
         \/ mode' = "draws" /\ wait' = 0 /\ chosen' \in (IF Out("looks again before it opens") THEN There ELSE {None}) /\ UNCHANGED unknown
      /\ asked' = gun.name /\ event' = "press"
      /\ UNCHANGED <<foe, queue, part, gun, able, points, open, alive, held, shut, flies, shows>>
CallOff == mode = "draws" /\ Off /\ Same /\ event' = "press"
Turn == mode = "chooses" /\ chosen' \in Seen /\ event' = "press" /\ Same /\ UNCHANGED <<mode, unknown, queue, part, wait, held, shut, flies, shows>>
Add == /\ mode = "chooses" /\ Free(Len(queue)) /\ queue' = Append(queue, chosen) /\ event' = "press"
       /\ Same /\ UNCHANGED <<mode, unknown, chosen, part, wait, held, shut, flies, shows>>
Back == /\ mode = "chooses" /\ queue # <<>> /\ queue' = SubSeq(queue, 1, Len(queue) - 1) /\ event' = "press"
        /\ Same /\ UNCHANGED <<mode, unknown, chosen, part, wait, held, shut, flies, shows>>
Leave == mode \in {"looks", "chooses"} /\ Off /\ Same /\ event' = "press"
Go == /\ mode = "chooses" /\ (queue # <<>> \/ Out("nothing queued, nothing plays")) /\ mode' = "plays" /\ held' = TRUE /\ shut' = 0
      /\ part' = 0 /\ wait' = 0 /\ event' = (IF queue = <<>> THEN "empty go" ELSE "press") /\ Same /\ UNCHANGED <<unknown, chosen, queue, flies, shows>>
Start == /\ mode \in {"draws", "plays"} /\ Off /\ open' = "pause" /\ event' = "press" /\ UNCHANGED <<foe, gun, asked, able, points, alive>>
Cut == /\ mode = "plays" /\ shows > 0 /\ shows' = 0 /\ event' = "press" /\ Same /\ UNCHANGED <<mode, unknown, chosen, queue, part, wait, held, shut, flies>>
Press == Cut \/ L2 \/ CallOff \/ Turn \/ Add \/ Back \/ Leave \/ Go \/ Start

----------------------------------------------------------------------------
Draws ==
    /\ mode = "draws" /\ Same /\ event' = "picture"
    /\ IF able /\ wait > 0
       THEN IF Out("looks again before it opens")
            THEN mode' = "chooses" /\ wait' = 0 /\ UNCHANGED <<unknown, chosen, queue, part, held, shut, flies, shows>>
            ELSE IF There # {} /\ CanFire THEN Open /\ UNCHANGED <<queue, part, held, shut, flies, shows>> ELSE Off
       ELSE IF wait = Wait /\ ~Out("drawing has an end") THEN Off
            ELSE wait' = (IF wait = Wait THEN wait ELSE wait + 1) /\ UNCHANGED <<mode, unknown, chosen, queue, part, held, shut, flies, shows>>

Looks ==
    /\ mode = "looks" /\ Same /\ event' = "picture"
    /\ IF unknown = {} THEN Off
       ELSE \E f \in unknown :
            IF foe[f] = "seen" THEN mode' = "chooses" /\ chosen' = f /\ unknown' = {} /\ wait' = 0 /\ UNCHANGED <<queue, part, held, shut, flies, shows>>
            ELSE unknown' = unknown \ {f} /\ wait' = 1 /\ UNCHANGED <<mode, chosen, queue, part, held, shut, flies, shows>>

Onward == queue' = Tail(queue) /\ part' = 0 /\ wait' = 0 /\ UNCHANGED <<mode, unknown, chosen, held, shut>>
Next1 == Onward /\ UNCHANGED <<flies, shows>>
Fire == LET left == gun.loaded - gun.uses IN
    /\ gun' = [gun EXCEPT !.loaded = left] /\ points' = points - (IF part = 0 THEN 1 ELSE 0)
    /\ event' = (IF shows > 0 THEN "fires too early" ELSE IF foe[Head(queue)] = "seen" THEN "fires" ELSE "fires at nobody")
    /\ UNCHANGED <<foe, asked, able, open, alive>> /\ flies' \in {flies, TRUE}
    /\ shows' \in (IF part + 1 = Burst \/ left < gun.uses THEN {0, Wait} ELSE {0}) \* 0: what was thrown has not hit yet
    /\ IF part + 1 = Burst \/ left < gun.uses THEN Onward ELSE part' = part + 1 /\ wait' = 0 /\ UNCHANGED <<mode, unknown, chosen, queue, held, shut>>
Plays ==
    /\ mode = "plays"
    /\ IF shows > 0 /\ ~Out("nothing leaves while a hit is shown")
       THEN shows' = (IF Out("a hit is shown for so long only") THEN shows ELSE shows - 1) /\ Same /\ event' = "picture" /\ UNCHANGED <<mode, unknown, chosen, queue, part, wait, held, shut, flies>>
       ELSE IF queue = <<>> THEN /\ Same /\ event' = "picture"
                            /\ IF wait = 0 \/ (flies /\ wait < Wait) THEN wait' = wait + 1 /\ UNCHANGED <<mode, unknown, chosen, queue, part, held, shut, flies, shows>>
                               ELSE IF flies /\ Out("what flies is waited for so long only") THEN UNCHANGED <<mode, unknown, chosen, queue, part, wait, held, shut, flies, shows>> ELSE Off
       ELSE IF foe[Head(queue)] = "dead" /\ ~Out("who is gone is left out") THEN Next1 /\ Same /\ event' = "picture"
       ELSE IF part = 0 /\ points < 1 /\ ~Out("points are asked again") THEN Next1 /\ Same /\ event' = "picture"
       ELSE IF foe[Head(queue)] = "hidden" /\ ~Out("who is gone is left out")
       THEN /\ Same \* all shots of a queue together have so long for it
            /\ IF shut < Wait \/ Out("a shut line is waited for so long only")
               THEN shut' = (IF shut = Wait THEN shut ELSE shut + 1) /\ event' = "picture" /\ UNCHANGED <<mode, unknown, chosen, queue, part, wait, held, flies, shows>>
               ELSE Next1 /\ event' = (IF Out("what does not leave is told") THEN "goes without a word" ELSE "says hidden")
       ELSE IF able /\ CanFire THEN Fire
       ELSE /\ Same /\ event' = "picture"
            /\ IF wait = Wait /\ ~Out("a shot waits for so long only") THEN Next1
               ELSE wait' = (IF wait = Wait THEN wait ELSE wait + 1) /\ UNCHANGED <<mode, unknown, chosen, queue, part, held, shut, flies, shows>>
Picture == Draws \/ Looks \/ Plays

----------------------------------------------------------------------------
Still == mode = "chooses" \/ (mode = "looks" /\ wait = 1) \* the world stands; what is left of the picture in which it opened still runs
Runs == ~Still /\ open = None /\ alive
Stays == UNCHANGED <<mode, unknown, chosen, queue, part, wait, held, shut, flies, shows>>
World ==
    \/ /\ Runs /\ \E f \in Foes, s \in {"seen", "hidden", "dead"} : foe[f] \notin {"dead", s} /\ foe' = [foe EXCEPT ![f] = s]
       /\ Stays /\ event' = "world" /\ UNCHANGED <<gun, asked, able, points, open, alive>>
    \/ /\ Runs /\ flies /\ flies' = FALSE /\ event' = "it goes off"
       /\ shows' = (IF mode = "plays" /\ queue = <<>> THEN Wait ELSE shows) \* now one sees it hit
       /\ UNCHANGED <<mode, foe, unknown, chosen, queue, part, shut, wait, gun, asked, able, points, open, alive, held>>
    \/ Runs /\ able' = ~able /\ Stays /\ event' = "world" /\ UNCHANGED <<foe, gun, asked, points, open, alive>>
    \/ /\ Runs /\ points > 0 /\ points' = points - 1 /\ Stays /\ event' = "agility falls" /\ UNCHANGED <<foe, gun, asked, able, open, alive>>
    \/ /\ Runs /\ mode \in {"off", "draws"} /\ points < Points /\ points' = points + 1 /\ Stays /\ event' = "world" /\ UNCHANGED <<foe, gun, asked, able, open, alive>>
    \/ /\ Runs /\ gun' \in {g \in Guns : g.name # gun.name} /\ event' = "another weapon"
       /\ (IF Out("another weapon ends it") THEN Stays ELSE Broken) /\ UNCHANGED <<foe, asked, able, points, open, alive>>
    \/ /\ Runs /\ open' = "box" /\ event' = "world"
       /\ (IF Out("a box ends it") THEN Stays ELSE Broken) /\ UNCHANGED <<foe, gun, asked, able, points, alive>>
    \/ /\ Runs /\ alive' = FALSE /\ event' = "world"
       /\ (IF Out("all is given back") /\ mode # "off" THEN mode' = "off" /\ unknown' = {} /\ chosen' = None /\ queue' = <<>> /\ part' = 0 /\ wait' = 0 /\ shut' = 0 /\ held' = held /\ flies' = FALSE /\ shows' = 0 ELSE Broken)
       /\ UNCHANGED <<foe, gun, asked, able, points, open>>
    \/ open # None /\ open' = None /\ Stays /\ event' = "closed" /\ UNCHANGED <<foe, gun, asked, able, points, alive>>
    \/ /\ ~alive /\ alive' = TRUE /\ foe' \in [Foes -> {"seen", "hidden"}] /\ points' = Points /\ able' = TRUE /\ Stays /\ event' = "loaded"
       /\ UNCHANGED <<gun, asked, open>>

Next == Press \/ Picture \/ World
Safe == Init /\ [][Next]_vars
Spec == Safe /\ WF_vars(Picture)

----------------------------------------------------------------------------
Somebody == mode = "chooses" => chosen \in Seen /\ CanFire /\ gun.name = asked
MayLeave == mode \in {"looks", "chooses"} => ENABLED Leave
Alone == (open # None \/ ~alive) => mode = "off"
GivenBack == (held <=> mode = "plays") /\ (shows > 0 => mode = "plays" /\ part = 0)
Enough == points >= 0 /\ (mode = "chooses" => Len(queue) <= points /\ (queue # <<>> => gun.loaded - (Len(queue) - 1) * Burst * gun.uses >= gun.uses))
Own == mode \in {"looks", "plays"} => gun.name = asked
ForSomething == event \notin {"empty go", "fires at nobody", "goes without a word", "fires too early"}
Stands == [][Still => UNCHANGED <<foe, gun, points, open, alive>>]_vars
Paid == [][points' < points => event' = "agility falls" \/ (event' = "fires" /\ part = 0)]_vars
Ends == \A m \in {"plays", "draws", "looks"} : mode = m ~> mode # m
=============================================================================
