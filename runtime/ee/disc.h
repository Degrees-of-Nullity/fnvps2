// The disc. Reading goes on by itself between calls of disc_turn, while the game does something else.
#pragma once
#include "reads.h"
#include <tamtypes.h>

void disc_start();

// Whole files, waiting for them, and unpacked if they are packed. They end a disc_begin that is under way. Null when that fails.
void *disc_read(const char *name, u32 *size);      // aligned to 64 bytes; free() it
void *disc_read_room(const char *name, u32 *size); // into the region

// A whole file while the game goes on, one at a time. `memory` at a multiple of 64, `most` a multiple of 2,048.
void disc_begin(const char *name, void *memory, u32 most);
enum class Disc : u8 { BUSY, READ, FAILED };
Disc disc_done(u32 *size); // size: of the file, once it is READ
// The same for a part of the disc, whose memory is a multiple of 2,048 long. Its number, for the two below: when anybody
// has begun something else since, that ended it, and it has FAILED.
u32 disc_begin_at(u32 sector, u32 bytes, void *memory);
Disc disc_done(u32 ticket, u32 *size);
void disc_leave(u32 ticket); // gives it up without waiting; `memory` is in use until disc_done says something else than BUSY
// Gives it up. Waits, at most for a piece, until nothing is written to `memory` any more.
void disc_stop();
// Of the land that is drawn, beside a disc_begin of others and behind it: neither ends the other.
void disc_land_begin(u32 sector, u32 sectors, void *memory);
Disc disc_land_done(); // READ and FAILED are said once
void disc_land_stop(); // as disc_stop

// Where a file lies, and part of it. Both wait. False: there is none; it could not be read.
// How much of the file is there already.
u32 disc_there();
bool disc_find(const char *name, u32 *sector, u32 *size);
bool disc_read_sectors(u32 sector, u32 sectors, void *memory);

// Takes what has been read and has the next piece read. Several times a frame, or the drive stands idle between.
void disc_turn();
// The same for a call that waits for what it has asked for: with what others have to do meanwhile, as below.
void disc_wait();
// Called again and again while a call waits; speech must not stop meanwhile.
void disc_meanwhile(void (*work)());
// A second callback run beside `disc_meanwhile` (used by the loading page during load()).
void disc_meanwhile_also(void (*work)());
void disc_meanwhile_tick();
// The queue, for speech; disc_turn after a change.
Reads &disc_queue();
