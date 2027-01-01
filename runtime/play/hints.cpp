#include "hints.h"

#include <math.h>
#include <string.h>

namespace play {
namespace {

struct HintRule {
    float wait;
    uint8_t learns;
    bool needs_lock;
    bool needs_lock_learned;
    bool calm; // outside a fight: a new fight does not show it again, and nobody is reminded
    uint8_t most;
};

constexpr HintRule RULES[FIGHT_HINTS] = {
    {2.0f, 1, false, false, false, HINT_MOST}, // 0: R1 draws weapon
    {3.0f, 2, true, false, false, HINT_MOST},  // 1: L1 hold to lock (F2)
    {3.0f, 1, true, false, false, HINT_MOST},  // 2: right stick flick to next enemy (F2)
    {4.0f, 1, false, true, false, HINT_MOST},  // 3: L2 opens VATS (waits for F2 + targeting branch)
    {20.0f, 1, false, false, true, 1},         // 4: down on the d-pad: wait (standing still, once per start/load)
    {1.0f, 1, false, false, true, HINT_MOST},  // 5: the same in bed: sleep
};

bool allowed_row(const FightHints &h, int i, uint8_t cond) {
    const uint8_t bit = uint8_t(1u << i);
    if (!(cond & bit)) return false;
    if (RULES[i].needs_lock && !h.lock_enabled) return false;
    if (RULES[i].needs_lock_learned) {
        const uint8_t req = h.lock_enabled ? uint8_t(1u << 1) : uint8_t(1u << 0); // #79.4: after Hint 1 if lock is absent
        if (!(h.learned & req)) return false;
    }
    return true;
}

void hide(FightHints &h) {
    if (!h.shown) return;
    h.cooldown[h.shown - 1] = HINT_GAP;
    h.shown = 0;
    h.show_left = 0.0f;
}

} // namespace

void hints_reset(FightHints &h) {
    memset(static_cast<void *>(&h), 0, sizeof h);
    h.enabled = true;
}

void hints_clear_fight(FightHints &h) {
    memset(h.since, 0, sizeof h.since);
    hide(h);
    for (int i = 0; i < FIGHT_HINTS; ++i)
        if (!RULES[i].calm) h.cooldown[i] = 0.0f, h.count[i] = 0;
    h.show_left = 0.0f;
    h.calm = 0.0f;
    h.reminded = 0;
    h.shown = 0;
    h.in_fight = false;
}

uint8_t hints_step(FightHints &h, const HintInput &in) {
    const float dt = in.dt > 0.0f ? in.dt : 0.0f;
    for (int i = 0; i < FIGHT_HINTS; ++i) {
        const uint8_t bit = uint8_t(1u << i);
        h.idle[i] = fminf(h.idle[i] + dt, HINT_FORGET + 1.0f);
        if (in.used & bit) h.idle[i] = 0.0f;
        if (in.done & bit) {
            h.idle[i] = 0.0f;
            if (!(h.learned & bit) && ++h.done[i] >= RULES[i].learns) h.learned |= bit;
            if (h.shown == i + 1) hide(h);
        }
        h.cooldown[i] = fmaxf(h.cooldown[i] - dt, 0.0f);
    }
    if (in.fighting) {
        h.in_fight = true;
        h.calm = 0.0f;
    } else if (h.in_fight && (h.calm += dt) >= HINT_FIGHT_END) {
        hints_clear_fight(h);
    }
    if (!h.enabled) {
        hide(h);
        memset(h.since, 0, sizeof h.since);
        return 0;
    }
    if (h.shown) {
        const int i = h.shown - 1;
        if (in.blocked || !allowed_row(h, i, in.cond)) {
            hide(h);
            return 0;
        }
        if ((h.show_left -= dt) <= 0.0f) {
            hide(h);
            return 0;
        }
        return h.shown;
    }
    if (in.blocked) {
        for (int i = 0; i < FIGHT_HINTS; ++i)
            if (!allowed_row(h, i, in.cond)) h.since[i] = 0.0f;
        return 0;
    }
    for (int i = 0; i < FIGHT_HINTS; ++i) {
        const uint8_t bit = uint8_t(1u << i);
        const bool learned = (h.learned & bit) != 0;
        const bool want = allowed_row(h, i, in.cond) && (learned ? (!RULES[i].calm && h.in_fight && h.idle[i] >= HINT_FORGET && !(h.reminded & bit) && h.count[i] == 0) : (h.count[i] < RULES[i].most && h.cooldown[i] <= 0.0f));
        if (!want) {
            h.since[i] = 0.0f;
            continue;
        }
        h.since[i] += dt;
        if (h.since[i] >= RULES[i].wait) {
            h.since[i] = 0.0f;
            h.shown = uint8_t(i + 1);
            h.show_left = HINT_SHOW;
            ++h.count[i];
            if (learned) h.reminded |= bit;
            return h.shown;
        }
    }
    return 0;
}

} // namespace play
