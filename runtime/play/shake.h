// Controller vibration state (laws 24.4 and 24.5). Pure logic: events in, two motors out, no console headers.
#pragma once
#include <stdint.h>

namespace play {

constexpr float SHAKE_MOST = 0.6f; // longest a motor may run without a new event (24.5)

struct Shake {
    float left;           // seconds remaining, always in [0, SHAKE_MOST]
    uint8_t small, large; // DualShock 2 motors: small is 0/1, large is 0..255
    bool enabled;         // from Options::shake, default true
};

void shake_clear(Shake &);
void shake_event(Shake &, uint8_t small, uint8_t large, float seconds);
void shake_fire(Shake &);
void shake_hit(Shake &, float lost_fraction); // lost_hp / health_most
void shake_blast(Shake &, float nearness);    // 1 at centre, 0 at edge
void shake_step(Shake &, float dt, bool silence);

} // namespace play
