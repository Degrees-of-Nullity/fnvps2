#include "play.h"
#include "ball.h"
#include "gait.h"
#include "scratch.h"

#include <math.h>
#include <string.h>

namespace play {

namespace {

constexpr float PI = 3.14159265f, RIGHT = 28.0f, UP = 6.0f, BACK = 104.0f, GOES_BACK = 110.0f; // units a second
constexpr float TURN = 9.0f, WALKS = 20.0f, RUNS = 140.0f, STILL_RUNS = 115.0f;
constexpr float ALOFT = 30000.0f, TALL = 400.0f, ASIDE = 130.0f; // on the page of looks: how high the eye is, how many pixels tall the body, and how far right of the middle
constexpr float TURNS = 2.6f, NEARS = 1.4f, NEAREST = 2.4f, CHIN = 0.88f; // there: radians a second, how fast one comes near and by how much, and what is in the middle then
// Light from above and one side, or the body would be one flat colour.
constexpr RoomSpot LAMP = {{150, 144, 134}, 110, {82, -46, 82}, 0};
constexpr uint16_t NO_CHANGING = 8; // story::Player::held_controls: the view

float angle(float a) { return a > PI ? a - 2 * PI : a < -PI ? a + 2 * PI : a; }

} // namespace

float behind_free(const Game &g, const float *from, const float *dir, float reach) {
    reach = ball_room(g.room, from, dir, reach, BALL_NEAR);
    for (int i = 0; i < g.solid_count && reach > 0.0f; ++i)
        if (g.story.visible(g.solids[i].form)) reach = ball_box(frame_of(g, g.solids[i]), g.solids[i].low, g.solids[i].high, from, dir, reach, BALL_NEAR);
    return reach;
}

float behind_from(const Game &g, float yaw, float pitch, float far, float eye[3]) {
    float head[3];
    head_of(g, head);
    if (const float lag = g.me.eye_lag; lag > 0.0f) { // just gone down a step, the head may be too high for the ceiling; from there the ball would go nowhere
        const float up[3] = {0.0f, 0.0f, 1.0f};
        head[2] -= lag;
        head[2] += fmaxf(behind_free(g, head, up, lag + 1.0f) - 1.0f, 0.0f); // not until it touches
    }
    const View v = view_of({{}, yaw, pitch});
    float dir[3];
    for (int k = 0; k < 3; ++k) dir[k] = (v.right[k] * RIGHT + v.up[k] * UP - v.ahead[k] * BACK) / BEHIND_FAR;
    const float all = sqrtf(dot(dir, dir));
    for (float &d : dir) d /= all;
    far = fminf(far, behind_free(g, head, dir, BEHIND_FAR));
    for (int k = 0; k < 3; ++k) eye[k] = head[k] + dir[k] * far;
    return far;
}

void behind_step(Game &g, float dt) {
    Behind &b = g.behind;
    const story::State &s = *g.story.state;
    const bool hit = framed_hit(g), wants = hit ? g.aiming.framed.beside : aiming_shows(g.aiming) ? aiming_plays(g.aiming) && g.aiming.behind : s.player.behind != 0;
    b.on = wants && b.body.file && !g.eyes.sight && !s.talk.who && !(s.player.held_controls & NO_CHANGING);
    b.far = b.on ? behind_from(g, g.me.yaw, g.me.pitch, b.far + GOES_BACK * dt, b.eye) : 0.0f;
    if (b.on && hit) b.far = BEHIND_FAR, memcpy(b.eye, g.aiming.framed.eye, sizeof b.eye); // the whole body is to be seen, wherever the walls are
}

bool behind_front(const Game &g) { return g.menus.page == Page::LOOKS && g.behind.body.file; }
// So far above that nothing of the place is in the picture.
Camera behind_mirror(const Game &g) {
    Camera c{};
    memcpy(c.eye, g.me.feet, sizeof c.eye);
    c.eye[2] += ALOFT;
    c.yaw = g.me.yaw;
    return c;
}

void behind_turn(Game &g, const Input &in, float dt) {
    Behind &b = g.behind;
    if (!behind_front(g)) {
        b.turn = b.near = 0.0f;
        return;
    }
    const auto pushed = [](float v) { return v > 0.2f || v < -0.2f ? v : 0.0f; };
    b.turn = angle(b.turn + pushed(in.look_x) * TURNS * dt);
    b.near = fmaxf(0.0f, fminf(1.0f, b.near + pushed(in.look_y) * NEARS * dt));
}

void behind_body(Game &g, float dt) {
    Walker &w = g.behind.body;
    if (!w.file || !(dt > 0.0f)) return;
    const uint8_t before = w.role;
    const float old_time = w.time;
    if (behind_front(g)) {
        w.role = ANIMATION_IDLE;
        w.down = 0;
        if (GAIT_ON) people_gait(w, false, false, w.body.yaw, w.body.yaw, false);
        return people_animate(w, before, dt, 1.0f);
    }
    const float x = g.me.feet[0] - w.body.feet[0], y = g.me.feet[1] - w.body.feet[1], speed = sqrtf(x * x + y * y) / dt;
    memcpy(w.body.feet, g.me.feet, sizeof w.body.feet);
    const story::Form seat = g.story.persons[0].seat;
    float to = w.body.yaw, rate = 1.0f;
    w.sits = seat ? placed(g, seat).count : 0;
    if (seat) {
        w.role = uint8_t(w.sits == 2 ? ANIMATION_LIE : ANIMATION_SIT);
        w.body.yaw = to = angle(turned(placed(g, seat).yaw));
    } else if (speed > WALKS && speed < 2.0f * PLAYER_SPEED) { // faster: put somewhere else
        const bool creeps = g.me.low && actor_animation(w.file, ANIMATION_CREEP);
        const bool runs = !creeps && speed > (before == ANIMATION_RUN ? STILL_RUNS : RUNS) && actor_animation(w.file, ANIMATION_RUN);
        const AnimationRole goes = creeps ? ANIMATION_CREEP : runs ? ANIMATION_RUN : ANIMATION_WALK;
        w.role = uint8_t(goes);
        rate = g.me.grounded ? speed / people_speed(w, goes) : 0.0f; // the legs hold still in the air
        to = atan2f(y, x);
    } else if ((g.battle.arms.guard > 0 || g.battle.arms.winds > 0) && actor_animation(w.file, ANIMATION_STRIKE)) {
        w.role = ANIMATION_STRIKE; // a throw is drawn back as a blow is
        w.time = GUARD_AT, rate = 0;
    } else w.role = uint8_t(g.me.low ? ANIMATION_CROUCH : g.story.state->player.armed ? ANIMATION_AIM : ANIMATION_IDLE);
    if (const story::Weapon *weapon = g.story.state->player.armed && g.battle.arms.item ? g.story.weapon(g.battle.arms.item) : nullptr) w.holds = weapon->kind;
    if (GAIT_ON && !g.me.grounded && !seat && w.role != ANIMATION_STRIKE && w.role != ANIMATION_HIT) rate = 0.0f;
    if (GAIT_ON) {
        const bool armed = g.story.state->player.armed;
        if (armed) w.gait_flags |= GAIT_ARMED | GAIT_OUT; else w.gait_flags &= uint8_t(~GAIT_OUT);
        const auto soft = [](uint8_t r) { return r == ANIMATION_IDLE || r == ANIMATION_WALK || r == ANIMATION_RUN || r == ANIMATION_AIM || r == ANIMATION_CROUCH || r == ANIMATION_CREEP; };
        const bool in_air = !g.me.grounded || w.gait_air > 0.0f;
        const bool smooth = (armed && (w.gait_flags & (GAIT_WANT | GAIT_ACTIVE | GAIT_ARMED)) != 0) || in_air;
        if (smooth && w.role != before && soft(w.role) && soft(before) && (w.mix < 1.0f || in_air)) {
            w.role = before;
            w.time = old_time;
            rate = (!g.me.grounded && GAIT_ON) ? 0.0f : 1.0f;
        }
    }
    w.down = fminf(g.dying * 1.4f, 1.0f);
    w.body.grounded = g.me.grounded;
    if (w.down > 0) people_rest(g, w);
    else w.ground[2] = 0;
    if (g.story.state->player.armed && !seat) to = g.me.yaw;
    const float by = angle(to - w.body.yaw);
    w.body.yaw = angle(w.body.yaw + fmaxf(-TURN * dt, fminf(TURN * dt, by)));
    if (!people_movement(w, w.role)) w.role = ANIMATION_IDLE;
    if (GAIT_ON) {
        const bool moving = speed > WALKS && (w.role == ANIMATION_WALK || w.role == ANIMATION_RUN || w.role == ANIMATION_CREEP);
        if (moving) w.gait_way = atan2f(y, x);
        const bool want = g.story.state->player.armed && !seat;
        const bool block = sever_mask(g, w.who) != 0;
        people_gait(w, want, moving, w.gait_way, w.body.yaw, block);
    }
    people_animate(w, before, dt, rate);
}

void behind_show(const Game &g, Scene &out, const Plane *screen) {
    const Walker &w = g.behind.body;
    const bool front = behind_front(g);
    float head_pos[3] = {};
    head_of(g, head_pos);
    const float dx = out.camera.eye[0] - head_pos[0], dy = out.camera.eye[1] - head_pos[1], dz = out.camera.eye[2] - head_pos[2];
    const bool talk_far = g.story.state->talk.who != 0 && w.file != nullptr && (dx * dx + dy * dy + dz * dz) >= BEHIND_HIDES * BEHIND_HIDES;
    if (!front && !talk_far && (!g.behind.on || g.behind.far < BEHIND_HIDES)) return;
    SCRATCH Joint pose[ACTOR_BONES];
    float feet[3];
    memcpy(feet, w.body.feet, sizeof feet);
    if (front) {
        const View v = view_of(out.camera);
        const float tall = w.file->height, far = v.scale_y * tall / (TALL * (1.0f + g.behind.near * NEAREST)), aside = ASIDE * far / v.scale_x;
        const float middle = tall * (0.5f + (CHIN - 0.5f) * g.behind.near);
        for (int k = 0; k < 3; ++k) feet[k] = out.camera.eye[k] + v.ahead[k] * far + v.right[k] * aside - v.up[k] * middle;
    }
    const Frame at{{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {feet[0], feet[1], feet[2]}};
    if (view_misses(screen, at, w.extent) || !people_pose(w, pose)) return;
    Actor &a = out.actors[out.actor_count++];
    a.who = PEOPLE;
    a.pose = pose;
    memcpy(a.feet, feet, sizeof a.feet);
    a.yaw = front ? angle(out.camera.yaw + PI + g.behind.turn) : w.body.yaw;
    a.open = a.shut = 0.0f;
    a.parts = nullptr;
    const uint8_t mask = sever_mask(g, player(g));
    a.gone_mask = uint8_t(mask | (g.behind.hides_hair ? ACTOR_GONE_HAIR : 0u));
    a.pick_rgb[0] = a.pick_rgb[1] = a.pick_rgb[2] = 0;
    if (front) { // to be seen, however dark it is in the room, and lit from the side of who looks
        Glow lamp;
        lamp.even = LAMP;
        const View v = view_of(out.camera);
        const float t[3] = {float(LAMP.towards[0]), float(LAMP.towards[1]), float(LAMP.towards[2])};
        for (int k = 0; k < 3; ++k) lamp.even.towards[k] = int8_t(-v.ahead[k] * t[0] + v.right[k] * t[1] + v.up[k] * t[2]);
        light(lamp, w.body.feet, a.lit);
    } else light(g.glow, w.body.feet, a.lit);
    if (g.behind.head_parts > 0 && (mask & 0x03u) == 0 && w.file) {
        const ActorBone *ab = actor_table<ActorBone>(w.file, w.file->bone_offset);
        uint32_t hb = NO_PARENT;
        for (uint32_t i = 0; i < w.file->bones; ++i)
            if (ab[i].role == BONE_HEAD) { hb = i; break; }
        if (hb != NO_PARENT) {
            SCRATCH Bone bones[ACTOR_BONES];
            actor_bones(w.file, pose, actor_place(feet, a.yaw), bones);
            Frame hf{};
            for (int c = 0; c < 3; ++c)
                for (int r = 0; r < 3; ++r) hf.axis[c][r] = bones[hb].column[c][r];
            for (int r = 0; r < 3; ++r) hf.at[r] = bones[hb].column[3][r];
            const float dir_len = sqrtf(dot(a.lit.towards, a.lit.towards));
            const float shade = fmaxf(0.55f, fminf(1.0f, a.lit.flat + 0.5f * dir_len / 127.0f));
            float htint[3];
            for (int k = 0; k < 3; ++k) htint[k] = fminf(MOST_TINT, a.lit.tint[k] * shade);
            for (uint8_t p = 0; p < g.behind.head_parts && out.head_count < 2; ++p)
                out.head[out.head_count++] = {p, hf, {htint[0], htint[1], htint[2]}};
        }
    }
}

} // namespace play
