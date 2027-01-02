# The interface: what is wrong, and what it should become

A study of 2026-12-24. Nothing in `runtime/` or `converter/` was changed for it. *Tested* means that a small program pressed the pages of the
converted opening (story file 10) on the PC; *read* means that only the code says so. Nobody has seen any of this on a television.

## 1. Making the character

**Both suspicions are right: there are real faults, and the pages also hide what they want.** The order and the rules are the same as
NVForever's (`chargen.rs`, `character-creator.md`): name, looks, 40 points from 1 to 10 with none left, exactly 3 skills, at most 2 traits. A choice
that was kept is there again when its page is opened again: the program saw it for the skills, the code says it for the rest.

**Corrected on 2026-12-25:** F1 to F5, the faults of the interface below, I2 and I3 (laws 9.10 to 9.15 and 21.11). The tables say how it was.

### Faults of behaviour

| | What one does | What comes | What ought to come | Where | |
|---|---|---|---|---|---|
| F1 | At the town's edge one says yes to making oneself anew, and chooses the same again | all 13 skills are 0; before, they were 15 to 30 | the same values as before. The script sets each skill to 0, which in NVForever leaves what attributes and marks give (`revision.rs`) | `story/run.cpp:203`, `Story::set_value` takes `natural` off | tested |
| F2 | One presses CROSS once more than the talk needed, as everybody does | NAME writes "A"; SKILLS turns the first skill over; TRAITS takes the first trait (000ED568) | nothing, as in talk and boxes, which wait 0.2 s | `menu_make.cpp:128` (`name_step`), `:166` (`make_step`): neither looks at `m.since` | tested |
| F3 | One presses START too early | LOOKS and TRAITS are over at once, SKILLS too when 3 are marked, NAME after one letter. Nothing asks, and there is no way back in the house: the machine works once | a question before it is kept | `menu_make.cpp:166` | tested, but not the last half sentence: read |
| F4 | One changes sex or people | nothing to see, neither before nor after: the body is made anew only after START, and one looks out of its eyes | the player, seen from the front, as the choice stands | `menu_make.cpp:171`, `draw_looks`; `ee/game.cpp` `dress` | read |
| F5 | One keeps the looks | the view jumps to level, and who sat stands | nothing moves | `play.cpp:453` calls `put`, which clears all of `g.me` and the seat | read |

The player of code (`bot.cpp`, `on_page`) presses neither too early nor too often, and no list of errands goes to the revision. So no test could find F1 to F3.

### Faults of the interface

| Page | Says what to do? | Why START refuses | What a change does | The way back |
|---|---|---|---|---|
| NAME | the question, and the buttons below | "at least one letter", for 1.6 s | seen at once | none. The original offers a name; ours begins empty |
| LOOKS | the question only | never refuses | **not shown.** 55 % of the page is empty | none |
| ATTRIBUTES | "points left to give" | the same words turn red for 1.6 s. RIGHT at 10 and LEFT at 1 do nothing and say nothing | the text says it; the skills that change are not shown | none |
| SKILLS | the question only. "3 of 3" is small, grey and in the corner | the count turns red | the number goes from 15 to 30 | none |
| TRAITS | the question only | never refuses | the text says it | none |

**SKILLS is most likely what feels broken.** After the doctor's questions it opens with 3 of 3 marked. CROSS on another skill then does nothing
but colour "3 of 3" red for 1.6 s. The rule is right; that one has to be taken off first is said nowhere. CIRCLE does nothing on all five pages.

### What to do, in this order

1. F1: a script's `SetActorValue` on a skill of the player does what NVForever does. Test: the revision with the same choices changes no skill.
2. F2: the five pages hear CROSS and START only after 0.3 s, and only once the button was up. Test: talk hurried into each page changes nothing.
3. F3: START shows what will be kept, "Keep it? CROSS yes, CIRCLE no". CIRCLE puts the page back to how it came.
4. SKILLS, ATTRIBUTES: the title is the order ("Choose 3 skills"), and a refusal says the next step ("3 are chosen. Take one off first.").
5. F4: LOOKS shows the player's body from the front, beside the list. F5: only the body is made anew.
6. The player of code hurries on purpose in one list of errands, and one list goes to the revision.

## 2. What is wrong now

Drawn pages of `playcheck` at 640x448. What was expected was written down before.

| What | Expected | Measured | Good |
|---|---|---|---|
| Small letters: capital, x | | 14 and 10 lines. 24 lines from top to bottom of one is 5 % of the picture | XAG 101: 26 of 1,080, 2.4 % |
| The same as an angle, a capital | | 21 inch at 2.5 m: 14'. 28 inch at 2.5 m: 18'. 14 inch at 2 m: 12' | 18' [German workplace rule] |
| Grey on a page (`QUIET`), worst background | 5 : 1 | 4.9 : 1 | 4.5 [XAG 102] |
| What is out of reach (`FAINT`) | 3 : 1 | **2.6** : 1 | 3 |
| Grey while walking, over a bright window | under 3 | **2.6** below the cross, **1.7** beside health | 4.5 |
| Cream, and red for danger, beside health, over a window | | **3.4** and **1.4** | 4.5 |
| Rules one line high, which flicker | 2 to 4 | 2 on each of the 19 pictures of full pages | 0 |
| Outside the middle 90 % / 85 % | 0 / 10 % | 0 / 8 %: edges only, no words | 0 / no words |
| Covered while walking: the longest note (15), one line said (8), health, rounds, strip, label | 15 % | **26 %** | 12 % |
| The same with a note of one line and nothing said | | about 13 % (counted from the sizes) | 10 % |
| Pictures of things, skills, people | | **0** on all pages | one for what is selected |

So the letters are large enough; what is wrong is what stands behind them, and that there is nothing but letters.

**Presses** (n: rows down to it. A held direction goes 11 rows a second.)

| | Now | Told on the screen? | Better |
|---|---|---|---|
| Heal | 1 (UP) | **no**, only in the README. Nothing happens and nothing is said without a cure | 1, with sign and number when hurt |
| Change the weapon | 1 (left, right) | **no** | 1, the new one's name for 1 s |
| Reload | 1 (SQUARE) | **no**: the number turns red at 0 | 1, sign below the cross |
| Put the weapon away | 1, held | **no** | the same |
| Read the task | 3 (SELECT, R1, R1), 1 when it was open last | R1 yes | 1: SELECT opens at the task while its note shows |
| Put something on | 4 + n | yes | 4 + n, best things first |
| Throw something away | 5 + n | yes | the same |
| Take all from a chest | 3, no question | yes | 2: it closes when empty |
| Trade one thing | 3 + n | yes | the same |
| Save | 4 (START, down, down, CROSS) | yes | the same |

**One button, many meanings.** SQUARE: rub out, throw away, all of a kind, all or none. TRIANGLE: capitals, learn, take all, one less, all. START: pause, done,
agree, close; and nothing at a chest. A player cannot learn that.

**Page by page**, from the 36 pictures of `build/menus` and the 159 of the real story:

| Page | Worst |
|---|---|
| Title, pause, load | a small box over a room; nothing says which game this is |
| Walking | up to six dark boxes that look alike: health does not stand out from what somebody says in passing |
| Talk | good: the face stays free. The list of answers covers 41 % |
| Bag, chest, trade, recipes | long names are cut while half of the page is empty; the only sign for a weapon is a word |
| Tasks, notes | grey letters on brown, three quarters of the page |
| Lock | the one page with a picture, and it is good |
| All | the same box; nothing moves; the signs of the buttons are all of one colour, so CROSS and SQUARE differ by shape only, 7 dots high |

## 3. How others did it

| Game or source | What it teaches |
|---|---|
| [Dawson, GDC 2001](https://www.gamedeveloper.com/art/gdc-2001-what-happend-to-my-colors-) | the worst flicker is a white line one dot high on dark; details under 1.5 dots vanish, in colour under 5; no pure red |
| [Caminos 2004](https://gamedeveloper.com/design/cross-platform-user-interface-development) | words in the middle 85 %; pages, not scrolling; edges around letters; about five things at once; the sign must have the button's colour and shape |
| [Halo 3, draft of the HUD](https://david-candland.squarespace.com/halohud) (shooter) | news stays 1 s and fades in 1.5; moves take at most 0.1 s; at most four lines; what is empty hides |
| [Deus Ex, PS2](https://www.gamespot.com/articles/warren-spector-discusses-deux-ex-ps2/1100-2815816/) (role-playing and shooting) | the PC's interface was thrown away and made anew for the controller † |
| [Kingdom Hearts II](https://en.wikipedia.org/wiki/Kingdom_Hearts_II) (role-playing) | commands below left without a pause; one button for what the moment offers |
| [Resident Evil 4](https://en.wikipedia.org/wiki/Resident_Evil_4) (shooter) | one button that changes with the place; the case shows pictures of things, not names |
| [Metal Gear Solid 3](https://strategywiki.org/wiki/Metal_Gear_Solid_3:_Snake_Eater/Controls) | a tap puts the weapon away and takes it out † |
| [Ratchet & Clank](https://blog.playstation.com/2012/11/05/behind-the-classics-ratchet-clank/) | a ring of eight for weapons; the second game could pause for it † |
| [Final Fantasy XII](https://www.gamerevolution.com/review/37619-final-fantasy-xii-review) (role-playing) | blamed for flipping between pages to compare what one buys with what one has |
| [Dragon Quest VIII](https://www.mobygames.com/game/20096/dragon-quest-viii-journey-of-the-cursed-king/trivia/) (role-playing) | its menus were made anew, with pictures, for the West |
| [The Getaway](https://www.pushsquare.com/16979/late-to-the-party-1-the-getaway-on-playstation-2) | nothing on the screen at all: looks good, plays worse |
| [Jak and Daxter](https://www.gamedeveloper.com/design/postmortem-naughty-dog-s-i-jak-and-daxter-the-precursor-legacy-i-) | loading behind the play instead of a loading page |
| [Killer7](https://gamedeveloper.com/design/thematic-storytelling-through-menu-design) | the menus belong to the story's world |
| [XAG 101](https://learn.microsoft.com/en-us/gaming/accessibility/xbox-accessibility-guidelines/101), [102](https://learn.microsoft.com/en-us/gaming/accessibility/xbox-accessibility-guidelines/102) | the numbers in section 2 |

† seen only as an extract in a search; the page did not open. Sony's own rules for games were not found.

## 4. What the player's own copy holds

| | In the copy | On our disc |
|---|---|---|
| Letters | 8 kinds, 256 signs each, up to 512x512. At equal height no wider than ours: 7.0 to 7.9 units a letter against 8.1 | two heights take 104 to 135 rows of a sheet 512 wide |
| Things | 193 pictures for the 473 things of the opening, 256x256, white with an edge of 8 bits | |
| Attributes, skills | 21, the same kind | |
| Traits, perks | 33, the same kind | the three together, 247 pictures at 80x96 in 4 bits: **926 KiB** in main memory. At 64x64: 494 |
| Frame while walking | side pieces 512x256, compass 1,024x64, cross, tick | 16 KiB |
| Title | 1,024x512 and a name 512x128 | 129 KiB, 8 bits, 512x256 |
| Loading | 52, most 1,024x512 | 129 KiB each |
| Sounds | 8 are on the disc | more fit; not counted |

**Memory.** The least that was ever free of main memory is 7,985 KiB, so 926 is no trouble. Of graphics memory nothing is free, as the rooms get all that is left. But the
sheet of letters is 512x256 and its last 64 rows are four whole pages, empty: 32 KiB. They hold the frame (16) and one place for the picture of
what is selected (128x128, 16). A new picture is sent when the cursor moves: 7.5 KiB. **So walking costs no graphics memory more.** Title and loading use the rooms' part.

**What cannot be carried over:** the machine's page (a turning model of 229 parts), the face with its sliders, places for 1,280x960, all shaders, and the places of
the pieces while walking, which are in the program and not in its files.

## 5. Two ways

Early mock-ups, 640x448, through 512 dots and 16 bits (the temporary mock-up script has since been removed). A goes only into `build/interface/`.

| | A: the player's own | B: a style of our own |
|---|---|---|
| What it is | letters, frame, pictures and colour of the player's copy, laid out by us for a controller | plates of burnt clay, glaze that ran over them, health as a jar that empties |
| For | the game | Kilnlight, and all that the public sees of our own |
| Repository | code that reads and lays out; no picture | code and our own small pictures |
| Covered while walking, with a note of one line; now about 13 % | 9 % | 10 % |
| Letters against what is behind, worst | 6.8 : 1, second colour 4.1 | 10 : 1, second 6.1 |
| Main memory | 926 KiB | about 4 KiB a thing |
| Graphics memory | 0 more | 0 more |
| Time a picture | walking about the same as now: letters are drawn twice for their dark edge, less is covered. A page: +0.3 ms expected, 1 at worst | the same |
| Risk | the pieces were made for 960 lines and are 2 lines thick at ours: seen in the mock-up, not on a television | a plate looks poor without good pictures, and somebody must draw them |

**Recommended: A for the game, on one layout with two skins, and of B only colours, edges and title for Kilnlight.** The pages stay ours, so the code is written once. A gives what the
user misses, a style and pictures, without anybody drawing in the last week. B whole would cost those days twice over.

A mock-up shows more than there is: there is no map page and no condition of a weapon yet. Those are not part of this.

## 6. The design

**The skin** is a table of colours, places in the sheet and pictures. The converter writes the game's, `kilnlight` ours. No page asks which one it is.

| Law | Accepted when |
|---|---|
| I1 A press does the same on every page: CROSS does, CIRCLE goes back or undoes, SQUARE all or away, TRIANGLE the second thing, START keeps, L1 R1 turn the page | a table in the code; a test goes through all pages |
| I2 A page that has just come hears CROSS and START after 0.3 s, and only when they were up before | hurried talk into each page changes nothing |
| I3 A refusal says what to do next, for 3 s, beside the cursor | each refusal of the code has words |
| I4 What cannot be undone is asked for first | START on the five pages, "take all" with somebody's own things |
| I5 Nothing is one line high; no word is outside the middle 85 % | `playcheck` counts it on every page |
| I6 Letters stand at 4.5 : 1 over white and over black, what is out of reach at 3 | counted from the skin's colours |
| I7 While walking at most 12 % is covered: a note has two lines and the rest is in the book, what is said in passing has no plate. Of the middle half 5 % beside the label. What is full and at rest fades after 4 s | counted from the quads |
| I8 A quick key shows its sign when it would help: hurt, empty, first weapon | errands that need each one |
| I9 At most 1,200 quads (590 now), one picture sent a frame | the counter that exists |
| I10 The skin changes no press and no place: one list of errands ends alike with both | the digest |

**Movement:** a page rises 8 lines in 0.12 s, the cursor slides in 0.06, a refusal shakes for 0.1. Nothing waits for it. **Sound:** moving is nearly silent, choosing is heard, a refusal has its own.
**Loading:** a picture and one line that tells a quick key.

## 7. Order of work

| Day | | Seen at its end |
|---|---|---|
| 1 | Section 1, points 1 to 4 and 6, each with its test first; I1 to I4 | the character can be made without a surprise |
| 2 | Converter: letters, frame, pictures of things. Skin, sheet, the one place for a picture. Walking and talk | the game looks like itself |
| 3 | Bag, tasks, character with pictures; signs in the buttons' colours; title; I5 to I9 | all pages of the opening |
| if time is left | LOOKS with the body (F4), movement, loading pictures, Kilnlight's skin | |

**Dropped first, in this order:** loading pictures, movement, Kilnlight's skin (it keeps today's, with thicker lines), pictures of traits, the title's picture. **Never dropped:** day 1.

**Done on 2026-12-25:** the style file and way A on every page, both styles, the title, I5 to I7, I8 for the four keys, I9 and I10 (laws 9.16 to 9.21). **Not done:** movement, sounds, loading pictures, the body in LOOKS.
The game's name for this port stands once, in `NAME` of `fnvps2/src/style.rs`. The title's own rows are written in our letters, not in the original's.

## 8. Not checked

- Nothing on a console or a television: flicker, reading distance and colours are calculated. The times are from `cost-model.md`, not measured.
- How long the body takes from a console's disc when the looks change: 197 ms in PCSX2, all of it, for a file of about 215 KB.
- Fewer than all 473 things can be in a bag in the opening; so 193 pictures is the most.
- The early mock-ups drew by their own code, not by the engine's: the places were right, the letters' edges only nearly.
- The mock-ups show a short note and nobody who speaks in passing. With the longest note and a speaker on a plate they would cover as much as today: it is I7 that saves, not the style.
- The mock-ups count what differs by more than 34 of 255, today's pages by more than 14, as their background is smoother.

## 9. In-fight control hints
`runtime/play/hints.{h,cpp}` drives six contextual prompts (`RULES[FIGHT_HINTS]`): drawing a weapon (`R1`), holding target lock (`L1`), flicking the right stick to switch targets, opening VATS (`L2`), waiting outside combat (down on the d-pad), and sleeping in a bed. Each row carries its own wait time, prerequisite flags (`needs_lock`, `needs_lock_learned`), `calm` flag, and repeat cap (`HINT_MOST = 3`, or `1` for waiting).

`hints_step` keeps one clock per row and enforces shared timings: `HINT_SHOW = 6.0 s` on screen, `HINT_GAP = 20.0 s` cooldown after hiding, `HINT_FORGET = 1200.0 s` before reminding about a learned combat hint once per fight, and `HINT_FIGHT_END = 5.0 s` of calm before clearing fight counters via `hints_clear_fight`. `allowed_row` gates lock-dependent rows on `h.lock_enabled` and requires the prior row's learned bit before showing VATS. `options.hints` toggles display globally, and learned bits persist across saves. In `runtime/play/play.cpp`, L2 only marks the VATS hint learned when no menu is open (`!busy`), so scrolling a menu does not silence it. `fight_hint_shown` (`runtime/play/menu_draw.cpp`) owns HUD placement.

## 10. Sneak indicator
`minds_sneak` (`runtime/play/minds.cpp`) computes the sneak state (`enum class Sneak` in `runtime/play/battle.h`) directly from existing AI state on each frame: no parallel sneak state machine is stored or saved.

It scans `g.people.list` and pairs each entry with `g.battle.foes[i]`. Invisible actors, dead/ghost/asleep flags, and zero-HP actors are skipped. For remaining actors, priority follows `DANGER` (an active enemy targeting the player, unless waiting without sight/attack) over `CAUTION` (an enemy searching for the player, or a non-mate/non-held actor wary of the player) over `DETECTED` (a non-mate/non-held actor with `mind->knows == story::KNOWS`) over `HIDDEN`. Because it is a stateless projection over `minds` state, it cannot drift from AI awareness across loads or reloads. `runtime/play/menu_draw.cpp` draws the indicator when `hud.sneak && p.m.options.hints`, yielding to active pages and hints.

## 11. Quick keys on the d-pad
`runtime/play/quick.{h,cpp}` binds up to `QUICK = 5` weapons to d-pad left/right and one healing or aid item (`aid`) to d-pad up. The player assigns and clears slots manually in the bag (`quick_choose`, `R2`); nothing auto-fills, and a slot keeps its assignment even while the item is missing or broken.

`quick_goes` steps left (`-1`) or right (`+1`) from the currently held weapon's slot (`quick_at`), or from `last` when holding something outside the ring, picking the first slot passing `quick_usable` (owned and unbroken). `quick_book` updates `last` when a bound weapon is equipped from the bag. `quick_right` sanitizes saves by dropping wrong kinds, duplicates, or out-of-range indices (`format/save.md`), and bindings survive both reload and death.

The `told` bitfield tracks one-time bag hints separately for weapons (`QUICK_TOLD_WEAPON`), aid (`QUICK_TOLD_AID`), current visibility (`QUICK_SEES`), and hurt prompts (`QUICK_TOLD_HURT`). `runtime/play/menu_book.cpp` prints the `R2` instruction once per kind. In `runtime/play/menu_words.cpp`, the Up quick-aid HUD sign checks active doses while ignoring `story::DOSE_COUNTS` addiction counters so an addiction clock does not hide the sign after a chem wears off. `proofs/tla/Quick.tla` verifies the 5-slot ring and `last` index transitions; the single `aid` slot has no multi-slot cycling or eviction and is covered by unit tests.

