#include "lock_on.h"
#include "play.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;

namespace {

constexpr float PI = 3.14159265f;
constexpr float CONE_SQ = lock_tune::CONE_RAD * lock_tune::CONE_RAD;
constexpr float TAN_CONE = 0.36397023f; // tan(20 deg)
constexpr float CLOSE_SQ = 150.0f * 150.0f;
constexpr float BEHIND_LEN = 107.87029f; // sqrt(28^2 + 6^2 + 104^2)
float wrap(float a) { return a > PI ? a - 2 * PI : a < -PI ? a + 2 * PI : a; }
float clamp_f(float v, float lo, float hi) { return fminf(fmaxf(v, lo), hi); }
float dist_sq(const float a[3], const float b[3], float z_add) {
    const float dx = a[0] - b[0], dy = a[1] - b[1], dz = a[2] + z_add - b[2];
    return dx * dx + dy * dy + dz * dz;
}
bool shoots_gun(const story::Weapon &w) { return w.kind >= story::WEAPON_PISTOL && w.kind <= story::WEAPON_LAUNCHER; }

void clear_target(Lock &l) {
    l.who = 0;
    l.slot = -1;
    l.seen_stage = 0;
    l.unseen = l.ray_wait = l.hold_learn = 0.0f;
    l.learned_this_lock = false;
}

void drop_world(Lock &l) {
    clear_target(l);
    if (!l.l1) l.after_drop = AfterDrop::NONE, l.world_left = 0.0f;
    else if (l.after_drop != AfterDrop::HARD) l.after_drop = AfterDrop::WORLD, l.world_left = lock_tune::WORLD_GRACE;
}

// Unified selector for initial press (!flick) and right-stick switch (flick).
int pick_best(const LockSlot *slots, int count, bool flick, Form cur_who, int cur_slot, bool right) {
    const float ref = flick && cur_who && cur_slot >= 0 && cur_slot < count ? slots[cur_slot].side : 0.0f;
    int best = -1;
    float best_k = 0.0f;
    for (int i = 0; i < count; ++i) {
        const LockSlot &s = slots[i];
        if (!s.who || !s.alive || !s.enemy || !s.in_reach || !s.seen) continue;
        if (!flick) {
            if (s.in_cone && (best < 0 || s.angle < slots[best].angle || (s.angle == slots[best].angle && s.dist2 < slots[best].dist2))) best = i;
        } else {
            const float k = right ? s.side - ref : ref - s.side;
            if (s.who != cur_who && k > 0.0f && (best < 0 || k < best_k)) best = i, best_k = k;
        }
    }
    return best;
}

void lock_onto(Lock &l, int idx, const LockSlot &s) {
    l.who = s.who;
    l.slot = int8_t(idx);
    l.seen_stage = 0;
    l.unseen = l.world_left = l.hold_learn = 0.0f;
    l.ray_wait = lock_tune::RAY_INTERVAL;
    l.after_drop = AfterDrop::NONE;
    l.aim_part = 0.21f; // ~0.55 height (center chest)
    l.learned_this_lock = false;
}

// Reuses aiming_gather's e.side (tan(dyaw)) and e.off (angle^2) so no extra trig runs here.
int build_slots(Game &g, const float eye[3], float reach, LockSlot out[PEOPLE], bool &any_cone) {
    memset(out, 0, sizeof(LockSlot) * PEOPLE);
    aiming_gather(g, reach);
    const Aiming &a = g.aiming;
    const float r2 = reach * reach;
    int n = 0;
    any_cone = false;
    for (int i = 0; i < a.count; ++i) {
        const AimEnemy &e = a.enemies[i];
        const int p = int(e.place);
        const Walker &w = g.people.list[p];
        if (!w.who || !w.file) continue;
        const float dist2 = dist_sq(w.body.feet, eye, w.file->height * 0.6f);
        // At arm's length (<150 u), check horizontal angle only so short enemies at the feet still lock.
        const bool in_cone = dist2 < CLOSE_SQ ? fabsf(e.side) <= TAN_CONE : e.off <= CONE_SQ;
        const bool in_reach = dist2 <= r2;
        out[p] = {e.who, true, true, in_reach, true, in_cone, e.off, dist2, e.side};
        any_cone |= in_reach && in_cone;
        if (p + 1 > n) n = p + 1;
    }
    return n;
}

// Lazily verifies line of sight using aiming_look_at so only the chosen candidate costs rays.
void mark_best_seen(Game &g, LockSlot slots[PEOPLE], int count, bool flick, Form cur_who, int cur_slot, bool right) {
    for (;;) {
        const int idx = pick_best(slots, count, flick, cur_who, cur_slot, right);
        if (idx < 0) return;
        bool free = false;
        for (int i = 0; i < g.aiming.count; ++i) {
            AimEnemy &e = g.aiming.enemies[i];
            if (e.place != idx) continue;
            aiming_look_at(g, e);
            free = e.is == AimEnemy::FREE;
            break;
        }
        if (free) return;
        slots[idx].seen = false;
    }
}

void fill_locked_slot(Game &g, const float eye[3], float reach, float dt, LockSlot slots[PEOPLE], int &slot_count) {
    Lock &l = g.lock;
    LockSlot &s = slots[l.slot];
    s.who = 0;
    if (l.slot + 1 > slot_count) slot_count = l.slot + 1;
    if (!aiming_alive(g, l.slot, l.who)) return;
    const Walker &tw = g.people.list[l.slot];
    const float dist2 = dist_sq(tw.body.feet, eye, tw.file->height * 0.6f);
    s.who = l.who;
    s.alive = s.enemy = true;
    s.in_reach = dist2 <= reach * reach;
    s.seen = l.seen_stage == 0;
    if (s.in_reach && (l.ray_wait -= dt) <= 0.0f) {
        s.seen = aiming_sees_slot(g, l.slot, l.who, eye);
        l.ray_wait = lock_tune::RAY_INTERVAL;
    }
}

} // namespace

void lock_reset(Lock &l) {
    memset(static_cast<void *>(&l), 0, sizeof l);
    l.slot = -1;
    l.flick_armed = true;
}

void lock_drop_hard(Lock &l, bool l1_held) {
    clear_target(l);
    l.l1 = l1_held;
    l.after_drop = l1_held ? AfterDrop::HARD : AfterDrop::NONE;
    l.world_left = 0.0f;
}

void lock_drop_load(Lock &l, bool l1_held) {
    lock_drop_hard(l, l1_held);
    l.vats_who = 0;
    l.flick_armed = true;
    l.has_target = l.has_second = l.vats_ready = false;
    l.learn_pulse = 0;
}

bool lock_update(Lock &l, const LockIn &in) {
    const float dt = in.dt > 0.0f ? in.dt : 0.0f;
    l.learn_pulse = 0;
    if (in.load) return lock_drop_load(l, in.l1_held), false; // Load
    if (fabsf(in.stick_x) < lock_tune::FLICK_LOW) l.flick_armed = true; // StickReturn
    if (in.l2_pressed && !in.vats && in.alive && !in.page) { // OpenVats (#62.3)
        l.vats_who = l.who;
        return lock_drop_hard(l, in.l1_held), false;
    }
    if (!in.l1_held) return lock_drop_hard(l, false), false; // ReleaseL1
    const bool ok = in.opt_lock && in.alive && !in.page && !in.vats;
    // Raise < 1 (#91.2): while only raising is missing, wait without consuming L1 or setting HARD.
    if (in.raising && !l.l1 && ok) return false;
    // CanLock: reloading intentionally does NOT block lock (#62.2).
    if (!(ok && in.gun_ok)) return lock_drop_hard(l, true), false;
    if (!l.l1) { // PressL1
        lock_drop_hard(l, false);
        l.l1 = true;
        const int idx = pick_best(in.slots, in.slot_count, false, 0, -1, false);
        if (idx >= 0) lock_onto(l, idx, in.slots[idx]);
        return false;
    }
    if (l.who) { // Revalidate active target
        const LockSlot *s = l.slot >= 0 && l.slot < in.slot_count ? &in.slots[l.slot] : nullptr;
        if (!s || s->who != l.who || !s->alive || !s->enemy || !s->in_reach) drop_world(l);
        else if (s->seen) l.unseen = 0.0f, l.seen_stage = 0;
        else if ((l.unseen += dt) >= lock_tune::UNSEEN_DROP) drop_world(l);
        else l.seen_stage = 1;
    }
    if (!l.who && l.after_drop == AfterDrop::WORLD && (l.world_left -= dt) <= 0.0f) { // WorldDropExpires (#62.1)
        l.world_left = 0.0f;
        l.after_drop = AfterDrop::NONE;
    }
    // Flick (#62.1): only while locked or within 2 s world-drop window (both exclude NONE free aim and HARD drop).
    if (l.flick_armed && (l.who || l.after_drop == AfterDrop::WORLD) && fabsf(in.stick_x) >= lock_tune::FLICK_HIGH) {
        const int idx = pick_best(in.slots, in.slot_count, true, l.who, l.slot, in.stick_x > 0.0f);
        l.flick_armed = false;
        if (idx >= 0) {
            lock_onto(l, idx, in.slots[idx]);
            l.learn_pulse |= uint8_t(1u << 2);
            return true;
        }
    }
    return false;
}

void lock_step(Game &g, const Input &in, float dt, bool busy, bool stands_still) {
    if (!g.aims) return;
    Lock &l = g.lock;
    const bool vats = aiming_sees(g.aiming);
    const bool page = busy || stands_still || g.menus.page != Page::NONE;
    const bool alive = g.dying <= 0.0f; // gun_ok via weapon_can(g) already checks player HEALTH > 0
    const story::Weapon &w = *g.story.weapon(g.battle.arms.item);
    const bool gun_held = g.battle.arms.out && shoots_gun(w) && weapon_can(g);
    const bool raising = gun_held && g.battle.arms.raise < 1.0f;
    const bool gun_ok = gun_held && !raising;
    const bool l1_held = (in.held & BUTTON_L1) != 0;
    const bool opt = g.menus.options.lock;
    const float reach = aiming_reach(g, w);
    // The stick as it is pushed, not the look: on a pad the look begins slowly (37.1), and a flick is read at once.
    const float push_x = pushed_x(in);
    float eye[3];
    head_of(g, eye);

    LockSlot slots[PEOPLE];
    int slot_count = 0;
    const bool can = l1_held && opt && gun_ok && alive && !page && !vats;
    const bool want_press = can && !l.l1;
    const bool want_flick = can && l.l1 && l.flick_armed && (l.who || l.after_drop == AfterDrop::WORLD) && fabsf(push_x) >= lock_tune::FLICK_HIGH;
    const bool has_slot = l.who && l.slot >= 0 && l.slot < int(PEOPLE);
    const bool hint_tick = g.steps % 8 == 3 && g.menus.options.hints && g.aiming.state == Aiming::OFF;
    bool any_cone = false;
    const bool want_build = want_press || want_flick;
    if (want_build || (hint_tick && opt && gun_held)) slot_count = build_slots(g, eye, reach, slots, any_cone);
    if (hint_tick) {
        l.has_target = any_cone;
        l.has_second = opt && gun_held && l.who && g.aiming.count >= 2;
        l.vats_ready = !g.hints.l2_pressed && aiming_could(g);
    }
    if (can && has_slot && !want_press)
        fill_locked_slot(g, eye, reach, dt, slots, slot_count);
    if (want_build) mark_best_seen(g, slots, slot_count, !want_press, l.who, l.slot, push_x > 0.0f);

    lock_update(l, {dt, opt, gun_ok, raising, g.battle.arms.reload > 0.0f, alive, page, vats, l1_held, push_x, false, false, slots, slot_count});
    if (!l.who || l.slot < 0 || l.slot >= int(PEOPLE)) return;
    const Walker &tw = g.people.list[l.slot];
    if (tw.who != l.who || !tw.file) return;
    l.aim_part = clamp_f(l.aim_part + in.look_y * dt * (g.menus.options.swapped ? -1.5f : 1.5f), 0.0f, 1.0f);
    const float hfrac = lock_tune::PITCH_LOW + l.aim_part * (lock_tune::PITCH_HIGH - lock_tune::PITCH_LOW);
    const float dx = tw.body.feet[0] - eye[0], dy = tw.body.feet[1] - eye[1], dz = tw.body.feet[2] + tw.file->height * hfrac - eye[2];
    const float h2 = dx * dx + dy * dy;
    // Fade behind-view shoulder offset smoothly inside 64 u so close targets never clamp/whip (#97.1).
    const float s = (g.behind.on ? g.behind.far * (1.0f / BEHIND_LEN) : 0.0f) * fminf(h2 * (1.0f / (64.0f * 64.0f)), 1.0f);
    // Exact shoulder offset for behind_from (28 right, 6 up), scaled by walls.
    const float rx = s * 28.0f, ry = s * 6.0f, fwd2 = fmaxf(h2 - rx * rx, 1.0f), fwd = sqrtf(fwd2);
    const float tyaw = atan2f(dy, dx) + atan2f(rx, fwd);
    const float tpitch = clamp_f(atan2f(dz, fwd) - atan2f(ry, sqrtf(fmaxf(fwd2 + dz * dz - ry * ry, 1.0f))), -1.3f, 1.3f);
    const float step_max = lock_tune::TURN_RATE * dt;
    g.me.yaw = wrap(g.me.yaw + clamp_f(wrap(tyaw - g.me.yaw), -step_max, step_max));
    g.me.pitch += clamp_f(tpitch - g.me.pitch, -step_max, step_max);
    if (!l.learned_this_lock && (l.hold_learn += dt) >= lock_tune::LEARN_HOLD) l.learned_this_lock = true, l.learn_pulse |= uint8_t(1u << 1);
}

} // namespace play
