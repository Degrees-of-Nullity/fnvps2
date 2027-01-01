// The right stick as the pad reads it (`runtime/core/stick.h`), for Rust: law 37.1.
#include "playing.h"

extern "C" {
// From now the pushes of the right stick in an input go through `stick_look` before the game sees them (37.1), as in ee/pad.cpp.
// Off: the game sees them as they are. Both begin with the stick at rest.
void playing_pad(Playing *p, int32_t on) {
    p->by_pad = on != 0;
    p->stick[0] = p->stick[1] = {};
}
// One axis from rest: `count` pictures of `dt` seconds, the i-th while the stick is pushed `push[i]` (-1 to 1, as the pad reads it).
// What it gave in each picture goes to `out[i]`: a share of the speed of turning.
void playing_stick_shares(float *out, const float *push, float dt, int32_t count) {
    core::Stick s;
    for (int32_t i = 0; i < count; ++i) out[i] = core::stick_look(s, push[i], dt);
}
}
