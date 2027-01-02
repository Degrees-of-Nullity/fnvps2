----------------------------- MODULE WeaponParts -----------------------------
(* Conservation of weapon parts (docs/invariants.md, chapter 62, law 62.8).  *)
(* Parts move between the bag, a weapon's three-bit mod mask, a seller, and   *)
(* the ground; a weapon may also be held in hand. Saving snapshots everything *)
(* together, and dying/loading restores the snapshot.                         *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    BagCap,  \* maximum number of rows in the bag (weapons + distinct part stacks)
    Change   \* set of rules left out; {} for the real ones

Has(rule) == rule \in Change
Weapons == {1, 2}
Slots == {1, 2}
Places == {"bag", "seller", "ground"}
TotalParts == [s \in Slots |-> IF s = 1 THEN 2 ELSE 1]

Bit(s) == IF s = 1 THEN 1 ELSE 2
SlotOn(m, s) == (m \div Bit(s)) % 2 = 1
SetSlot(m, s) == IF SlotOn(m, s) THEN m ELSE m + Bit(s)
ClearSlot(m, s) == IF SlotOn(m, s) THEN m - Bit(s) ELSE m

VARIABLES
    wloc,     \* [Weapons -> Places]
    wmods,    \* [Weapons -> 0..7]
    hand,     \* subset of Weapons currently held
    pbag,     \* [Slots -> Nat]
    pseller,  \* [Slots -> Nat]
    pground,  \* [Slots -> Nat]
    saved     \* <<>> or snapshot record

vars == <<wloc, wmods, hand, pbag, pseller, pground, saved>>

BagRows ==
    Cardinality({w \in Weapons : wloc[w] = "bag"})
    + Cardinality({s \in Slots : pbag[s] > 0})

CanAddPart(s) ==
    IF pbag[s] > 0 THEN TRUE ELSE BagRows < BagCap

Init ==
    /\ wloc = [w \in Weapons |-> "bag"]
    /\ wmods = [w \in Weapons |-> 0]
    /\ hand = {}
    /\ pbag = [s \in Slots |-> IF s = 1 THEN 1 ELSE 0]
    /\ pseller = [s \in Slots |-> 1]
    /\ pground = [s \in Slots |-> 0]
    /\ saved = <<>>

Attach(w, s) ==
    /\ wloc[w] = "bag"
    /\ pbag[s] > 0
    /\ (Has("attach checks slot free") \/ ~SlotOn(wmods[w], s))
    /\ wmods' = [wmods EXCEPT ![w] = SetSlot(@, s)]
    /\ pbag' = IF Has("attach consumes part") THEN pbag ELSE [pbag EXCEPT ![s] = @ - 1]
    /\ UNCHANGED <<wloc, hand, pseller, pground, saved>>

Detach(w, s) ==
    /\ wloc[w] = "bag"
    /\ SlotOn(wmods[w], s)
    /\ (Has("detach checks bag room") \/ CanAddPart(s))
    /\ wmods' = [wmods EXCEPT ![w] = ClearSlot(@, s)]
    /\ pbag' = [pbag EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, hand, pseller, pground, saved>>

Equip(w) ==
    /\ wloc[w] = "bag"
    /\ w \notin hand
    /\ hand' = IF Has("equip swaps hand") THEN hand \cup {w} ELSE {w}
    /\ UNCHANGED <<wloc, wmods, pbag, pseller, pground, saved>>

Unequip(w) ==
    /\ w \in hand
    /\ hand' = hand \ {w}
    /\ UNCHANGED <<wloc, wmods, pbag, pseller, pground, saved>>

DropWeapon(w) ==
    /\ wloc[w] = "bag"
    /\ wloc' = [wloc EXCEPT ![w] = "ground"]
    /\ wmods' = IF Has("drop keeps mods") THEN [wmods EXCEPT ![w] = 0] ELSE wmods
    /\ hand' = hand \ {w}
    /\ UNCHANGED <<pbag, pseller, pground, saved>>

TakeWeapon(w) ==
    /\ wloc[w] = "ground"
    /\ BagRows < BagCap
    /\ wloc' = [wloc EXCEPT ![w] = "bag"]
    /\ UNCHANGED <<wmods, hand, pbag, pseller, pground, saved>>

SellWeapon(w) ==
    /\ wloc[w] = "bag"
    /\ wloc' = [wloc EXCEPT ![w] = "seller"]
    /\ wmods' = IF Has("sell keeps mods") THEN [wmods EXCEPT ![w] = 0] ELSE wmods
    /\ hand' = hand \ {w}
    /\ UNCHANGED <<pbag, pseller, pground, saved>>

BuyWeapon(w) ==
    /\ wloc[w] = "seller"
    /\ BagRows < BagCap
    /\ wloc' = [wloc EXCEPT ![w] = "bag"]
    /\ UNCHANGED <<wmods, hand, pbag, pseller, pground, saved>>

DropPart(s) ==
    /\ pbag[s] > 0
    /\ pbag' = [pbag EXCEPT ![s] = @ - 1]
    /\ pground' = [pground EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, wmods, hand, pseller, saved>>

TakePart(s) ==
    /\ pground[s] > 0
    /\ CanAddPart(s)
    /\ pground' = [pground EXCEPT ![s] = @ - 1]
    /\ pbag' = [pbag EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, wmods, hand, pseller, saved>>

SellPart(s) ==
    /\ pbag[s] > 0
    /\ pbag' = [pbag EXCEPT ![s] = @ - 1]
    /\ pseller' = [pseller EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, wmods, hand, pground, saved>>

BuyPart(s) ==
    /\ pseller[s] > 0
    /\ CanAddPart(s)
    /\ pseller' = [pseller EXCEPT ![s] = @ - 1]
    /\ pbag' = [pbag EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<wloc, wmods, hand, pground, saved>>

Save ==
    /\ saved = <<>>
    /\ saved' = <<[
        wloc |-> wloc,
        wmods |-> IF Has("save keeps weapon mods") THEN [w \in Weapons |-> 0] ELSE wmods,
        hand |-> hand,
        pbag |-> pbag,
        pseller |-> pseller,
        pground |-> pground
       ]>>
    /\ UNCHANGED <<wloc, wmods, hand, pbag, pseller, pground>>

Load == \* player dies and is taken back to the saved state
    /\ saved # <<>>
    /\ wloc' = saved[1].wloc
    /\ wmods' = saved[1].wmods
    /\ hand' = saved[1].hand
    /\ pbag' = saved[1].pbag
    /\ pseller' = saved[1].pseller
    /\ pground' = saved[1].pground
    /\ UNCHANGED saved

Next ==
    \/ Save
    \/ Load
    \/ \E w \in Weapons, s \in Slots : Attach(w, s) \/ Detach(w, s)
    \/ \E w \in Weapons : Equip(w) \/ Unequip(w) \/ DropWeapon(w) \/ TakeWeapon(w) \/ SellWeapon(w) \/ BuyWeapon(w)
    \/ \E s \in Slots : DropPart(s) \/ TakePart(s) \/ SellPart(s) \/ BuyPart(s)

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
TypeOK ==
    /\ wloc \in [Weapons -> Places]
    /\ wmods \in [Weapons -> 0..7]
    /\ hand \subseteq Weapons
    /\ \A s \in Slots : pbag[s] \in Nat /\ pseller[s] \in Nat /\ pground[s] \in Nat
    /\ \A w \in hand : wloc[w] = "bag"

ModsValid == \A w \in Weapons : wmods[w] \in 0..3

BagFits == BagRows <= BagCap

OneInHand == Cardinality(hand) <= 1

Conservation ==
    \A s \in Slots :
        pbag[s] + pseller[s] + pground[s]
        + Cardinality({w \in Weapons : SlotOn(wmods[w], s)})
        = TotalParts[s]
=============================================================================
