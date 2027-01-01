# Saving (plan written 2026-12-24, 02:27, before any code)

Part 9 of `opening.md`. A card of 8 MB, slow to write (some 50 to 100 KB/s), pulled out or cut off from power whenever it pleases the player.

## What is saved
- **The story's state** is one block without pointers. Most of it is as a new game begins, and `Story::begin` always begins in the same way: so what is
  written is the *difference* (exclusive or) to a new game, packed with LZ4. Expected: under 10 KB instead of some 150.
- **The player**: place, look, options, the weapon in hand. Everybody else stands in the story's state.
- **Not saved:** what is being said, flying or fought about. So one can only save in a calm moment: on one's feet, no talk, no box, no page of the story, nobody
  attacking. Otherwise the pause says "not possible now".
- A save belongs to one `STORY.DAT`: its checksum is in the name of the folder on the card. The disc of another game, or one converted anew with other
  content, neither finds nor overwrites it.

## How it is written
Two files, `save0` and `save1`, and a number that grows with every save. The older or damaged one is overwritten, then read back and compared. The icon
comes before them, and `icon.sys` after the icon: if it is there, all of it is. The console's own functions are called without waiting; the picture goes on.
What to do next is decided by code that knows no console (`play/keeper.*`), so that a test can cut the power at every step.
Nothing is deleted or overwritten that we have not written ourselves; a card is formatted only when it is empty and the player says yes (below).

## Accepted when
| | Law or check | How |
|---|---|---|
| 1 | What is loaded equals what was saved: the state byte for byte, place, look, options | Kilnlight played by the player of code and by random hands, saved and loaded at random calm moments |
| 2 | A game that was saved and loaded goes on like one that was not | the errands to their end from **every** calm picture: the same digest |
| 3 | No damaged save is taken | every single bit turned, every length cut, halves of two saves put together |
| 4 | If the power fails while saving, the save before or the new one is still there, whole | every step, and inside of every write every number of bytes; the file cut short, or its old end left behind the new beginning |
| 5 | Without a card, with an unformatted, a full or a PS1 card, or one pulled out in between: a plain message, and the game goes on | a card made of code; then PCSX2 |
| 6 | It works on PCSX2's memory card | the errands of the opening with a save, a new start of the console, and a load in the middle: digest as without |
| 7 | No picture is late while saving outside of the pause | `report` in PCSX2 |

A console's times are not known until one is there.

## What became of it
Written after the tests, the same night. The laws are in `invariants.md`, 12; the file is `../format/save.md`.

Different from the plan:
- **Which place is written.** Not simply the older one: never the newest good one; if none is good, first an empty place, then a damaged one, and last one that could
  not be read, for that may only be a bad contact today.
- **Both cards** are looked at when a game is loaded, and the newest save of both is taken. A game goes back to the card that it came from.
- **Is it still that card?** Asked right before every write, and before the chosen save is read. The console says that a card was exchanged only once, so
  the driver keeps it in mind until it is asked (`doubted` in `ee/card.cpp`).
- **The whole save is read back** and compared, not only its number.
- **The room is known before anything is written.** The first version made the folder first: on a full card an empty one was left, which the console calls damaged.
- **Two pieces of memory** as large as the largest save serve in turn for putting together, reading and comparing.

| | Result |
|---|---|
| 1, 2 | the same state but for doors that would soon be shut; the same end from every single picture at which one can save: 776 in the small game, 2,719 in the opening; with many saves one after another; with the buttons at 19 places |
| 3 | none taken |
| 4 | 18,840 cuts: the old save 8,982 times, the new one 1,158 times, none where there had been none |
| 5 | on cards of code and in PCSX2: no card, an unformatted one, which stays as it was to the last byte, one with 20 KiB left, the second slot |
| 6 | PCSX2, the small game and the opening: saved twice, new start, loaded, played to the end: the PC's digest without a save |
| 7 | none late; putting a save of the small game together takes 0.97 ms |

### A new card, 25 December
The first player could not save: PCSX2 makes cards of nothing but ones, and so does a shop. Now such a card can be formatted from the page of saving.

| Step | Asked of the driver | When the card is pulled here |
|---|---|---|
| look | what is in the slot | "no card" |
| not formatted? 80 pages of it, eight at a time | our own `raw.irx`: ps2sdk's library refuses to read pages of such a card | the page cannot be read: it is not offered |
| all blank, or what formatting leaves | nothing: the question to the player, "No" first | nothing has been written |
| yes: look again, and is it still that card? | `mcGetInfo` | another card: it is looked at from the beginning, and the question comes again if it is empty |
| format | `mcFormat`, 0.6 s in PCSX2 | the head of the card is written last, so it is still "not formatted", with some lists on it: these count as empty, and it is offered again |
| look: is it formatted now? | `mcGetInfo` | "taken out", or "cannot be formatted" |
| save | as above | as above |

**Never offered** is a card with anything else on it: a page of files, a list with one cluster in use, a folder's list with an entry more, a head that nobody knows, a page that cannot
be read. Then the page says to take it out and in again, or to use another. The first player saw "not formatted" after an emulator's state was loaded; that did not come back: a state from
before the card was formatted was loaded with the saves on it, and saving went on as ever.

**There is no TLA+ model of this.** `proofs/tla` has none of saving at all; what a card may do at each step is tried in `playcheck/tests/keeping.rs` on the engine's own code: cut off at every step
of the way and after every page of formatting, and the card exchanged before every step.

### A save at every picture
Random moments had found nothing more after some hundred saves. Then the whole opening was played once for each of its pictures, with one save there
(0.16 s for each): of 2,683 games 2 were stuck for good. After loading everybody had moved once before anybody asked who stood in what; who stepped
onto something in just that picture was taken for somebody who had stood there before, so a door stayed shut that the story opens when one comes near.
Now it is found out before anybody moves. In the small game the same way of looking found two mistakes of the player of code.

What a save still changes, and nobody will see:
- Who was on the way stands until the way is found again. With a save every four pictures nobody gets anywhere; with one every eleven they do.
- Who waits for something begins to wait anew: how long somebody has stood is not saved. With a save every 60 pictures, two seconds, the teacher never begins the talk
  that ends the second lesson, and four lists seen from the eyes stop there; with one every 61 or 97 all come to their end. Of 622 games with **one** save, at every 40th
  picture, none stopped. So it is the rhythm of the test, and no player can save so often: one page of the menu takes longer. Lists are saved every 97 pictures.
- A bird that would have flown off is still there if the player has moved on by then.

The commit "Whose turn it is among those far away" names only the runs that came to the end. At that commit the opening was stuck with a save every
4, 5 or 6 pictures, and the hunting lesson with one every 31, 100 or 450: the first for the reasons above, the second because a well outdoors lies so deep
that who was put there counted as fallen out of the world (corrected with the land in pieces), and because the player of code walked straight on
while its way was still being looked for.
