// A fake of the console's library of the pad, for `runtime/ee/pad.cpp` on the PC (law 37.1): the sticks are where it was told, what it
// was told is held, and the clock goes as told. The file itself is the console's.
#include "pad.h"

#include <libpad.h>

namespace {
bool there;
bool gone;
bool digital;
uint16_t held;
padButtonStatus where;
uint32_t clock;
} // namespace

extern "C" {
int padInit(int) { return 0; }
int padPortOpen(int, int, void *) { return there ? 1 : 0; }
int padGetState(int, int) { return gone ? PAD_STATE_DISCONN : PAD_STATE_STABLE; }
int padSetMainMode(int, int, int, int) { return 1; }
int padRead(int, int, padButtonStatus *s) {
    *s = where, s->mode = uint8_t(digital ? 4 << 4 : 7 << 4), s->btns = uint16_t(0xffff ^ held); // a button held reads as 0
    return 1;
}
int padInfoAct(int, int, int, int) { return 0; } // no motors
int padSetActAlign(int, int, const char *) { return 0; }
void padSetActDirect(int, int, const char *) {}

typedef struct PadReading { // as `PadReading` in playing.rs
    int32_t connected;
    float look[2], walk[2]; // right and up are positive
    uint16_t held, pressed;
    float push[2]; // 37.1: the stick as pushed, before the look begins slowly
} PadReading;
void playing_pad_fake_open(int32_t on) { there = on != 0; pad_open(); }
// What the pad will say from now: `lost` 0: it is there; 1: it is gone; 2: it is a pad without sticks. `buttons`: bits of `libpad.h`.
void playing_pad_fake(int32_t lost, uint32_t buttons, int32_t lh, int32_t lv, int32_t rh, int32_t rv, uint32_t cycles) {
    gone = lost == 1, digital = lost == 2, held = uint16_t(buttons), clock = cycles;
    where = {}, where.ljoy_h = uint8_t(lh), where.ljoy_v = uint8_t(lv), where.rjoy_h = uint8_t(rh), where.rjoy_v = uint8_t(rv);
}
PadReading playing_pad_fake_read() {
    const PadState s = pad_read();
    PadReading r{};
    r.connected = s.connected;
    r.look[0] = s.look_x, r.look[1] = s.look_y, r.walk[0] = s.move_x, r.walk[1] = s.move_y;
    r.push[0] = s.input.push_x, r.push[1] = s.input.push_y;
    r.held = s.input.held, r.pressed = s.input.pressed;
    return r;
}
}

uint32_t cycles() { return clock; } // the time, as runtime/ee/system.cpp tells it
