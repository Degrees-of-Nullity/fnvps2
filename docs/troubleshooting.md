# When something does not work

For players. The program says in words what is wrong and usually what helps. This page is for when that was not enough. If your case is not here, open an issue and say what you did, what the screen said, and which version you have. Please do not attach the disc image or any file of the game.

## Starting the program

**Windows says it protected your PC.** The program is not signed, so Windows does not know it. Click "More info", then "Run anyway". If you want to be sure that you have the file that was published, compare its hash with the one on the release page. In PowerShell, in the folder of the zip:

    Get-FileHash fnvps2-0.1.0.zip

**A virus scanner blocks or deletes it.** It is a new and unknown program, and scanners distrust those. It does not go to the internet. If you would rather not make an exception, you can build it from the source ([development.md](development.md)).

**"The engine, kiln.elf, is missing."** The program was started from inside the zip, or only `fnvps2.exe` was unpacked. Unpack all files into one folder.

## Finding the game

**"Fallout: New Vegas was not found through Steam, GOG or the game's own installer", or it found the wrong one.** Choose the folder yourself: the one that has `FalloutNV.exe` in it. In Steam, right-click the game, then Manage, then Browse local files. In a terminal, add `--game "D:\Games\..."`.

**"The game is not complete", "is damaged or not all there".** Let the shop's program repair it. In Steam, right-click the game, then Properties, Installed Files, Verify integrity. In GOG Galaxy: Manage installation, then Verify / Repair.

**It says that this is the folder of Mod Organizer or Vortex.** Give it the game's own folder. Mods that a manager keeps elsewhere are not used.

**You have mods in the game's Data folder.** Changed models and pictures there are used, and nobody has tried which of them work. If something looks wrong or the disc cannot be made, try with a game without mods.

**Your copy is not in English, or not from Steam.** Only an English copy from Steam has been tried. The letters of this version are enough for English, French, German, Italian and Spanish; with any other language the program refuses. Tell us how it went.

## Making the disc

**It takes very long.** The first disc took 111 minutes on a PC with 16 cores that was busy with other work as well; more than half of that was the land outdoors. A slower PC needs longer. You can stop at any time, and the next start goes on from there.

**The PC gets hot, loud or slow.** Choose "Gently" in the window, or add `--threads 4` in a terminal. It takes longer.

**It says that memory is low, or it stops by itself.** The program needs up to 5.5 GB of memory for itself, and for some minutes it asks Windows for up to 8 GB, a part of which may lie in the page file. Close the browser and other large programs, and start it again; what is done is kept.

**It says there is too little room.** The image and the kept files need about 2 GB on an NTFS drive, and 4 GB free are asked for to be safe. Choose another drive for the image if this one is full.

**The image is shown as 4 GB.** Most of it is empty space, so that the game lies where a DVD is read fastest, and NTFS does not store it. The real size is about 0.7 GB. If you copy it to a USB stick or another kind of drive, it can really take 4 GB. For a small image, make it in a terminal:

    .\fnvps2 opening my.iso --inner-dvd

**You want to begin again from nothing.** Delete the folder `fnvps2-cache` beside the image. The next disc then takes as long as the first.

## In PCSX2

Version 2.8 was used for all tests.

**PCSX2 asks for a BIOS.** It needs the BIOS of a console. Use the one of your own. We cannot give you one or say where to get one.

**No button does anything.** Set up a controller or keys under Settings, Controllers. The buttons of the game are in [guide.md](guide.md).

**"The memory card is not formatted."** That is normal for a new card. Choose Save again, then Yes, the second line. It is asked once.

**"There is no memory card."** Settings, Memory Cards, and put a card into slot 1.

**A save state of PCSX2 does not load any more.** Those may stop working after an update of PCSX2 or of the disc. Save on the memory card instead, from the pause menu.

**A save of an older version does not go on.** That can happen in every new version for now. The disc that made the save still loads it, so keep that image, and use a new card for the new disc.

**A thing outdoors appears a moment late.** This can happen after a run or a quick turn, because the land is read from the disc while you walk. If whole houses are missing or you see holes, that is a fault; please tell us where.

**Something of the original is not there.** The list of what is missing or different is in [release.md](release.md#what-is-not-there-or-not-right-yet).

## On a real console

Nobody has tried it yet. If you do, we would like to know what happens, even if it does nothing at all. `runtime/bench` makes a disc that measures a console ([experiments.md](experiments.md)).
