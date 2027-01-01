// Console-side TITLES.DAT v2 loader for title background and save-place previews (laws 47.2, 51.1, 51.2, #181).
#pragma once
#include "menu.h"

namespace play {
struct Game;
struct Keeper;
}

// Reads TITLES.DAT v2 sector 0, picks a random title picture from [0, title_count)
// (0 when deterministic, never repeating last_shown otherwise), checks CRC-32, uploads to
// SHEET_TITLE, and immediately frees the 132 KiB transfer buffer.
// Missing file, bad header/CRC, or title_count == 0 leaves the room fallback (`menus.titled = false`).
bool title_view_enter(Menus &menus, bool deterministic);

// Call once per frame right BEFORE keep_saves(). Handles background hover listing, ASK_LOAD
// cursor save-place picture lookup, 1/3 s fade-in, restoring the same title view on New game/Options,
// and clean handoff when the player opens ASK_LOAD or leaves Title (#180.3, #181).
// Returns true when an internal hover-prefetch card list op is in flight.
bool title_view_tick(play::Game &game, play::Keeper &keeper, bool allow_card);

// Clears SHEET_TITLE state and frees the Title-only header buffer when leaving the title screen.
void title_view_leave(Menus &menus);
