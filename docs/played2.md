# The opening, played a second time by somebody who has never seen it

> A diary of December 2026, kept as it was written. Much of it was mended since: [release.md](release.md) says how version 0.1.0 is. The player who had never seen it was an AI agent.

Played on 2026-12-25 for about an hour, in PCSX2 with the buttons of the controller only, on `build/try17/joined.iso`, with a memory card that PCSX2 had just made.
**Cut short**: the work was paused in the middle of the hunter's first lesson. What was not reached stands at the end; nothing is said here about dying, loading or fighting.
Pictures are in `build/played2/` of this copy, and stay there. People are named by their numbers: 00104C0F the doctor, 00104E85 the hunter.
Buttons were pressed by a script, one step at a time, which often turned and walked me by the position that the engine reports. A person with a stick will bump into other things than I did.
Files and lines are guesses; *read* means that I looked at the code afterwards, not that the cause is proven.

**In one sentence:** making the character is now good to use, and saving is excellent, but two of the faces are smeared black, one walks out in underwear although the book says one is dressed,
and the mark on the compass led me round the saloon instead of into it.

## The old list

| Row of `played.md` | Now | What I saw | Picture |
|-|-|-|-|
| 1 card not formatted | **better, done** | asks, with "No" chosen first; "Yes" formats and saves at once; a second save goes beside the first | da1, db1–db8 |
| 2 mark points to the wrong place | **something new** | no longer the doctor's own door. It led well as far as the store, then wandered: see A | fa1–fa4, fc1–fl6 |
| 3 several marks alike | better | never more than one | all outside |
| 4 mark not to be seen | better | large, light, flashing, and an arrow at the end of the strip for "farther round" | t1–t7, crop of fc4 |
| 5 death without a word | not tried | | |
| 6 own save ignored at death | not tried | | |
| 7 taking what belongs to others | not tried | known, no owners | |
| 8 shots frighten nobody | not tried | | |
| 9 the doctor's words too short | **better, done** | what he said stays above the answers | f2–f6, g3–h5 |
| 10 the three blots | the same | known | h6–h8 |
| 11 gate and couch without a label | better | both have one with a level look. The couch has none from right beside its back (e1–e6); one still sticks at fences one cannot see: see F | c6–c8, ee1 |
| 12 label beside the thing | partly | the saloon's door only when the cross is on it; but "Bed" with the cross on a screen and "Chair" with it on a window | fm2–fm5, t6, t7 |
| 13 CROSS all the time | **better, done** | goes to the next question not yet asked, those asked are dim, and the goodbye does not begin the talk again. On the looks CROSS still does nothing and says nothing | bx, by, bz, r2 |
| 14 limits written over the text | better | the message takes the place of the explanation | p3, p4, i2 |
| 15 two truths about Strength | partly | the book no longer names a limit; the page says there is none, and four lines on that Strength decides how much one can carry | p7, p8 |
| 16 the hard way of playing | not met | I was not asked | |
| 17 what to do now | better | the task comes first, both from bed and at the goodbye; four notes instead of eight | t1, by12, bz1–bz3 |
| 18 doors | better | where it leads, how hard the lock is. Nothing says that picking it is wrong | ea2, eb3, fj2 |
| 19 SELECT without a book | better | says why not. The front door too early: not tried | t8 |
| 20 what is on the card | better | name, level, time, place, "newest", and what stays | db5, db8 |
| 21 the book's facts | better | the pistol names its round, no "0.0" | ca2 |
| 22 selling what one wears | better | marked, and "You wear this" | ag4 |
| 23 empty looks chosen | better | hollow and full boxes | i1–i12 |
| Ugly: page of looks | much better | large, can be turned and brought near; but see C | k1–k5 |
| Ugly: orange skin, torn arms | the same | orange arms in every room; the hunter's elbow has a hole | t4, cb4, ha2 |

## New and wrong, the worst first

I met no crash and nothing that stops the game for good. A comes nearest to it.

| | Kind | Where, and what I did | Expected | What happened | Picture | Guess |
|-|-|-|-|-|-|-|
| A | misleads | Followed the mark for "talk to 00104E85 in the saloon". I had changed the followed task in the book once and back; the book showed the right one | to be led to the saloon's front door | it led past the saloon, into the open behind it, and then **moved while I stood still**: north-east, north, west, south-west. In front of the saloon's door it still pointed away. I went in because of the sign on the roof, and she stood right there. After that talk the mark was right again | fc1–fc4, fe1–fe5, ff1–ff6, fi1–fi5, fl1–fl6 | It pointed at something that walks. Either her place on the map differs from where she is met, or it was another person's. `signs.cpp:116` `marks_find`: *read*, takes `placed_now`; cause not found. To be tried again without touching the book |
| B | misleads | Was given the suit, which the book marks as worn. Looked from behind; went outside; took it off and put it on; looked again | to see the suit | underwear, each time. The device on the arm I had taken off myself. Seen with one body only, a woman, "Hispanic" | ca2, cb4, cb7, eb2–eb6, ed2 | `play.cpp:666` `play_dress`, `ee/game.cpp:153`: which body is loaded for what is worn |
| C | ugly | Page of looks, woman, brought near | a face | "Hispanic" and "African American": a black smear over cheek and jaw on one side, bald patches behind the ear; "Caucasian": black strands on the neck. It stays in the game from behind. Men and "Asian" woman are clean | w0–w3, q1–q7, t6, eb4 | converter: the hair is painted onto the head's picture and lies wrong on the right half |
| D | misleads | First lesson: shoot three bottles | a mark, or a look towards them | no mark at all while the line speaks of "that fence". The fence in front of me was another one; the bottles stood far behind me | hf3, ia0–ia5 | the goal's targets are things that `marks_find` skips |
| E | misleads | Was given a rifle for the lesson; pressed d-pad right once, then R1 | the rifle, or a word that it is in the bag | no sign after the press, and R1 drew the pistol (13 of 47). Tried once only | ia1, ib1–ib3 | `play.cpp` `weapon_step`: perhaps the choice is not taken, or not shown, while the weapon is away |
| F | misleads | Walked to the hunter and to the garden gate, looking level | to see what stops me | one stands still in open land: the fence is lower than the eyes and out of the picture. At the wire fence it held me for about ten seconds of walking; I got over it only by jumping | ed4–ed8, he1–hf1 | the field of view, or a fence lower than a step that does not let one slide along |
| G | misleads | Listened to the doctor | what he says | a note for the actor stands in the line, in curly brackets | bx7, bx8 | converter: what is between `{` and `}` must not be shown |
| H | misleads | Read the traits | to know what I choose | five of ten say "Only part of this works in this version", not which part | y3–y9 | `menu_words.cpp:127` |
| I | misleads | Looked in the book for my traits | their names | they are nowhere, though their numbers are in (Agility 7, Speech 33) | ca1 | `menu_book.cpp`, page "You" |
| J | misleads | The doctor's words | question and answers apart | the word stands in the same colour and at the same edge as the answers, and reads as the first of them | f2, g3–g8 | `menu_draw.cpp` `draw_talk` |
| K | misleads | CIRCLE, "undo", on name, looks, points, skills | the last step back | everything since the page was opened is gone, without a question; twenty letters with one press | n5, r3, i10 | `menu_make.cpp`; call it "start over" |
| L | misleads | Trade | one sign, one meaning | the same small square means "worn" and "chosen for the trade"; only the shade differs | ag3–ag6 | `menu_trade.cpp` |

One thing I am not sure of: while CROSS was pressed every four seconds, the first of the three blots went by without my seeing its answers (h6, h7). It may have been my own press.

**Small and ugly.** The list "You got" was cut in the middle of the device's name, so that a note began with "3000" (bz3). Near the end of the strip SW fades to "S", so that two S stand side by side (fh2, hb3, ia5).
The neck and the head have different colours in the near view, and the face leaves the picture at the right (w1, m5). "m" and "w" are blots in long names (n7). Throwing away a single thing asks "one" or "all" (cb2).
Lying in bed, nothing says how to get up; walking does it (u1–u3). Power lines are still dotted.

## Good, and to be kept

- Saving: the question, the safe answer first, both saves side by side, one second. Nothing to improve.
- The pages of points, skills and traits: the reason for every "no" stands where one looks. The numbers agree with the book afterwards.
- The page of the name: empty and too long are both answered at once.
- Talk: the last line above the answers, dim for what was asked. The doctor's part now goes by itself.
- "To: …" and "Go outside" on doors; the difficulty before one touches a lock.
- The first look over the town, the front of the saloon with its lights, and the room inside.

## If there were one day

1. **The mark for the first errand (A), the morning.** A new game, book not opened, straight to the saloon; the engine should print whose place the mark takes. It is the first thing asked outside, for the second time.
2. **The suit (B), until noon.** Then all eight bodies with it. Everybody who presses R2 sees it, and so does the trailer.
3. **The two faces (C), the afternoon.** If it cannot be mended in a day: plain short hair for those two is better than a smear.
4. **An hour:** curly brackets (G), a mark for the bottles (D), a word when a weapon is chosen (E), which part of a trait works (H).

## Not looked at

- Shooting the bottles and everything after it: the rest of the lessons, a fire and something made there, the fight for the town.
- Dying, loading (only its page was seen), switching off and coming back, "Leave", options. **So rows 5 and 6 of the old ten are open.**
- The store and a finished trade (only the doctor's list, and I left without buying), taking things, shots beside people, the lock itself (I opened its page and left).
- A second character: whether B happens to men or the other faces, and whether A happens to somebody who never opens the book.
- Pace: nothing dragged at normal speed, but I waited for pictures all the time and cannot judge it. Sound was off.
