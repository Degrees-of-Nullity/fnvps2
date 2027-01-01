# Our own engine, or Tyra

Asked by the author on 2026-12-24: many PS2 games of today are built with Tyra, or with TyraX, which goes on from it; should we depend on one of
them? Both were read as source and documents (Tyra `b4be27a`, TyraX `56498049`), neither was built or run.

**Decided on 2026-12-24 by the author: we keep our own engine and make it fit.** TyraX stays a source of measurements and ideas.

| | Tyra | TyraX | Ours |
|---|---|---|---|
| Alive | since 2025 only its README has changed | very much: 1,280 commits since 2026-07 | |
| What it is for | small games with content of their own | an editor for games of one's own; it writes C++ for each | reads what the converter made of the player's copy; the engine stays the same |
| Bytes a corner in memory | 48: place, picture, colour, 16 each | 49.5 (3,712 for 75) | 15.1 (1,088 for 72) |
| People | mixes two shapes | bones | bones |
| A large world | none seen | by zones that the author sets, one file a picture | from every square of the land what can be seen, worked out on the PC |
| Needed to build | VCL, which belongs to Sony | OpenVCL; on Windows by way of WSL | ps2dev, on Windows |
| Licence | Apache 2.0 | Apache 2.0 | GPL 3.0, which may take from both when the source is named |

In TyraX the streaming of zones, saving and finding a way are in the code that the editor writes, not in its engine: taking the engine alone would not bring them.
What would be lost with a change: the parts that are tested on the PC, and what is proved of VU1's program.

## What it measured on a console
We have no console until the game is nearly done, so this is the only outside check of `cost-model.md`. These are numbers of *their* code.

| | Theirs, on a PS2 | Our model |
|---|---|---|
| A line that is not in the data cache | about 42 cycles; to write 52 | about 40 |
| The same for instructions | about 50 | not counted |
| `FlushCache(0)` | about 1,000 cycles with nothing to write, 1,900 with a small packet; reading again not counted | 3,000 / 9,000 / 20,000, once a picture: too dear perhaps, but it is 0.03 ms of 33 |
| Waiting for memory, of the EE's work in their heaviest drive | **about 10.4 of 13 ms** | time in PCSX2 x 1 / 2 / 4 |

**The last row matters.** PCSX2 has no cache misses. Without them their 13 ms would be about 2.6: five times as long on a console, more than our worst case of four.
Our heaviest look outdoors takes the EE 14.6 ms in PCSX2 (`cost-model.md`), so 30 pictures a second hold there only up to a factor of **2.3**. Our code need not be like theirs
(1,280 commits of features, calls for each object; ours goes through tables made on the PC), but nothing we have measured shows that it is better.

So the number to know is how many cache lines our own code misses in a picture, instructions and data. It can be counted without a console, by playing what the EE reads through a
model of its two caches (16 KB and 8 KB, two ways, lines of 64 bytes). Only then is it worth changing the order of code or data.

## Sources
- Tyra: https://github.com/h4570/tyra
- TyraX: https://github.com/doctorspider42/tyraX ; its `docs/tyrax2-night-ee-2026-10-12.md` (misses, their price), `docs/stapip-bag-cost.md`,
  `docs/vu1-and-dma-cache-cost.md` (`FlushCache`), `docs/baked-vif-stream.md` (bytes a corner)
