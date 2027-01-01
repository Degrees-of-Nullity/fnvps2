# The first release: the opening

What is released is the converter and the engine, never a disc: a disc holds the player's own game.
It covers waking up at the doctor's through the end of the fight for the town, on **both sides** (quests `00104EAE` and `0015EC5B`).
Not in it: the prison and all other places, companions, the radio, and add-ons (the converter reads the base game only, so add-ons change nothing on the disc).
Tested in PCSX2 only. Controls are in [guide.md](guide.md). How to build it is in [development.md](development.md).

## What is not there or not right yet

For players. This is what the disc of version 0.1.0 holds. The buttons are in [guide.md](guide.md).

**Not there**
- Every place beyond the town and the land around it: the story ends with the fight for the town.
- Companions, the radio and the add-ons.
- Mods, as far as we have tried. Changed models and pictures in the game's `Data` folder do go onto the disc, and nobody knows yet which of them work.
- Nobody gets hungry, thirsty or tired, and food and drink carry no radiation.
- Owners: whatever can be taken is taken, and nobody minds.
- Leaping animals, and disguises: clothes change nothing of what people think of you.
- The special blows of bare hands.
- Halos around lamps outdoors at night. Screens and lamps that glow by themselves stay bright.
- Detection checks for peaceful townspeople: while crouching, the sign shows Hidden, Detected, Caution or Danger for enemies and hostile actors only (turning Hints off hides it).

**Not as in the original**
- *The picture.* The console has 32 MB of memory: pictures are small, far things are plain, and who is far away moves only on the map until you come near. A few people do not arrive where they are going; none that the story needs. Outdoors, a desert haze, thicker than the original's, fades distant ground, actors and objects from 28 m on into the colour of the low sky; from 228 m on only their outlines are left; self-lit glowing screens and lamps on actors stay bright. The player is seen with one hat and one pair of glasses or mask at a time beside the clothes, so a hat no longer removes a coat. Armed characters turn their hips and legs along the way they walk and hold a jump pose in the air.
- *Dark rocks.* The side of a large rock that gets no sun is nearly black, and close up it fills the picture without any detail. We have not compared yet how dark the original is there.
- *The land.* It is read from the disc while you walk. What is near is drawn finely, what is far in fewer and fewer surfaces, and one fades into the other. Small things far away are not drawn at all, and what lies hidden under the ground is left out in what is far. After a run or a quick turn a thing may appear a moment late.
- *Opening film.* Played at 640x336 in sharp 32-bit colour, with its words in the black band below the picture while Subtitles is on (on from the start in Options). Any button shows how to skip it above the picture; CROSS or START skips it.
- *Aimed fire.* It is for every weapon but mines; trying aimed fire with a mine says why it cannot be aimed, and tells the distance and direction to an earlier mine if one lies there. On the sheet of a thrown explosive, one line gives its fuse and reach in metres, and warns "you are in it" when you stand inside the blast of the chosen enemy. Only who fights you, or would, can be chosen. A hit on the head counts double. While it plays, the world goes on slowly and you are hurt less.
- *Broken limbs.* A broken leg makes slow, a broken arm aims badly, a broken head too, and who has a broken body staggers at each hit. Others let their weapon go when the arm breaks; you do not. The book heals limbs, and so does the town's doctor.
- *Wear.* Your weapons and clothes wear out, those of others do not, and what you find is as new. You mend a thing with another of its kind, whatever you know of repairing. Nobody mends for money, and a broken thing sells for the full price.
- *Clothes of others.* Who loses coat, hat or glasses is seen without them, alive or dead, after a stop of about half a second in which the disc is read. Of more than six in one place the farthest stay dressed, for one gives way to another at most every 20 seconds, and so does somebody for whom the memory has no room. Three of the people wear something that the game does not list among their things: that cannot be taken. Children and creatures never change.
- *Difficulty.* There are five levels, and you may change them at any time. How much each changes is our own guess: you do 2, 1.5, 1, 0.75 or 0.5 times the harm and suffer 0.5, 0.75, 1, 1.5 or 2 times as much. Experience is always the same. On the hardest, the fight for the town is hardly won by shooting alone.
- *Falls.* A fall of more than about eight and a half metres hurts, one of twelve kills.
- *Running.* You run at two thirds of the pace of the original (230 units a second, there 344), and nobody else runs faster than you. Every way takes half as long again.
- *Weight.* Who carries too much can only walk. What a task needs weighs nothing, and cannot be put down, stored or sold.
- *Putting down.* What you put down lies there while you are near and for five hours of the story after, ten minutes at the clock; sixteen heaps at most. Most of it looks like a small bag.
- *Filling up again.* Sellers have new goods twice a week, and plants grow again after three days if you are away. Nothing else comes back.
- *Perks.* In the opening a normal run reaches level 2 (or level 3 with luck), killing everyone reaches level 5 (level 6 with the experience perk), and level 8 cannot be reached. Nine of the 10 traits do all that they do in the original's opening; the tenth, the one about glasses, takes away and gives nothing for wearing them, and its page does not say so. All 11 perks of level 2 work. Of the 29 perks of levels 4 to 8, 11 work, 4 work in part, and 14 change nothing yet; their pages say so.
- *Food and medicine.* Eight of the 65 kinds do something more in the original that is not there. Four of these do nothing here, though one of the four can still become a habit.
- *Sleeping and waiting.* An hour of sleep heals everything, limbs too (except in hardcore mode). Beds have owners, and in those of others nobody sleeps.
- *Talks.* Spoken lines wait until their voice recording finishes before advancing. While choices are shown, CIRCLE leaves the talk wherever an answer only ends it; where no answer does, one line says so.
- *Fights.* A shot that misses troubles nobody who was not your enemy. Who sleeps does not wake from a noise. Who has only teeth or a blade cannot reach you on a high rock, and does not run away from there either. What others threw and nobody set off is gone when you leave the place.
- *Day and night.* Outdoors, the light, sky and horizon change with the hour; this can be turned off in Options, and rooms stay as they are. The shadows baked into the ground stay where they are at half past three.
- *Map.* The book has a page with a map, near and far, and the mark of the task that you follow. If the map's picture could not be taken from your copy, it shows a grid instead.
- *Terminals.* Locked terminals that you have the Science skill for open a word-guessing hacking page using our own word list, with four tries, bracket pairs that remove duds or restore tries, and permanent lockout on the fourth miss.

**Ours, not in the original**
- *Five weapons and one remedy at hand.* Left and right on the d-pad bring only the weapons that you gave a place to in the bag (R2 on them), five at most, and up uses only the one thing to eat, drink or inject that you put there. A new game begins with none; what you chose is saved.
- *Aim lock on L1.* Holds the camera on an active enemy (or switches targets with the right stick) while fighting. Without the lock, while the option is on, a gun shot within 1.5 degrees of a visible enemy (26 cm at 10 m) gently steers to the nearest part of their body (never to a friend or through a wall).
- *Aiming by hand and R3 walk.* Looking with the right stick begins slowly and turns faster as you push further. Holding L1 with a gun out lets the d-pad aim finely (6 degrees a second, then 20 after 0.4 s). Pressing R3 switches between walking and running.
- *Soft ground shadows.* Drawn people and animals cast a soft round shadow onto the ground beneath them.
- *Changing difficulty at any time.* Five levels from the pause menu, with multipliers listed above.
- *Optional button and fight hints.* Can be turned off in the options menu.
- *Where the files lie on the disc.* At the outer edge of a DVD, where it is read faster. On a drive that cannot keep the empty part of such an image small, the image is made with `--inner-dvd` by itself.
- *Two saves on a card.* Every new save replaces the older of the two, so a save that fails never costs the last good one.
- *The title.* Behind the logo stands a picture of a place of the opening. With the mark on Continue it is the place where your game waits, or else that of the newest save; on Load that of the newest save, and in the list of saves that of the save under the mark.

**What can go another way than you want, as in the original**
- Hardly anybody is safe from harm. If the one who teaches you to shoot dies before the fight for the town, the lessons have failed and so has the task to defend it, and the game says so; with the other side that fight can still be had. If you only say that you have learned enough, the lessons end, and both sides are open. Animals can kill them, too, when you let them wait.
- A plant that a task needs can be eaten or sold. The quick button for healing leaves the last one alone; the book does not. Both plants of the task by the campfire grow in other places, too, and again after three days where they were picked; only the first ones are marked.
- Who dies while they speak ends the sentence.
- When you die you return to the last moment without an enemy, with the health that you had in it, but at least a quarter. To go further back, load a save.
- If your last blow or dynamite wins you a level just as you die, you are not taken back. You stand there with a few points of health and nothing can hurt you any more. Load a save from before.

**Saved games.** One of this version may not go on in a later one. The disc that made it still loads it: keep that disc image, and use another card for the new one, for a card keeps two saves and each new one replaces the older. The same rule would apply to a disc made from a copy in another language, though none has been tried.

**Never tried:** a console, a disc burnt on a DVD, a copy of the game in another language than English or from elsewhere than a shop for PC.

**Image size:** opening disc images use an outer-edge DVD layout by default for faster reads. Measured on the disc of 1 January, the image shows as about 4.19 GB (4,194,304,000 bytes; Windows calls that 3.90 GB, the program 4000 MB) and takes about 0.70 GB (703,332,352 bytes) on NTFS or other drives that support sparse files; copying it elsewhere (or onto FAT32/exFAT) may expand it to 4.19 GB. Where a drive does not support sparse files, the converter automatically writes the small inner-edge layout instead and prints one line explaining why. Pass `--inner-dvd` to force the small layout (for example, for a disc burned at home).

**How long the first disc takes:** 111 minutes on a PC with 16 cores that was busy with other work as well, with up to 5.5 GB of memory. With the PC free it is faster; that has not been measured for this version. The kept files make the next one in about three minutes. A PC with 8 GB of memory, or with fewer than ten cores, has not been measured.

The steps one by one are in [development.md](development.md#how-long-a-disc-takes), for who works on it.
