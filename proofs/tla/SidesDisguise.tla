--------------------------- MODULE SidesDisguise ---------------------------
\* Formal model of faction disguises (laws 68.1 to 68.4):
\* two sides in two slots, ordinary vs sniffer actors, reputation stash/restore,
\* witnessed vs unseen crimes, mid-fight outfit swaps, and independent side tracking.
EXTENDS Integers, FiniteSets

CONSTANTS Bug  \* "" for valid model; one rule name omitted for mutant runs

Sides == {1, 2}
Actors == {1, 2}
InitRep == [s \in Sides |-> 1]
IsSniffer == [a \in Actors |-> a = 2]

VARIABLES
    bodySide,          \* 0 or 1
    maskSide,          \* 0 or 2
    activeSides,       \* subset of Sides
    blownSides,        \* subset of Sides
    repStashed,        \* BOOLEAN
    stashedRep,        \* [Sides -> {0, 1}]
    liveRep,           \* [Sides -> {0, 1}]
    pulsed,            \* [Actors -> BOOLEAN]
    inCombat,          \* [Actors -> BOOLEAN]
    unseenBlewCover,   \* BOOLEAN latch when unseen crime blows cover
    swapClearedCombat  \* BOOLEAN latch when equipping clears active combat

vars == <<bodySide, maskSide, activeSides, blownSides, repStashed,
          stashedRep, liveRep, pulsed, inCombat,
          unseenBlewCover, swapClearedCombat>>

EquipHelper(newActive, prevActive, side) ==
    LET wasEmpty == (prevActive = {})
        nowEmpty == (newActive = {})
    IN /\ activeSides' = newActive
       /\ IF wasEmpty /\ ~nowEmpty
          THEN /\ repStashed' = TRUE
               /\ stashedRep' = liveRep
               /\ liveRep' = [s \in Sides |-> 0]
          ELSE IF Bug = "stash only once" /\ ~nowEmpty /\ repStashed
               THEN /\ repStashed' = TRUE
                    /\ stashedRep' = liveRep  \* BUG: overwrites stashed real rep with zeros!
                    /\ liveRep' = [s \in Sides |-> 0]
               ELSE IF nowEmpty /\ repStashed
                    THEN /\ repStashed' = FALSE
                         /\ liveRep' = stashedRep
                         /\ stashedRep' = [s \in Sides |-> 0]
                    ELSE /\ UNCHANGED <<repStashed, stashedRep, liveRep>>
       /\ IF Bug = "midfight keeps combat" /\ (\E a \in Actors : inCombat[a])
          THEN /\ inCombat' = [a \in Actors |-> FALSE]
               /\ swapClearedCombat' = TRUE
               /\ blownSides' = blownSides
          ELSE /\ UNCHANGED <<inCombat, swapClearedCombat>>
               /\ blownSides' = (IF \E a \in Actors : inCombat[a]
                                 THEN blownSides \cup {side}
                                 ELSE blownSides)

Init ==
    /\ bodySide = 0
    /\ maskSide = 0
    /\ activeSides = {}
    /\ blownSides = {}
    /\ repStashed = FALSE
    /\ stashedRep = [s \in Sides |-> 0]
    /\ liveRep = InitRep
    /\ pulsed = [a \in Actors |-> FALSE]
    /\ inCombat = [a \in Actors |-> FALSE]
    /\ unseenBlewCover = FALSE
    /\ swapClearedCombat = FALSE

EquipBody ==
    /\ bodySide = 0
    /\ bodySide' = 1
    /\ UNCHANGED <<maskSide, pulsed, unseenBlewCover>>
    /\ EquipHelper(activeSides \cup {1}, activeSides, 1)

UnequipBody ==
    /\ bodySide = 1
    /\ bodySide' = 0
    /\ LET newActive == IF Bug = "keep other side" THEN {} ELSE activeSides \ {1}
           nowEmpty == (newActive = {})
       IN /\ activeSides' = newActive
          /\ IF nowEmpty /\ repStashed
             THEN /\ repStashed' = FALSE
                  /\ liveRep' = stashedRep
                  /\ stashedRep' = [s \in Sides |-> 0]
             ELSE UNCHANGED <<repStashed, stashedRep, liveRep>>
          /\ UNCHANGED <<maskSide, blownSides, pulsed, inCombat, unseenBlewCover, swapClearedCombat>>

EquipMask ==
    /\ maskSide = 0
    /\ maskSide' = 2
    /\ UNCHANGED <<bodySide, pulsed, unseenBlewCover>>
    /\ EquipHelper(activeSides \cup {2}, activeSides, 2)

UnequipMask ==
    /\ maskSide = 2
    /\ maskSide' = 0
    /\ LET newActive == IF Bug = "keep other side" THEN {} ELSE activeSides \ {2}
           nowEmpty == (newActive = {})
       IN /\ activeSides' = newActive
          /\ IF nowEmpty /\ repStashed
             THEN /\ repStashed' = FALSE
                  /\ liveRep' = stashedRep
                  /\ stashedRep' = [s \in Sides |-> 0]
             ELSE UNCHANGED <<repStashed, stashedRep, liveRep>>
          /\ UNCHANGED <<bodySide, blownSides, pulsed, inCombat, unseenBlewCover, swapClearedCombat>>

Pulse ==
    /\ activeSides # {}
    /\ pulsed' = [a \in Actors |->
         IF IsSniffer[a] \/ Bug = "pulse sniffers only" THEN TRUE ELSE pulsed[a]]
    /\ UNCHANGED <<bodySide, maskSide, activeSides, blownSides, repStashed,
                   stashedRep, liveRep, inCombat, unseenBlewCover, swapClearedCombat>>

PulseExpire(a) ==
    /\ pulsed[a]
    /\ pulsed' = [pulsed EXCEPT ![a] = FALSE]
    /\ UNCHANGED <<bodySide, maskSide, activeSides, blownSides, repStashed,
                   stashedRep, liveRep, inCombat, unseenBlewCover, swapClearedCombat>>

CrimeSeen(s) ==
    /\ s \notin blownSides
    /\ blownSides' = blownSides \cup {s}
    /\ UNCHANGED <<bodySide, maskSide, activeSides, repStashed, stashedRep,
                   liveRep, pulsed, inCombat, unseenBlewCover, swapClearedCombat>>

CrimeUnseen(s) ==
    /\ s \notin blownSides
    /\ IF Bug = "crime needs witness"
       THEN /\ blownSides' = blownSides \cup {s}
            /\ unseenBlewCover' = TRUE
       ELSE /\ UNCHANGED <<blownSides, unseenBlewCover>>
    /\ UNCHANGED <<bodySide, maskSide, activeSides, repStashed, stashedRep,
                   liveRep, pulsed, inCombat, swapClearedCombat>>

StartCombat(a) ==
    /\ ~inCombat[a]
    /\ inCombat' = [inCombat EXCEPT ![a] = TRUE]
    /\ UNCHANGED <<bodySide, maskSide, activeSides, blownSides, repStashed,
                   stashedRep, liveRep, pulsed, unseenBlewCover, swapClearedCombat>>

Next ==
    \/ EquipBody \/ UnequipBody
    \/ EquipMask \/ UnequipMask
    \/ Pulse
    \/ \E a \in Actors : PulseExpire(a) \/ StartCombat(a)
    \/ \E s \in Sides : CrimeSeen(s) \/ CrimeUnseen(s)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ bodySide \in {0, 1}
    /\ maskSide \in {0, 2}
    /\ activeSides \subseteq Sides
    /\ blownSides \subseteq Sides
    /\ repStashed \in BOOLEAN
    /\ stashedRep \in [Sides -> {0, 1}]
    /\ liveRep \in [Sides -> {0, 1}]
    /\ pulsed \in [Actors -> BOOLEAN]
    /\ inCombat \in [Actors -> BOOLEAN]

RealRepNeverLost ==
    \A s \in Sides : (IF repStashed THEN stashedRep[s] ELSE liveRep[s]) = InitRep[s]

OnlySnifferSeesPulse ==
    \A a \in Actors : pulsed[a] => IsSniffer[a]

UnseenCrimeHoldsCover == ~unseenBlewCover

MidFightSwapStaysHostile == ~swapClearedCombat

TwoSidesTracked ==
    /\ (bodySide # 0 => 1 \in activeSides)
    /\ (maskSide # 0 => 2 \in activeSides)

=============================================================================
