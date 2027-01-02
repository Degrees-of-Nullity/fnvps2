----------------------------- MODULE WeaponParts -----------------------------
(* Conservation of weapon parts (docs/invariants.md, chapter 62, law 62.7).  *)
(* Parts move between the bag, a weapon's three-bit mod mask, a seller, and   *)
(* the ground; attaching is irreversible (only Load restores an earlier       *)
(* snapshot). Mending raises a weapon's condition, keeps the target's parts,  *)
(* and consumes the donor (moving the donor's parts to lost_parts and taking  *)
(* the donor out of the hand). Saving snapshots everything together, and      *)
(* dying/loading restores the snapshot.                                       *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    BagCap,  \* maximum number of rows in the bag (weapons + distinct part stacks)
    Change   \* set of rules left out; {} for the real ones

Has(rule) == rule \in Change
Weapons == {1, 2}
Slots == {1, 2}
Places == {"bag", "seller", "ground", "gone"}
TotalParts == [s \in Slots |-> IF s = 1 THEN 2 ELSE 1]

Bit(s) == IF s = 1 THEN 1 ELSE 2
SlotOn(m, s) == (m \div Bit(s)) % 2 = 1
SetSlot(m, s) == IF SlotOn(m, s) THEN m ELSE m + Bit(s)

VARIABLES
    wloc,       \* [Weapons -> Places]
    wmods,      \* [Weapons -> 0..7]
    wcond,      \* [Weapons -> 1..2] (1 = worn, 2 = whole)
    hand,       \* subset of Weapons currently held
    pbag,       \* [Slots -> Nat]
    pseller,    \* [Slots -> Nat]
    pground,    \* [Slots -> Nat]
    lost_parts, \* [Slots -> Nat] parts intentionally consumed with mend donors
    saved       \* <<>> or snapshot record

vars == <<wloc, wmods, wcond, hand, pbag, pseller, pground, lost_parts, saved>>

BagRows ==
    Cardinality({w \in Weapons : wloc[w] = "bag"})
    + Cardinality({s \in Slots : pbag[s] > 0})

CanAddPart(s) ==
    IF pbag[s] > 0 THEN TRUE ELSE BagRows < BagCap

Init ==
    /\ wloc = [w \in Weapons |-> "bag"]
    /\ wmods = [w \in Weapons |-> 0]
    /\ wcond = [w \in Weapons |-> IF w = 1 THEN 1 ELSE 2]
    /\ hand = {}
    /\ pbag = [s \in Slots |-> IF s = 1 THEN 1 ELSE 0]
    /\ pseller = [s \in Slots |-> 1]
    /\ pground = [s \in Slots |-> 0]
    /\ lost_parts = [s \in Slots |-> 0]
    /\ saved = <<>>

Attach(w, s) ==
    /\ wloc[w] = "bag"
    /\ pbag[s] > 0
    /\ (Has("attach checks slot free") \/ ~SlotOn(wmods[w], s))
    /\ wmods' = [wmods EXCEPT ![w] = SetSlot(@, s)]
    /\ pbag' = IF Has("attach consumes part") THEN pbag ELSE [pbag EXCEPT ![s] = @ - 1]
    /\ UNCHANGED <<wloc, wcond, hand, pseller, pground, lost_parts, saved>>

Mend(target, donor) ==
    /\ target # donor
    /\ wloc[target] = "bag"
    /\ wloc[donor] = "bag"
    /\ wcond[target] < 2
    /\ wcond' = [wcond EXCEPT ![target] = 2]
    /\ wloc' = [wloc EXCEPT ![donor] = "gone"]
    /\ wmods' =
        IF Has("mend keeps target mods")
        THEN [wmods EXCEPT ![target] = wmods[donor], ![donor] = 0]
        ELSE [wmods EXCEPT ![donor] = 0]
    /\ lost_parts' =
        [s \in Slots |-> lost_parts[s] + (IF SlotOn(wmods[donor], s) THEN 1 ELSE 0)]
    /\ hand' = IF Has("mend drops donor from hand") THEN hand ELSE hand \ {donor}
    /\ UNCHANGED <<pbag, pseller, pground, saved>>

Equip(w) ==
    /\ wloc[w] = "bag"
    /\ w \notin hand
    /\ hand' = IF Has("equip swaps hand") THEN hand \cup {w} ELSE {w}
    /\ UNCHANGED <<wloc, wmods, wcond, pbag, pseller, pground, lost_parts, saved>>

Unequip(w) ==
    /\ w \in hand
    /\ hand' = hand \ {w}
    /\ UNCHANGED <<wloc, wmods, wcond, pbag, pseller, pground, lost_parts, saved>>

DropWeapon(w) ==
    /\ wloc[w] = "bag"
    /\ wloc' = [wloc EXCEPT ![w] = "ground"]
    /\ wmods' = IF Has("drop keeps mods") THEN [wmods EXCEPT ![w] = 0] ELSE wmods
    /\ hand' = hand \ {w}
    /\ UNCHANGED <<wcond, pbag, pseller, pground, lost_parts, saved>>

TakeWeapon(w) ==
    /\ wloc[w] = "ground"
    /\ (Has("take checks bag room") \/ BagRows < BagCap)
    /\ wloc' = [wloc EXCEPT ![w] = "bag"]
    /\ UNCHANGED <<wmods, wcond, hand, pbag, pseller, pground, lost_parts, saved>>

SellWeapon(w) ==
    /\ wloc[w] = "bag"
    /\ wloc' = [wloc EXCEPT ![w] = "seller"]
    /\ wmods' = IF Has("sell keeps mods") THEN [wmods EXCEPT ![w] = 0] ELSE wmods
    /\ hand' = hand \ {w}
    /\ UNCHANGED <<wcond, pbag, pseller, pground, lost_parts, saved>>

BuyWeapon(w) ==
    /\ wloc[w] = "seller"
    /\ BagRows < BagCap
    /\ wloc' = [wloc EXCEPT ![w] = "bag"]
    /\ UNCHANGED <<wmods, wcond, hand, pbag, pseller, pground, lost_parts, saved>>

DropPart(s) ==
    /\ pbag[s] > 0
    /\ pbag' = [pbag EXCEPT ![s] = @ - 1]
    /\ pground' = [pground EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, wmods, wcond, hand, pseller, lost_parts, saved>>

TakePart(s) ==
    /\ pground[s] > 0
    /\ (Has("take checks bag room") \/ CanAddPart(s))
    /\ pground' = [pground EXCEPT ![s] = @ - 1]
    /\ pbag' = [pbag EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, wmods, wcond, hand, pseller, lost_parts, saved>>

SellPart(s) ==
    /\ pbag[s] > 0
    /\ pbag' = [pbag EXCEPT ![s] = @ - 1]
    /\ pseller' = [pseller EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, wmods, wcond, hand, pground, lost_parts, saved>>

BuyPart(s) ==
    /\ pseller[s] > 0
    /\ CanAddPart(s)
    /\ pseller' = [pseller EXCEPT ![s] = @ - 1]
    /\ pbag' = [pbag EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, wmods, wcond, hand, pground, lost_parts, saved>>

Save ==
    /\ saved = <<>>
    /\ saved' = <<[
        wloc |-> wloc,
        wmods |-> IF Has("save keeps weapon mods") THEN [w \in Weapons |-> 0] ELSE wmods,
        wcond |-> wcond,
        hand |-> hand,
        pbag |-> pbag,
        pseller |-> pseller,
        pground |-> pground,
        lost_parts |-> lost_parts
       ]>>
    /\ UNCHANGED <<wloc, wmods, wcond, hand, pbag, pseller, pground, lost_parts>>

Load == \* player dies and is taken back to the saved state
    /\ saved # <<>>
    /\ wloc' = saved[1].wloc
    /\ wmods' = saved[1].wmods
    /\ wcond' = saved[1].wcond
    /\ hand' = saved[1].hand
    /\ pbag' = saved[1].pbag
    /\ pseller' = saved[1].pseller
    /\ pground' = saved[1].pground
    /\ lost_parts' = saved[1].lost_parts
    /\ UNCHANGED saved

Next ==
    \/ Save
    \/ Load
    \/ \E w \in Weapons, s \in Slots : Attach(w, s)
    \/ \E t, d \in Weapons : Mend(t, d)
    \/ \E w \in Weapons : Equip(w) \/ Unequip(w) \/ DropWeapon(w) \/ TakeWeapon(w) \/ SellWeapon(w) \/ BuyWeapon(w)
    \/ \E s \in Slots : DropPart(s) \/ TakePart(s) \/ SellPart(s) \/ BuyPart(s)

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
TypeOK ==
    /\ wloc \in [Weapons -> Places]
    /\ wmods \in [Weapons -> 0..7]
    /\ wcond \in [Weapons -> 1..2]
    /\ hand \subseteq Weapons
    /\ \A s \in Slots : pbag[s] \in Nat /\ pseller[s] \in Nat /\ pground[s] \in Nat /\ lost_parts[s] \in Nat

HandInBag == \A w \in hand : wloc[w] = "bag"

ModsValid == \A w \in Weapons : wmods[w] \in 0..3

BagFits == BagRows <= BagCap

OneInHand == Cardinality(hand) <= 1

Conservation ==
    \A s \in Slots :
        pbag[s] + pseller[s] + pground[s] + lost_parts[s]
        + Cardinality({w \in Weapons : SlotOn(wmods[w], s)})
        = TotalParts[s]
=============================================================================
