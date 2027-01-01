// One stretch on foot with the player's own legs, for Rust: can one get away again from wherever one can get to?
#include "playing.h"

#include <math.h>
#include <mutex>
#include <string.h>

// The land there is loaded, and all doors stand open: whoever comes to one can open it, from both sides.
static bool stand(Playing *p, const float *at) {
    static std::mutex one; // the engine sorts what is there in memory that all games share
    if (p->game.land && land_square(p->land_file, at) != p->land.now) {
        const std::lock_guard<std::mutex> mine(one);
        if (!playing_stand(p, at)) return false;
    }
    for (int i = 0; i < p->game.solid_count; ++i) p->game.solids[i].open = 1;
    return true;
}

extern "C" {
// Walks ahead for so long, or jumps ahead, and falls until something carries; `to` is where, and how deep the deepest fall was. 0: stands there; 1: this is not on the disc; 2: fell out of the world, or falls on and on.
int traps_go(Playing *p, const float *from, float yaw, int jumps, float seconds, float *to) {
    constexpr float DT = 1.0f / 30.0f, FALLS = 8.0f;
    if (!stand(p, from)) return 1;
    Player b{};
    memcpy(b.feet, from, sizeof b.feet);
    b.yaw = yaw, b.grounded = true;
    player_move(b, p->game.room, {}, 0.001f);
    for (int i = 0; i < 30 && !b.grounded; ++i) player_move(b, p->game.room, {}, DT); // nobody jumps from the air
    if (jumps) player_jump(b);
    float top = b.feet[2], deep = 0;
    for (float t = 0; t < seconds || !b.grounded; t += DT) {
        if (t > seconds + FALLS) return 2;
        const float x = b.feet[0], y = b.feet[1];
        player_move(b, p->game.room, {1, 0, 0, 0}, DT);
        if (fabsf(b.feet[0] - x) + fabsf(b.feet[1] - y) > 100.0f) return 2; // put back at the start
        if (!stand(p, b.feet)) return 1;
        top = fmaxf(top, b.feet[2]);
        if (b.grounded) deep = fmaxf(deep, top - b.feet[2]), top = b.feet[2];
    }
    memcpy(to, b.feet, sizeof b.feet);
    to[3] = deep;
    return 0;
}
} // extern "C"
