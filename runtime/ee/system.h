#pragma once
#include "room.h"
#include <tamtypes.h>

struct DiscIndex {
    char magic[4]; // DISC
    u32 version, video, rooms; // version 3; video: 0 as the console, 1 NTSC, 2 PAL
    u32 fighters;              // clay figures in every room; 0: only to walk around
    u32 ids[];                 // of the rooms, as doors name them
};

// Restarts the I/O processor, loads the modules for controllers and memory cards that are built into the program, and starts the disc drive.
void system_start();
u32 cycles();
constexpr u32 EE_MHZ = 294; // 294.912
