// The controller, for everything that the player steers: walking, and the menus.
#pragma once
#include <stdint.h>

enum Button : uint16_t {
    BUTTON_CROSS = 1, BUTTON_CIRCLE = 2, BUTTON_SQUARE = 4, BUTTON_TRIANGLE = 8, BUTTON_UP = 16, BUTTON_DOWN = 32, BUTTON_LEFT = 64, BUTTON_RIGHT = 128,
    BUTTON_L1 = 256, BUTTON_R1 = 512, BUTTON_L2 = 1024, BUTTON_R2 = 2048, BUTTON_L3 = 4096, BUTTON_R3 = 8192, BUTTON_START = 16384, BUTTON_SELECT = 32768
};
struct Input {
    float move_x, move_y, look_x, look_y; // the sticks, -1 to 1; right and up are positive
    uint16_t held, pressed;               // Buttons; pressed: they went down just now
    bool from_pad = false;                // A controller wrote it, keys and sticks alike (ee/pad.cpp). What a bot writes is not from one.
    // 37.1: the right stick as the pad reads it, before the look begins slowly: -1 to 1. What is read at once and is no turn of the view
    // takes this, not the look: the flick that changes the enemy of a lock (62.1), and the turning of one's own body in the page of looks
    // (9.33), where a page is no look. A bot leaves it at nothing: what it writes is not slowed.
    float push_x = 0.0f, push_y = 0.0f;
};

// The right stick as it is pushed: by a pad before the look begins slowly (37.1); by a bot as it wrote its look, which is not slowed.
inline float pushed_x(const Input &in) { return in.from_pad ? in.push_x : in.look_x; }
inline float pushed_y(const Input &in) { return in.from_pad ? in.push_y : in.look_y; }
