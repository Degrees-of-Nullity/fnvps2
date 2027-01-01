#pragma once
#include <tamtypes.h>

// The memory for everything that lives as long as a room: one block, taken once, filled from the
// bottom and emptied as a whole. So a room fits or not whatever was loaded before it.
void region_start();          // takes all that is free, but for a reserve for the libraries
void region_release();        // returns the whole block to the heap (e.g. while playing the opening film)
void region_reset();
void *region_take(u32 bytes); // aligned to 64 bytes; null when it is full
u32 region_mark();           // how full it is now,
void region_back(u32 mark);  // and all that was taken since is free again
u32 region_size();           // total bytes owned by the region
u32 region_left();
void *region_spare(); // where that begins
// Temporary slice off the top of the region (for the loading page DMA chain during load()); 0 bytes after region_top_free().
void *region_top_take(u32 bytes);
void region_top_free();
