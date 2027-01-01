# Hands in first person

Written before the code (28th, 05:30); the column "measured" is filled in afterwards.

**What the game has.** A skeleton of its own for the player's own eyes (`_1stperson\skeleton.nif`, its camera is the bone the hands hang from) and 429
movements for it, for each hold (`1hp`, `2hr`, `2ha`, `2hh`, `2hl`, `1hm`, `2hm`, `h2h`, `1gt`, `1md`, `1lm`): aim, aim through the sights, attack,
take out, put away, reload, block, walk. The hands have models for it beside the usual ones (`...1st.nif`). NVForever (`fnv-actor`, `first_person.rs`)
puts the arms together so: the skeleton for first person, those hands, and of what is worn only the shapes named `Arms...`; where a dress has none, the
triangles that hang mostly on bones of an arm. No head, no hair, no legs, no other armour. We do the same through it.

**Which arms.** Both, with the skin and the sex of the player and the sleeves of what is worn: they are made beside each body for the player that the
disc has anyway (8 looks, each with every armour), so that sleeves cost nothing in memory that one plain sleeve would not cost too.

**Which movements.** Measured in the game's files, in units of the eyes (right, ahead, up):

| Hold | Weapon | What moves |
|---|---|---|
| pistol | 8.3, 26.8, -10.4; through the sights 0, 31.5, -9.8 | aim stands still; a shot is a push back of 6 units |
| rifle | 6.8, 19.2, -14.1; sights 0, 9.4, -9.9 | the same; after a shot the hand works the bolt (1.33 s) |
| repeater | 6.1, 18.5, -13.6 | the same |
| blade, long blade, fists | 8.5, 26.8, -13.5; -9.9, 22.8, -20.9; hands 15, 28.7, -14 | the blow is a movement of its own |

Walking sways them by half a unit; our weapon sways, is raised, kicks and dips for reloading already. So the first step needs no movement but one pose for
each hold and one through its sights: the arms are hung on the weapon that we show, at the bone `Weapon` of the pose, and follow whatever it does.
Take out and put away cost nothing so. Reloading and blows need clips of their own (steps 2 and 3). The bolt is left out.

**What it costs.**

| | predicted | measured |
|---|---|---|
| triangles | 350 | 264 |
| bones | 36 | 28 |
| file in memory, KiB (sheet 128x64: 9 of them; made: 64x64, 5) | 40 | 25 to 28, by dress |
| packets and points for drawing, KiB | 0: the place of the body, that is never seen together with the hands | about 8 to 12: packets that never change are made for each body |
| graphics memory, KiB | 9 | 5 |
| disc, KiB | 40 for each look and dress | 25 to 28: 1.2 MB for each look, 10 MB in all |
| EE, ms a picture | 0.4 (an actor of 1,200 triangles takes 1.1) | not measured alone; the worst picture of the town took 35.0 ms, without arms 34.4 |
| free outdoors at the least, KiB (floor 2,560) | 2,615 | 2,568; without arms 2,603 |

**Switch.** `HANDS` in the options of the converter's `opening`: without it the files are what they were, and the runtime, which finds no hands behind the
body, does what it did.

## What came of it

**There:** both arms with the sleeves and the skin of the player, with pistols, rifles, repeaters, blades, clubs, fists, what is thrown and what is laid: standing,
in the sights, shooting, striking, going up. A pose for each kind of weapon and one more through the sights of the three kinds of guns: 13, where one second of a
single animation is one pose. Heavy weapons have a pose each too, but none is met in the opening, and nobody has looked at one.

**Guns** stay where they were on the line of sight, and the arms follow the weapon. At the hip rifles are 3.5 units lower than before, as else the elbows stood in the picture.
**All else** is now held as the game holds it, arms and weapon together, and moves with the blow that we had.

**Not there:** reloading has no movement of the hands: gun and arms go down for as long as it takes and come up again (before, the gun alone was tilted; with hands on it the
elbow stood in the picture). The game has clips for it; what they would cost was not measured.
The bolt of a rifle does not move. Walking sways arms and weapon together, by our own movement.

**Memory.** At first 2,557 KiB were left, 3 too few. The engine looked for the console's memory in steps of 16 KiB and left the rest unused; with steps of 1 (`runtime/ee/region.cpp`) it has 11 KiB more.

**In PCSX2**, all errands of the town: one picture late with arms and one without, both at errand 93, and the same digest. All errands of the raid: none late, with or without.
