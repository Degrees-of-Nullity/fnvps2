# Story file, version 18 (`*.story`)

Quests, talk, people, belongings and their scripts: everything the rules of play need to know and that never changes. Little-endian.
The structs are those of `runtime/story/file.h`, which is the reference for every field; this page says what holds between them.
Read by `runtime/story`, written with `converter/crates/story`, checked by `story::check` before anything uses it.

| Offset | Type | Header (400 bytes) |
|---|---|---|
| 0 | char[4] | `STRY` |
| 4 | u32 | version, 18 |
| 8 | u32 | bytes of the story; behind it a table for aimed fire may follow (`aim.md`) |
| 12 | u32 | number of variables of all instances together, and behind them those of results (of a terminal) that use some of their own |
| 16 | u32 x 2, 48 times | offset and number of entries of each table, in the order of `story::Table` |

**Forms.** Everything that scripts can name is a form: a place in the table of forms, u16, 0 for none. Its entry has the number it had
where it was made, its kind, and its place in the table of that kind. The entry there names the form again. Something that is mentioned
but not part of this file has the kind `OTHER`: calls on it do nothing. Several entries may have one number: people of one kind who are not
alike. Scripts take them for the same.

**Texts** are places in a table of offsets into the letters: Windows-1252, ended by 0. Text 0 is empty.

**Notes** have no table: the place in their entry is the text of what the note says, with its name in the first line, or 0.

**Links** are one long list of u16 where the other tables have their lists: a first place and a number. Belongings are pairs in it, a form
and how many. The links of a line follow each other: topics offered next, topics learned, lines that may follow, topics whose lines it
answers.

**Regions** and **reputations** have no table. The place in the entry of a region is one in the links: there stand its world, how many rings, and of each ring how many
corners and then their x and y, each a float in two halves, the lower first. The place in the entry of a reputation is the most that there can be of it.

**What lies about** and can be taken, but is a part of the picture of its room or square, has the flag 64 and stands in the table `LOOSE`: places in the table of placed
things, u16, in the order of the numbers that the files give them, as in the room's file (`room.md`). So both lists are gone through once, side by side.

**Who has nothing to say**, as most animals, has the flag 128: no line of the first topic of a talk could ever be theirs, whatever happens, and no script of theirs waits to be used. Nothing
is offered to who looks at them.

**Placed things** stand at `at`, turned by `turn` about x, y, z: the matrix is Rx(-x) Ry(-y) Rz(-z) on column vectors, so `yaw` counts clockwise
from +y. What the player looks at is the box about `middle` whose corners are `size` away
(0: it cannot be looked at), in the directions of the thing itself. `shape` says which way the corner lies: 1 + 17 a + b, where the corner is a x 90/14 degrees from
upright and b x 90/16 degrees around from x; 0: not known, a cube. By kind, `half`, `yaw` and `count` mean:

| Kind | `half` | `yaw` | `count` |
|---|---|---|---|
| area that notices who is inside; with a `size` it is seen as well, a trap | half its sides | | |
| door with a place behind it (`other`) | where one arrives there | which way one looks then | |
| furniture | where the origin of its user is; seat heights are in it | which way the user looks | 1 one sits, 2 one lies, 0 neither |
| item | | | how many |

A door is there twice, once on each side. With the flag 256 both have one lock: each has the other as its `link`, and scripts are not told of that
link. The converter writes it for all doors but those whose two sides have a lock each in the game's files.

**Sights** move the player's eyes while a script has them do a package: lying, sitting up, standing up. Those of one package follow each
other, each with `points` places of the eyes at `rate` a second: x to the right of the feet and y ahead in 1/16 unit, and the turn from the
player's axes (x right, y ahead, z up) to the eyes' as x y z w times 32,767. One with `again` begins again until the package is taken away
or changed. Every other one is seen to its end, also when the package is taken away meanwhile. The last one's end stays as long as the
package does. After that the player looks on from there.

**Weapons** and **ammo** say what an item does in a fight, beyond what its entry among the items says (damage, rounds, seconds between two
shots, what it is loaded with). Every item that is a weapon has one entry, in the order of the items' forms; of ammo only what changes something.
How people are noticed: the settings from `NOTICE_BASE` to `NOTICE_SILENT` are those of NVForever's `detection.rs` in its order, `SNEAK_SPEED` is the share of the speed
that is left to who crouches. A person's flags 8 and 16 say that their steps are loud or silent, an item's `body` that it is worn on the chest and is light (1),
medium (2) or heavy (3), a weapon's `sound` how far it is heard: 0 not, 1 loud, 2 normal, 3 silent. `Weapon::flags` bits `4..=5` carry `OnHit` (0 normal, 1 dismember, 2 explode, 3 neither). `least` and `most` (version 15) are the
distances between which whoever has the weapon as a part of the body uses it; `most` 0: as far as one likes. The `range` of a gun whose shot bursts is no longer than `most`.

A weapon's `part` is what is seen of it, among the first parts of every cast's models (`cast.md`). Reach is in hundredths of the settings' `REACH`, chance and skill as in the settings. The fists are an item too, `FISTS` among the known
forms: who has nothing else fights with them, creatures with what their person says (`damage`, `reach`, and `strikes` and `pause`, in 1/100
second: from the beginning of a blow until it lands, and until the next one may begin; 0: not known). What is worn takes `armour` tenths
off every hit and `seconds` percent of it. A person's `experience` is what their death is worth, `alarm` how near they let a stranger come.

**Places** (since version 18). What is worn (kind 2) covers places on the body, one bit each in `slots` (u32, the last field of an item, 44 bytes): 0 head,
1 hair, 2 upper body, 3 left hand, 4 right hand, 5 weapon, 6 the device on the arm, 7 back, 8 necklace, 9 headband, 10 hat, 11 glasses, 12 nose ring,
13 earrings, 14 mask, 15 choker, 16 mouth, 17 to 19 additions to the body. Every place stays its own: putting a thing on takes off only what shares a
place with it, so a hat and a coat are worn together. Before, the twenty were folded into eight bits (`slots | slots >> 8 | slots >> 16`) and the hat
fell on the upper body. Nothing above bit 19 is in a file: the converter cuts it off, `check` refuses it. With a head come off all that is worn on it,
unless it covers the upper body too, as a suit with a hood. A save keeps for each thing only whether it is worn and never the places, so the save itself needs
no new version for this. A save that was made with a file of version 17 is not read all the same: a save holds the sum of its story file and the number of bytes
of its state, and both are others now (the state is 144 bytes larger, `WORN_MOST` 30 for 18). On the card it is named a save of another version.

**Who sells** what: `ShowBarterMenu` on somebody opens the page of trading. A person's `deals_in` and an item's `sold_as` have one bit for each kind of goods
(`SoldAs`): a seller shows what has one of theirs, the player can sell whatever has any. 0: nobody buys or sells it, as keys and the money; 0x8000 (`NEEDED`): a task needs it, so it is
not sold, put down or put anywhere either, and weighs nothing. `other` of somebody placed is the
chest with their goods, which may stand in no place of the disc; 0: they sell what they carry. A chest whose kind has the flag 4 holds what it held in the beginning again when the days
that have passed become a multiple of 7, or one of 7 and 3. Prices follow the settings `BUY_BASE` to `SELL_PER_SKILL`.

**Locks.** What has the flag 8 is locked in the beginning. `lock` is how hard: 0, 25, 50, 75 or 100, of which the player needs as much of the skill (`story/lock.h`), or 255: only a key helps.
`key` is the item that opens it for good, or 0 (of a person: a `THING` with what is found on them besides once they are dead, or 0; of a bed: the kind of person or the faction whose it is, or 0: anybody's). Both sides of a door with one lock have the same. `PICKED` among the settings is the experience for the five kinds of locks, `PIN` among the known forms what they are
picked with.

**Terminals** are used like anything else, but have in `other` the message that is their page, and in `lock` how much of the other skill lets one in. When a **button** is pressed, `does` runs with the
terminal as its own form, and then the message `then` is shown, for the same terminal. The converter writes a button that leaves, and one that leads back from every answer.

**Doses** (since version 16 with any value) are what an aid (an item of kind 3) does to an actor value, when the condition holds as it is taken: `amount` in each of so many `seconds`, or once. `how` has a bit each for:
1 lent for these seconds and then given back, 2 taken instead of given, 4 whatever the skill, 8 the limbs too (a sixth each; all of it if `value` is itself a limb), 16 changes nothing and counts how often it was taken. The item has a run of
them and says whose skill makes it more: 1 food, 2 medicine. What changes only radiation, hunger, thirst or sleep is not in the file. **Values** have names for all that doses change, too.

The settings `FALL_FROM` to `FALL_TIMES` are of falls: what is deeper than the first, to the power of the second, times the third, is the health lost.

**Habits** are what is missing to who needs an aid: a run of doses, each lent, for as long as one has the habit and nothing works of an item that brings it. An item names the one that it can bring in `habit` (its row,
plus 1), and how likely in `chance`, in percent each time; if it has a dose that counts, then by one percent for each that the count is above the setting `HABIT_FROM`. The function `RemoveSpell` cures.

**Wear**, in the order of the items, says how a thing is worn out: `health` points when it is new; of a weapon, `costs.plus` points for each shot, and each blow that lands; of clothes, which part they cover (1 head, 2 trunk). A row with
`health` 0 is of rounds: they multiply and add to what a shot costs. What has no row stays as it is. The setting `ARMOUR_WEARS` is the part of a hit, up to what the armour stops, that clothes lose.

The setting `SACK` is the part, among the first of every cast's models, of the small bag that stands for what the player puts down; 65535: there is none, and only its name is seen.

**Odds** are what a perk does at one point of the rules: sets, adds or multiplies, with every weapon, with those of some skills (a bit each from actor value 32 on), or with those of a list.
Points have the game's numbers; those that the engine does not ask for are in the file too, so that a page can say what is missing. `Perk::asked` counts the conditions and scripts that ask for it.
`mine` and `whom` are conditions, or 0: the first is asked of the player, the second of whom the hit is for; where there is nobody, an odd with `whom` does not count. Point 255 stands for an entry that asks
for something the engine does not know: it changes nothing and is only counted.

**Perks** with the flag 4 can be chosen at a new level from `level` on, if `condition` holds for the player. Of a perk with ranks each rank is an entry of its own, with the same number as the first; `next` names the
one that follows. Only the highest rank that one has counts, with its effects and its odds. `quest` and `stage`: set when this rank is gained. The bits 5 to 7 of a person's flags are its kind of creature.

**Recipes** say what one can make of something. `ShowRecipeMenu` with a category opens the page of all whose `category` or `subcategory` it is and whose
condition holds for the player, in the order of the file: a converter sorts them by name. The pairs in the links are first what one making takes,
then what it gives; an item may be named twice and counts twice. `skill` is an actor value of which the player needs `level`. Only recipes of
items are in the file: one that gives a list by level or a note is left out.

What must hold besides (`check` refuses the file otherwise):

- code 0 is an empty piece; variables of the instances follow each other in the order of the instances;
- further entries of one stage follow the first and have `STAGE_CONTINUES`; the lines of a topic are in `ORDER`, the most important quest's first;
- a thing that is switched on and off with another stands behind it; the player is the first person among what is placed.

`FORMS` sorts nothing, but the engine goes through quests, scripts and placed things in the order of the file, and scripts can tell:
a converter writes quests by their number, instances of quests first, then those of placed things by their number, then those of things carried.

**Manners** say how somebody fights besides, one entry for each person in the same order: how likely they guard themselves (percent; the first when a blow is on its way to them, the
second otherwise) and for how long, whether they throw what bursts, how likely (percent)
they look for cover when they shoot, and how long they stay behind it and out of it (tenths of a second, the least and the most of each). Nobody of the kind creature guards or takes cover.

**Throws** say how a weapon flies that leaves the hand, in the order of the items' forms: its `way` (hits like a shot, bursts at what it meets, rolls or jumps until its fuse is over,
or waits until somebody is `near`), whether it can be taken up again (1) and goes farther when one draws back longer (2), and the blast: damage, radius, force and how far it is heard.
A weapon of the kinds 9 to 11 without an entry cannot be thrown; one of the kinds 4 to 8 with an entry (version 15) shoots what the entry says, and it always bursts where it hits. The settings from `GUARD_STOPS` on belong to both, but for the last six, `FRIEND_HIT_LASTS` to `ALLY_HITS_CALM`: how many hits by a friend are let pass (version 14; 1000: any number).

A point on the way of a patrol (a package of kind 13; `link` is the next point) may own a script too: its blocks of `ON_PACKAGE_DONE` run at every arrival on
patrol, for whoever arrives, and not for the point.

## Code

Scripts and conditions are compiled on the PC to words of 32 bits: the operation in the low 8 (`story::Op`), a signed operand in the
upper 24. There is a stack of 16 numbers (f32). A form on the stack is its place in the table.

| Operation | |
|---|---|
| `NUMBER` `INT` `SELF` `TARGET` | push: from the table of numbers, the operand, who the code runs for, with whom |
| `GET` `GET_OWN` `GET_OF` `GET_GLOBAL` | push a variable: of the whole story, its own script's, of the form taken from the stack, a global |
| `SET` ... | the same, take the value; for `SET_OF` the form lies below it |
| `WHOLE` | cuts off what is behind the point, before a whole variable is set |
| `ADD` to `OR` | take two (`NEG`, `NOT` one), push one. Yes is 1, no is 0; both sides of `AND` and `OR` are always worked out; by 0 is divided as by 1 |
| `JUMP` `JUMP_IF_NOT` | to a place in the code |
| `CALL` | function, number of arguments (4 bits), and whether the one it is called on lies below them. Pushes its result |
| `POP` `END` | |

A piece ends at the first `END`. **Jumps only go on, and only where the stack is empty.** So the code is one sum of straight pieces:
one pass over it finds the depth of the stack everywhere, and no run takes more steps than there are words. A jump to the `END` leaves
nothing on the stack, whatever the straight way there leaves: the result is 0, so a condition can stop at the first part that fails. A script that could run for
ever cannot be written; the original game's language has none either.

Functions are named in `runtime/story/functions.def` with the fewest and most arguments; their numbers are their order. What the
engine does not have becomes `Unknown`, with its name as the only argument, a text: it returns 0. `playcheck tries` says which were called. What has no meaning on a
console becomes `Ignored`.

`SwapTexture` names a picture in the original. Here its one argument is a number: 0 for the model's own, up to 7 for the others that scripts give this
reference. The cast (cast.md) has one part for each, one after the other, and the state of the reference says which is drawn. Only what is of type 0 can have them.

## The state

What changes while playing is one block of memory (`story::State`, sized by the file) without pointers. It is the saved game.
It carries the size and the number of bytes of the story it belongs to.
