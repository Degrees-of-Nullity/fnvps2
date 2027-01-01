#include "pad.h"

#include "stick.h"
#include "system.h"

#include <libpad.h>

namespace {
alignas(64) char buffer[256];
bool opened;
bool act_checked;
bool has_motors;
bool act_aligned;
uint8_t last_small, last_large;
core::Stick look[2]; // the right stick, for looking (docs/invariants.md, 37.1)
uint32_t read_at;   // the clock at the reading before: the look rises over time, not over pictures
bool read_before;   // there was a reading just before: not the first, and not the first after the controller was gone

float raw(unsigned char v) { return (static_cast<float>(v) - 127.5f) / 127.5f; }

float axis(unsigned char v) {
    const float f = raw(v);
    return f > -0.25f && f < 0.25f ? 0.0f : f;
}
} // namespace

void pad_open() {
    padInit(0);
    opened = padPortOpen(0, 0, buffer) != 0;
}

PadState pad_read() {
    static bool analog_asked;
    if (!opened) return {};
    const int state = padGetState(0, 0);
    if (state != PAD_STATE_STABLE && state != PAD_STATE_FINDCTP1) {
        // Changing the mode also leaves the stable state for a moment: ask again only after the
        // controller was really gone.
        if (state == PAD_STATE_DISCONN) analog_asked = false, act_checked = false, has_motors = false, act_aligned = false, last_small = last_large = 0, look[0] = look[1] = core::Stick{}, read_before = false; // the rise begins again: so does its time
        return {};
    }
    if (!analog_asked) {
        padSetMainMode(0, 0, PAD_MMODE_DUALSHOCK, PAD_MMODE_LOCK);
        analog_asked = true;
    }
    padButtonStatus s;
    if (padRead(0, 0, &s) == 0) return {};
    // How long the picture before took: the look rises over time, not over pictures.
    const uint32_t now = cycles();
    const float since = read_before ? static_cast<float>(now - read_at) / (EE_MHZ * 1e6f) : 0.0f;
    read_at = now, read_before = true;
    PadState out{};
    out.connected = true;
    float push_x = 0.0f, push_y = 0.0f;
    if ((s.mode >> 4) == 7) {
        if (!act_checked) {
            has_motors = padInfoAct(0, 0, -1, 0) != 0;
            act_checked = true;
        }
        if (has_motors && !act_aligned) {
            static const char align[6] = {0, 1, char(0xff), char(0xff), char(0xff), char(0xff)};
            if (padSetActAlign(0, 0, align) != 0) act_aligned = true;
        }
        out.move_x = axis(s.ljoy_h);
        out.move_y = -axis(s.ljoy_v);
        out.look_x = core::stick_look(look[0], raw(s.rjoy_h), since);
        out.look_y = -core::stick_look(look[1], raw(s.rjoy_v), since);
        push_x = axis(s.rjoy_h), push_y = -axis(s.rjoy_v); // as the game read the stick before (37.1)
    }
    const unsigned held = 0xffff ^ s.btns; // pressed buttons read as 0
    out.input = {out.move_x, out.move_y, out.look_x, out.look_y, 0, 0, true, push_x, push_y}; // the push of the stick apart from the look
    out.move_x += ((held & PAD_RIGHT) != 0) - ((held & PAD_LEFT) != 0);
    out.move_y += ((held & PAD_UP) != 0) - ((held & PAD_DOWN) != 0);
    static unsigned before = 0xffff; // a button held since before the start does not count
    const unsigned pressed = held & ~before;
    before = held;
    static constexpr struct { uint16_t pad; Button button; } BUTTONS[] = {
        {PAD_CROSS, BUTTON_CROSS}, {PAD_CIRCLE, BUTTON_CIRCLE}, {PAD_SQUARE, BUTTON_SQUARE}, {PAD_TRIANGLE, BUTTON_TRIANGLE}, {PAD_UP, BUTTON_UP}, {PAD_DOWN, BUTTON_DOWN},
        {PAD_LEFT, BUTTON_LEFT}, {PAD_RIGHT, BUTTON_RIGHT}, {PAD_L1, BUTTON_L1}, {PAD_R1, BUTTON_R1}, {PAD_L2, BUTTON_L2}, {PAD_R2, BUTTON_R2}, {PAD_L3, BUTTON_L3},
        {PAD_R3, BUTTON_R3}, {PAD_START, BUTTON_START}, {PAD_SELECT, BUTTON_SELECT}};
    for (const auto &b : BUTTONS) {
        if (held & b.pad) out.input.held |= b.button;
        if (pressed & b.pad) out.input.pressed |= b.button;
    }
    out.next_room = pressed & PAD_SELECT;
    out.bars = pressed & PAD_START;
    out.open = pressed & PAD_CROSS;
    out.fire = held & (PAD_R1 | PAD_R2);
    out.reload = held & PAD_SQUARE;
    return out;
}

void pad_shake(uint8_t small, uint8_t large) {
    if (!opened || !has_motors || !act_aligned) return;
    small = small ? 1 : 0;
    if (small == last_small && large == last_large) return;
    char act[6] = {char(small), char(large), 0, 0, 0, 0};
    padSetActDirect(0, 0, act);
    last_small = small;
    last_large = large;
}
