# The opening, played by somebody who has never seen it

> A diary of December 2026, kept as it was written. Much of it was mended since: [release.md](release.md) says how version 0.1.0 is. The player who had never seen it was an AI agent.

Played on 2026-12-25, 01:30 to 03:45, in PCSX2 with the buttons of the controller only, on `build/try15/opening.iso`: once quickly (CROSS all the time),
once slowly (reading, going back, changing the mind), then the town: the saloon, the store, a lock, a theft, a trade, saves, a load, five deaths.
Pictures are in `build/played/` of this copy, and stay there. People are named by their numbers: 00104C0F the doctor, 00104E85 the hunter in the saloon,
00104C79 the storekeeper. The file and line are a guess made after playing, unless the line says *checked*, which means that the code read says the same.

**In one sentence:** one can get from the title into the town without help, and it feels like a game indoors; but the first thing it asks for outside is to find
somebody, and the one instrument for that points back at the door one came out of.

## Stops the game

| | Where, and what I did | Expected | What happened | Picture | Guess |
|-|-|-|-|-|-|
| 1 | Pause, Save, with the card that PCSX2 makes by itself | a save, or an offer to format | one red line for 4 seconds, that the card is not formatted; no offer, no word of what to do, nothing in the README. **With such a card nobody can ever save.** Formatted by hand beforehand, saving and loading worked | sv4–sv8, sw1; good: d1–d8 | `keeper.cpp:120`, `menu_draw.cpp:382`; needs a question and a step that formats |

I met no crash and no place where the story could not go on.

## Misleads

| | Where, and what I did | Expected | What happened | Picture | Guess |
|-|-|-|-|-|-|
| 2 | Stepped out of the doctor's house, followed the compass | a mark towards the saloon | a mark on the doctor's own front door, behind me. It jumps to the right building only when one is already near it. What I followed in the end was the sign on the roof | r18, r26, r27; jumps r42 to r43 | `play.cpp:640`: `door_to` searches only the doors gathered nearby and, if the right one is not among them, takes *any other door* (1e12, 1e14 are only added). *Checked by reading* |
| 3 | The same, with one task followed in the book | one mark | two or three marks, all alike: every running task has its own, the chosen one looks like the others | r27, x0 | `play.cpp:484`: all running tasks; `menu_draw.cpp:438`: one look. *Checked* |
| 4 | Looked for the mark on the strip | to see it at once | it is a small arrow in the colour of the frame, on the frame, next to the frame's own pointer; two of them run into one blot. At the end of the strip nothing says "farther round". The game's tip speaks of a flashing arrow: nothing flashes, and the tip comes only after the person is found | q26, q39, q57, l2 | `menu_draw.cpp:421–442`: `arrow(..., CREAM)` |
| 5 | Shot at 00104E85, died (five times) | "you are dead", then a choice | a good fall into the dark, then without a word I stand at the door in full health and she greets me kindly. The first time I took it for a fault: that she had forgotten the fight | y4 to y5, x2 to x4, die | `keep.cpp:15` `back`: no note is made. *Checked* |
| 6 | Saved by hand in the middle of the saloon, then died | to be back at my save | back at the door of the saloon, **before** the save. The save on the card is still there, but nothing says so | x0–x4 (last run) | `saves.cpp:25`: a save by hand does not renew `g.kept`; `keep.cpp:46`. *Checked* |
| 7 | Took things in the store under the owner's eyes, bottles in the saloon | red words, a shout | "Take", as with one's own; nobody minds. There is no word that a thing has an owner | o1, o5–o8, u4–u7 | the engine has no owners for things at all. *Checked*; belongs into "Not there" of `release.md` until it is made |
| 8 | Fired nine shots in the store beside 00104C79, six past the head of 00104E85 | fright, flight, anger | both go on as if nothing was; only a hit counts. No hole or dust in the wall that I could see | p2–p5, s1–s6 | `minds.cpp`: a shot is probably not heard by friends |
| 9 | The doctor's words, to be answered with a word | time to read | the word is on screen for under 0.9 s, then the answers stand there without it. Missed once, it is lost. The same with the statements | q71–q73, f6–f8, g1–g4, burst | `menu_draw.cpp:241` `draw_talk`: with the answers the last line should stay above them |
| 10 | The three blots | to see a blot | the board shows the same cartoon as for the statements; one says what one sees in a picture that is not there | q78–q80, g5 | the picture on the board is not exchanged: converter, not found |
| 11 | Doctor's garden gate, his couch, both with a level look | a label | no label. At the gate one stands stuck, with the eyes over it, as if one were through. Only looking down brings it. This was my longest stop | r07–r12, r19; f2–f4 | `play.cpp:226` `look_for`: the middle of a low thing lies too far below the look |
| 12 | The same rule, the other way round | what is under the cross | near a door it says "Door" though the cross is on a window or on chairs more than a metre beside it; the tester could be used through a wall | q44–q46; of the store door none is kept | `play.cpp:256`; the wall: `free_way` lets the last 0.9 of the size pass (`play.cpp:242`) |
| 13 | CROSS all the time (the quick run) | to get through | the list of talk jumps back to the first line after each answer: one asks the same question for ever. After "goodbye" the next CROSS begins the talk again. On the pages of looks and points CROSS does nothing and says nothing; CIRCLE never leaves a talk | q118–q124, f9 | `menu.cpp:193–211`; the cursor should go to the first line not yet asked, and CROSS should rest a moment after a talk |
| 14 | Changed points and skills up to the limits | to be told why not | it is told, but where the explanation stands: name, picture and text lie over each other for that moment | q49–q51, q82, e11, e12 | `menu_make.cpp:352` `beside` |
| 15 | Read what Strength does, then the book | one truth | the page says nothing is too heavy to carry yet; the book says "Carries 4 of 220". Lines with "Here:" speak as the maker, not as the game | q46, q140, c12 | `menu_words.cpp:105`, `menu_book.cpp:307` |
| 16 | Read the question about the hard way of playing | to know what I choose | it promises limbs, a reward at the end of the main story and a page of options that do not exist here | q116 | the text of the original; needs our own |
| 17 | Got out of bed; later left the doctor | to be told what to do now | from bed: only a tip about the stick. At the goodbye: eight notes in a row, the one that matters (whom to look for) last, cut off, and only if one has not walked on | a34, q25; k3–k10, q126–q135 | `menu.cpp:31` and the queue at `:95`: what is followed should come first and stay longer |
| 18 | Doors | to know where they lead | every one is "Door, Open"; a locked one does not say how hard, or that picking it is wrong | r52–r55 | `play.cpp:289` `verb` |
| 19 | The front door before the doctor is done; SELECT before there is a book | a word why not | no label, no sound, nothing | a60–a62, q102 | `menu.cpp:395`, `verb` |
| 20 | Saved twice | to see what I overwrite | nothing says which game is on the card, from when or where; the pages Pause and Options show no buttons | sv1, sv4, l0 | `menu_draw.cpp:341` |
| 21 | The book | whole facts | the pistol's "Takes" is empty; a round weighs "0.0"; "18 Bottle Cap"; in the store "Worth 75" beside a price of 111 | q141, c13, j2, n4 | `menu_book.cpp:281`: a list of ammunition has no name |
| 22 | Sold things in the store | a warning about what I wear or hold | the suit on my body and the pistol in my hand stand there like the rest | n4–n7 | `menu_trade.cpp` |
| 23 | Marks in lists of skills | empty looks empty | an empty box under the cursor is a black square, and looks chosen | q91, z1 | `menu_make.cpp:345` |

## Ugly

- **The page of looks** is the weakest picture of all, and the first that is one's own: an olive nothing, a small far figure that cannot be turned or brought near,
  holes at the neck, torn arms, flat orange skin; eight looks, no hair, no face. The arm wears the device that the doctor gives later (a22, a30, a31, z5).
  Quick presses are lost there while the figure changes: three times down were two.
- From behind, one's own body shines orange in a dark room, with torn arms (a41–a46, e3, e7).
- The letters of the compass are cut at the edge: NW, N, NE read "N N N", S at the right is half a letter (v1, v4, r48, r54, y5). `menu_draw.cpp:421`: the strip ends hard.
- Eight answers cover the half of the picture and the face of who speaks (q118, k2); the speaker is small and never brought nearer.
- Whoever stands in a bush sees flat leaves with black edges over the whole screen (r45); power lines are dotted (r46–r48, m6).
- Corners of rooms are nearly black (a54, w1); crouching shows no sign of itself (a44, a45); small "l" looks like "1" (a13).
- English that sounds translated: "This page does not come back by itself.", "as it was", "Go on", "To jump, TRIANGLE.", "The stick turns the pin" (which one?).

## Good, and to be kept

- Waking up, the shafts of light, the doctor's face and hands; the saloon and the store indoors are really handsome; the front of the saloon with its lights.
- The first look over the town after the door. The signs on the roofs did the work that the compass should do.
- The store: both lists, what it costs in the end, "not enough" in red at the right number. I understood it without reading (n4–n7, j2–j8).
- The container page, the name page, the question "Keep this?", the page of the lock, the pictures of the little man.
- The hunter comes and speaks by herself. In a fight, red edges, the low health and the button that heals are there at the right moment. The fall at death.
- Loading took one or two seconds, saving about the same. The pictures came steadily, about 30 a second.
- Pace: the doctor's part took about 8 minutes quickly. It never dragged; only the notes after it do.

## If there were one day

1. **The compass (2, 3, 4), the morning.** The door of the goal from everywhere, or no mark at all rather than a wrong one; the followed task bright and larger, the others
   faint; a different sign at the end of the strip. It is the first thing the game asks of the player alone, and there it lies to them.
2. **The card (1), at noon.** Whoever downloads this has a fresh card. "Format it?" with yes and no, and a line in the README. If it cannot be done: say how in PCSX2.
3. **Death (5, 6), an hour.** One line, "You died. Back at …", and a save by hand counts as a good moment.
4. **The word of the doctor (9), an hour.** The last line stays above the answers. The most famous scene of the opening is broken by one second.
5. **The gate and the label (11), the rest.** Judge by the whole box of a thing, not by its middle.
6. In five minutes besides: owners of things (7) into "Not there" of `release.md`.

The page of looks (Ugly) needs more than a day; with a light, a dark ground and the camera twice as near, half of it would be won in two hours.

## Not tried, or not sure

- The hunter's lessons, the fight for the town, a new game over an old save, "Leave", a new level, a perk, sleeping, a real console.
- Loading after a death: one try, my presses closed a tip instead of reaching the page; not repeated. Loading from the title and from Pause had worked.
- After I formatted the card while an emulator state from before was loaded, the game went on saying "not formatted" (sx2–sx6): probably the emulator's fault.
- The holes in the wall (8) may be too small or too short for my pictures; sound was off all the time, so nothing here is about sound.
