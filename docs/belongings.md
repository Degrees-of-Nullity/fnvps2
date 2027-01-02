# Belongings: taking, trading, reading, and what the numbers of a character do

Four pieces of work after `town.md`. Each has its plan first, written before its code; what came of it stands below the plan.

## 1. Things that lie about (plan, 2026-12-24)
505 of the 660 things to take are part of a room's picture. They stay there. Three facts make that enough:
- Every triangle is sent with three corners of its own, and every corner with an alpha of 128. The GS leaves out what has less than half (opaque and with
  holes) or none (glass, light), and writes no depth for it. **So a thing is hidden by setting the alpha of its own corners to 0, and back by 128.** That is better than
  drawing corners together: no place changes, no box, nothing has to be kept for the way back, and who comes back to a moment before
  the taking has the thing again without reading the disc.
- The converter knows of every triangle whose it is, up to the moment when they are sorted into batches. It sorts those of one thing side by side within
  a batch: a run is a batch, a first triangle and a number, 4 bytes.
- The story knows what is gone. It is asked again when a room or a piece of the land has come, and when something was taken.

| File | What |
|---|---|
| `room/src/file.rs`, `format/room.md` | `Room::loose`: for each thing its number and its runs. Version 2 of the room's file |
| `convert/src/lib.rs`, `outdoors/src/pieces.rs` | which mesh is whose; what can be taken is never reduced to nothing, and is not solid |
| `gamedata/src/story/make.rs`, `fnvps2/src/opening.rs` | which things these are; those that have a triangle get a flag and stand in the story's table `LOOSE`, by number. Version 6 of the story's file |
| `core/loose.*` | shows or hides one thing: in the vertices of a room, in its packets, or where packets lie in place of vertices |
| `play/play.*` | the cross finds what has the flag; `play_loose` goes through both lists, which have the same order, once |
| `ee/game.cpp` | calls it before a picture when something was taken or another room or piece is drawn |

**Costs, expected:** 8 bytes for a thing and 4 for a run in the room's file: 3 KiB for the fullest room. No triangle or batch more. In time some 10 µs when something
changes, nothing otherwise. A hidden thing still costs VU1 what it did.

**Solids.** The game lets such things be pushed about; whoever walks into a cup is not stopped. Here nothing is pushed, so what can be taken is not solid from the
beginning: one walks through it, shots do too, and nothing invisible is left when it is gone.

**Measured:** `playcheck tries`; vertices of a room and of the land before and after taking, leaving, coming back, loading, dying; `outdoors fades`; time of a
picture, late ones and free memory in PCSX2 on the same errands before and after; the longest `play_loose`.

### What came of it
- Of the 504 things that the conversion would join to a picture, 499 are found in it. Three on the land, 000EE496, 000EE4B0 and 000EEE56, were found until it left out what nobody can see: probably all
  their triangles are among those. The other two, 0010B20F and 0010B74E, are of one kind (0001F21F), and nothing of that kind
  is drawn at all: probably its picture is not read. Nobody has looked further.
- `playcheck tries`: of 660 things to take 650 can be taken (152 before). "Is part of the room" is said of 6 (505 before): the five above, and 00165494, whose own model has nothing to show.
- **Measured in PCSX2 before and after**, the same errands on discs that differ in this and in trading only: no picture late. The most work in one picture went from 11,801 to 11,885 us in
  the doctor's house, from 17,084 to 17,148 on the land, from 11,591 to 11,693 in the saloon: 0.08, 0.06 and 0.10 ms. The first try cost 0.13 in the house: hundreds of things more can be under the cross, and for each
  that was nearer than the last a line was drawn through the room. Now the likeliest is tried first. The longest `play_loose` took 401 us, in one picture after something was taken.
- **Memory:** the table of a piece of the land takes at most 1,592 bytes. With trading, 2,207 KiB are free on the land, 2,590 without both.
- `outdoors fades` and `loads`: of 2,216 walks over borders 95 of 100 change at most 2.09% of the dots, 97.2% of them no more than 3%; before, at most 2.34% and 96.8% of them. The heaviest look has
  14,631 triangles at a border and 16,865 anywhere; before "what is seen from where" it was 18,798 and 19,373.
- What can be taken hides nothing when it is counted what can be seen from where: what lies behind it must be there when it is gone.
- Whose the things are is not asked. Nobody minds when they are taken.

## 2. Trading (plan, 2026-12-24)
`ShowBarterMenu` opens a page of our own, as `ShowRecipeMenu` does. On it one puts a trade together, both ways at once, and agrees to it as a whole: so ten things
at 0.4 each are paid as 4, and what one buys can be paid with what one sells. The rules are NVForever's (`docs/spec-notes/barter-menu.md`, 4, and
`vendor-services.md`, 2):
- *Whose goods.* Those in the seller's chest (XMRC of who stands there). Who has none sells what they carry, but not what they wear or fight with.
- *What is offered.* Of the seller's goods the kinds that the seller deals in; anything of the player's. Never keys, things that a task needs, or the money itself.
- *Prices.* Value times `fBarterBuyBase + skill * fBarterBuyMult / 100`, at least 1, or `fBarterSellBase + ...`, at most 1, then the discount that the script names;
  rounded as there. The four numbers come from the player's copy.
- *Money.* Without enough of it no trade. The seller pays from the chest first, then from the own pocket, and never more than there is: a dearer sale goes
  through at that. What the player pays goes into the chest.
- *Refilled.* At the midnights that begin the days 0 and 3 of a week by `GameDaysPassed`, if the chest's kind is one that refills: then it holds what it held in
  the beginning. NVForever throws the dice of its lists again; here the converter threw them once, for all.

| File | What |
|---|---|
| `gamedata/src/story/{gather,make}.rs` | the chest and what is in it, though it stands in no room of the disc; what a seller deals in; the four numbers |
| `story/src/lib.rs`, `story/file.h` | version 7: `Placed::other` of a person is the chest, `PLACED_REFILLS`; `Item::sold_as` and `Person::deals_in`, one bit for each of eight kinds; four `Setting`s |
| `story/trade.cpp` | goods, price, balance, the trade itself; refilling |
| `story/story.h` | `State::trader`, `discount`: `SAVE_VERSION` 4 |
| `play/menu_trade.cpp` | the page `TRADE`: the player's things and the other's, prices, both purses, what the trade comes to |
| `play/bot.*` | errands `BUY` and `SELL`; `tools/trade.errands` |

**Costs, expected:** 4 bytes for a person, 4 for an item; 8 for the state and 1 KiB for the menus; some KiB of code. No time while the page is closed.

**A trap:** the console's processor cuts where a PC rounds, and a price may lie on a half. So prices are reckoned with `double`, which both do in the same way, rounded to `float`
after each step as a PC would.

**Measured:** all things of both sides counted before and after thousands of random trades; prices against the source of NVForever itself in 10,000 cases (compiled into
a test of `gamedata`); the page under random presses; the two sellers of the opening with the player of code, on the PC and in PCSX2.

### What came of it
- Both people of the opening who trade do: the doctor (10 kinds of goods) and the shop (39 kinds, 965 pieces with the money). Two others have a chest of goods, 00104C6D and 00104C7D; no line of the
  opening leads the first to the page, and the second deals in nothing.
- `tools/trade.errands` sells the doctor two things that lay about, buys one of his, buys five rounds in the shop and sells two of them: 22 of 22 errands, on the PC and in PCSX2 with the same digest.
- Prices are NVForever's in 10,000 trades. One difference is not in the formula: things do not wear out here, so all are sold as new, and NVForever takes 0.07% off a weapon or armour that is as good as new.
- **What it costs.** What is sold can be held, so 13 weapons more have a model in every room: about 380 KiB of each room's memory.
- Not done: a message when a seller has no money left (the page says "all that is there"), the caravan game (`ShowCaravanMenu`), and repairing for money.

## 3. Notes and terminals (plan, 2026-12-24)
- *Notes.* The book has had its page for them since the beginning, but the converter wrote none of their texts: all 15 were empty. A note's row gets its text, with
  its name in the first line. Nothing new in the engine.
- *Terminals.* The opening has two, both of one kind, each beside a chest that its script unlocks. A terminal becomes a message of our box: what it says first, a button for
  each entry, and one of ours to leave. `Button` gets two fields, `does` (the script of the entry, run for the terminal itself) and `then` (the message with what it
  answers; that one has a button back). `Placed.other` of a terminal is its message. Whoever has too little science is told so. The word guessing of the original is
  **left out**: with enough of the skill one is in.
- Cost: 4 bytes for a button (54 of them), some 2 KiB of text. Measured by: the two terminals open their two chests.

### What came of it
- All 15 notes have their name and text. A picture or a recording as a note has only its name.
- Both terminals open their chest: seen on the converted story, with a skill of 24 (refused) and of 25. Their scripts use a variable of their own although no script is around them; such
  variables now lie behind all others.
- Left out: guessing the password, notes that a terminal gives, terminals that open others. The opening has none of the last two. Three people carry a note that nobody can take from them.

## 4. Locks (plan, 2026-12-24)
- `runtime/story/lock.{h,cpp}`: the rules alone, without a page and without a story. Compared with NVForever's `lockpick.rs` in 10,000 random games.
- *File:* `Placed` gets `key` and `lock` (level), 4 bytes for each thing: 80 instead of 76. Both sides of a door with one lock get the same.
- *Story:* `shut` says what is in the way (nothing, the key, the skill, a pin, or only the work), `picked` opens for good and gives the experience. Who has the key opens it by use.
- *Page:* `runtime/play/menu_lock.cpp`, one of the player's own pages, so the world stands still and CIRCLE leaves. The picture is made of plain quads. The stick turns the
  pin, CROSS held turns the lock. A pin leaves the bag only when it breaks. Nothing is saved while the page is open.
- *Kilnlight:* one locked thing and pins; an errand `pick` that does it with buttons.
- Left out: forcing a lock, and that somebody minds.

### What came of it
| In the opening | Level | Opens with |
|---|---|---|
| chest 00105229 | 50 | its key, which lies in the same place, or skill 50 |
| chest 0010873F | 75 | its terminal, or skill 75 |
| chest 001164C0 | 25 | its terminal, or skill 25 |
| chest 0010B2D4, gate 0015EFB7 | 25 | skill 25 |
| doors 00108BC7 and 0010901D | 0 | anybody with a pin; the other sides 0010AEDC and 00108BD6 with them |
| door 00109040 (other side 0010903F) | 255, and the files name no key | only a script |

- Pins lie in seven chests of the opening, 8 in all, and three more on the ground of one place.
- `tools/locks.errands` plays a key, a pin and a door, 25 errands. The player of code learns other skills than this one, so locks from level 25 on are tried in the tests only.
- The file grew by 5 KiB for the placed things and 6 KiB for the texts of notes and terminals. Nothing is worked out while no lock is open.
- A press or a push that is still held when the page comes does nothing until it is let go, nor does a button that is still held after a pin broke.

## 5. Carry weight and falls
Carry capacity is computed in `runtime/story/run.cpp` as `CARRY_BASE + STRENGTH * CARRY_PER_STRENGTH` (`CARRY_WEIGHT`). `Story::burdened` (`runtime/story/trade.cpp`) compares `floorf(carried(who))` against that limit; items marked `NEEDED` and ammo outside hardcore mode weigh zero.

Rather than re-summing every inventory entry each frame, `runtime/play/play.cpp` tracks a `0.5 s` timer (`weighed_in`). When it expires, `g.heavy` is refreshed from `g.story.burdened(player(g))`, and on the rising edge `menus_heavy` queues a single notification (`NOTE_HEAVY`). Movement applies `slowness(g)`, which caps speed to `PLAYER_WALKS / PLAYER_SPEED` without double-slowing the walk toggle or crippled legs. The inventory page displays the same weight and cap via `carry_text` (`runtime/play/menu_book.cpp`).

Falls track their deepest drop from the highest airborne point in `runtime/core/player.cpp`: while grounded, `p.drop > PLAYER_STEP` latches into `p.landed`, resetting `p.drop` and `p.spared`. On landing, `runtime/play/play.cpp` calls `fall_hurts` (`runtime/play/fight.cpp`), which applies `FALL_TIMES * powf(deep - FALL_FROM, FALL_POWER)` for drops deeper than `FALL_FROM`, with no armour reduction. The result is scaled once by `level_of(g, 0, who)` so the difficulty setting governs fall damage too. Deep falls also injure the legs through `runtime/play/limbs.cpp`.

## 6. Quest items
A task-required item carries the static `NEEDED = 0x8000` flag in `Item::sold_as` (`runtime/story/file.h`), assigned at conversion time. `Story::needed` (`runtime/story/trade.cpp`) checks that single bit.

Because the flag is static on the item definition rather than recomputed across quest stages, every player-initiated removal path needs only one guard: `Story::needed` returns zero weight in `weight_of` (`runtime/story/trade.cpp`), barter refuses items with `NEEDED`, `runtime/story/laid.cpp` refuses dropping or placing them into containers, and `runtime/story/wear.cpp` refuses consuming them as repair material. Story scripts remain free to add or remove them through normal script commands. This avoids per-frame quest scans and keeps quest items safe across saves without extra save state.

