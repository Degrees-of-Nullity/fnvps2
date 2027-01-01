// Console glue for on-demand world map tab (format/loads.md, law 30.2).
// Holds 0 B of map data or VRAM outdoors while closed.
#pragma once
#include "play.h"

// Opens or closes the map depending on whether TAB_MAP is currently active in Page::BOOK.
// Sets game.hud.map to the live metadata view while open, or nullptr while closed.
void map_sync(play::Game &game);

// Synchronously releases DMA/VRAM/region_top before load(), film, or shutdown.
void map_close(play::Game &game);
