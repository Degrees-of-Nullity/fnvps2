#pragma once
#include <stdint.h>

#include "input.h"

struct PadState {
    bool connected;
    float move_x, move_y, look_x, look_y; // -1 to 1, right and up are positive
    bool next_room, bars, open; // just pressed: SELECT, START, CROSS
    bool fire, reload;    // held: R1 or R2, SQUARE
    Input input;          // all of it, for the story; there the d-pad belongs to the menus and moves nobody
};

void pad_open();
PadState pad_read();
void pad_shake(uint8_t small, uint8_t large);
