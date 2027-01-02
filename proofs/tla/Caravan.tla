------------------------------ MODULE Caravan ------------------------------
\* Small model of Caravan's phase transitions, fixed track bounds, end-check order, and termination (laws 60.3, 60.9, 60.10, 60.13).
\* Card ranks, suits, and AI scoring are verified by the 10,000-game Rust oracle and ESBMC bounds proof.
EXTENDS Integers, FiniteSets

CONSTANTS InitHand, InitDeck, Tracks, MaxTrack, Bug

VARIABLES turn, phase, openDone, hand, deck, len, sold, winner, endReason, did
vars == <<turn, phase, openDone, hand, deck, len, sold, winner, endReason, did>>

Sides == {0, 1}
TrackSet == 1..Tracks
Other(s) == 1 - s

SumTracks(L, s) ==
    LET f[t \in 0..Tracks] == IF t = 0 THEN 0 ELSE f[t - 1] + L[s][t]
    IN f[Tracks]

SumLen(L) == SumTracks(L, 0) + SumTracks(L, 1)
Phi == 2 * (hand[0] + deck[0] + hand[1] + deck[1]) + SumLen(len)

Filled(L, s) == \A t \in TrackSet : L[s][t] > 0
AllFilled(L) == \A s \in Sides : Filled(L, s)
AllSold(S) == \A t \in TrackSet : S[t] # 0
CountSold(S, s) == Cardinality({t \in TrackSet : S[t] = s + 1})

SoldWinner(S) ==
    IF CountSold(S, 0) > CountSold(S, 1) THEN "p0"
    ELSE IF CountSold(S, 1) > CountSold(S, 0) THEN "p1"
    ELSE "none"

ValidSold(L, S) ==
    \A t \in TrackSet :
        (S[t] = 1 => L[0][t] > 0) /\ (S[t] = 2 => L[1][t] > 0)

\* Outcomes allowed on track t after lengths nextL; a side can own track t only if it has cards there.
SoldOptions(nextL, t) == {0} \cup {s + 1 : s \in {s0 \in Sides : nextL[s0][t] > 0}}

DrawOne(h, d) ==
    IF d > 0 THEN <<h, d - 1>> ELSE <<h - 1, 0>>

FinishMove(nextL, nextS, nextH, nextD, nextOD, act) ==
    LET doneSold == AllSold(nextS)
        doneEmpty == (nextH[turn] = 0 /\ nextD[turn] = 0)
        newPhase ==
            IF doneSold \/ doneEmpty THEN "over"
            ELSE IF phase = "open" /\ AllFilled(nextL) /\ Bug # "stuck_opening" THEN "war"
            ELSE phase
        reason ==
            IF Bug = "empty_before_sold" THEN
                IF doneEmpty THEN "empty" ELSE IF doneSold THEN "sold" ELSE "none"
            ELSE
                IF doneSold THEN "sold" ELSE IF doneEmpty THEN "empty" ELSE "none"
        win ==
            IF reason = "sold" THEN SoldWinner(nextS)
            ELSE IF reason = "empty" THEN (IF turn = 0 THEN "p1" ELSE "p0")
            ELSE "none"
    IN /\ len' = nextL
       /\ sold' = nextS
       /\ hand' = nextH
       /\ deck' = nextD
       /\ openDone' = nextOD
       /\ phase' = newPhase
       /\ endReason' = reason
       /\ winner' = win
       /\ turn' = IF newPhase = "over" THEN turn ELSE Other(turn)
       /\ did' = act

\* During opening, a side with an empty track plays a numbered/Ace card onto one of its own empty tracks (no draw).
PlayOpen(t) ==
    /\ phase = "open"
    /\ ~openDone[turn]
    /\ hand[turn] > 0
    /\ len[turn][t] = 0
    /\ LET nextL == [len EXCEPT ![turn][t] = 1]
           nextH == [hand EXCEPT ![turn] = @ - 1]
           nextOD == [openDone EXCEPT ![turn] = Filled(nextL, turn)]
       IN \E sv \in SoldOptions(nextL, t) :
            FinishMove(nextL, [sold EXCEPT ![t] = sv], nextH, deck, nextOD, "open")

\* A side whose own tracks are all filled (in either opening or war) may play a numbered/Ace card onto its own track and draw.
PlayNumber(t) ==
    /\ phase \in {"open", "war"}
    /\ openDone[turn]
    /\ hand[turn] > 0
    /\ (Bug = "no_track_cap" \/ len[turn][t] < MaxTrack)
    /\ LET hd == DrawOne(hand[turn], deck[turn])
           nextL == [len EXCEPT ![turn][t] = @ + 1]
           nextH == [hand EXCEPT ![turn] = hd[1]]
           nextD == [deck EXCEPT ![turn] = hd[2]]
       IN \E sv \in SoldOptions(nextL, t) :
            FinishMove(nextL, [sold EXCEPT ![t] = sv], nextH, nextD, openDone, "num")

\* Face cards are only allowed in war (unless Bug = "attack_in_opening"); Jack/Joker may remove 1..len cards on track t.
PlayFace(ts, t, rem) ==
    /\ (phase = "war" \/ (Bug = "attack_in_opening" /\ phase = "open"))
    /\ hand[turn] > 0
    /\ len[ts][t] > 0
    /\ rem \in 0..len[ts][t]
    /\ LET hd == DrawOne(hand[turn], deck[turn])
           nextL == [len EXCEPT ![ts][t] = @ - rem]
           nextH == [hand EXCEPT ![turn] = hd[1]]
           nextD == [deck EXCEPT ![turn] = hd[2]]
       IN \E sv \in SoldOptions(nextL, t) :
            FinishMove(nextL, [sold EXCEPT ![t] = sv], nextH, nextD, openDone, "face")

\* Discard a card from hand and draw 1 (allowed in both opening and war).
DiscardCard ==
    /\ phase \in {"open", "war"}
    /\ hand[turn] > 0
    /\ LET hd == DrawOne(hand[turn], deck[turn])
           nextH == [hand EXCEPT ![turn] = hd[1]]
           nextD == [deck EXCEPT ![turn] = hd[2]]
       IN FinishMove(len, sold, nextH, nextD, openDone, "discard_card")

\* Discard one of one's own non-empty tracks in war (empty allowed only under Bug = "discard_empty_track").
DiscardTrack(t) ==
    /\ phase = "war"
    /\ (len[turn][t] > 0 \/ Bug = "discard_empty_track")
    /\ LET nextL == [len EXCEPT ![turn][t] = 0]
           nextS == IF sold[t] = turn + 1 THEN [sold EXCEPT ![t] = 0] ELSE sold
       IN FinishMove(nextL, nextS, hand, deck, openDone, "discard_track")

Forfeit ==
    /\ phase \in {"open", "war"}
    /\ phase' = "over"
    /\ winner' = IF turn = 0 THEN "p1" ELSE "p0"
    /\ endReason' = "forfeit"
    /\ did' = "forfeit"
    /\ UNCHANGED <<turn, openDone, hand, deck, len, sold>>

Init ==
    /\ turn = 1
    /\ phase = "open"
    /\ openDone = [s \in Sides |-> FALSE]
    /\ hand = [s \in Sides |-> InitHand]
    /\ deck = [s \in Sides |-> InitDeck]
    /\ len = [s \in Sides |-> [t \in TrackSet |-> 0]]
    /\ sold = [t \in TrackSet |-> 0]
    /\ winner = "none"
    /\ endReason = "none"
    /\ did = "init"

Next ==
    \/ (\E t \in TrackSet : PlayOpen(t) \/ PlayNumber(t) \/ DiscardTrack(t))
    \/ (\E ts \in Sides, t \in TrackSet : \E rem \in 0..len[ts][t] : PlayFace(ts, t, rem))
    \/ DiscardCard
    \/ Forfeit

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
    /\ turn \in Sides
    /\ phase \in {"open", "war", "over"}
    /\ openDone \in [Sides -> BOOLEAN]
    /\ hand \in [Sides -> 0..InitHand]
    /\ deck \in [Sides -> 0..InitDeck]
    /\ len \in [Sides -> [TrackSet -> 0..(MaxTrack + 1)]]
    /\ sold \in [TrackSet -> {0, 1, 2}]
    /\ ValidSold(len, sold)
    /\ winner \in {"none", "p0", "p1"}
    /\ endReason \in {"none", "sold", "empty", "forfeit"}

NoStuck == phase # "over" => hand[turn] > 0
OpeningGuard == phase = "open" => \E s \in Sides, t \in TrackSet : len[s][t] = 0
TrackBounds == \A s \in Sides, t \in TrackSet : len[s][t] <= MaxTrack

Progress == [][phase # "over" /\ endReason' # "forfeit" => Phi' < Phi]_vars
SoldWinsBeforeEmpty == [][phase # "over" /\ AllSold(sold') /\ endReason' # "forfeit" => endReason' = "sold"]_vars
NoFaceInOpening == [][phase = "open" => did' # "face"]_vars
Ends == <>(phase = "over")
=============================================================================
