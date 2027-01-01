#include "play.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;

namespace {

constexpr float EYES = 3.0f; // from the head's origin up to the eyes
constexpr float MOST_STEP = 0.1f;

// Milliseconds: one blink in every ROUND, at most LATE after its start, so there are 1.5 to 5 s between two.
constexpr uint32_t ROUND = 3250, LATE = 1750, SHUTS = 70, OPENS = 130;

float soft(float v) { return v * v * (3 - 2 * v); }

uint32_t mixed(uint32_t v) {
    v = (v ^ v >> 16) * 0x45d9f3bu;
    v = (v ^ v >> 16) * 0x45d9f3bu;
    return v ^ v >> 16;
}

// Whom somebody faces who speaks or is spoken to outside of a conversation with the player; 0: nobody.
Form partner(const Game &g, Form who) {
    const story::State &s = *g.story.state;
    if (s.talk.who == who) return player(g);
    for (int i = 0; i < s.speeches; ++i) {
        if (s.speech[i].who == who && s.speech[i].to != who) return s.speech[i].to;
        if (s.speech[i].to == who) return s.speech[i].who;
    }
    return 0;
}

// Two of the acts pass into each other in this time, and an act into the animation.
constexpr float FADE = 0.3f;
// Without a sound the act begins after so many seconds.
constexpr float LATEST = 1.0f;

// What the speaker does next.
uint8_t choose(const Game &g, const Walker &w) {
    const Life &l = g.life;
    const ActLine *line = acts_line(l.acts, l.clip);
    if (line && line->act && l.count == 0 && (acts_of(l.acts, line->act).sits != 0) == (w.sits == 1)) return line->act;
    const ActTo to = w.sits == 1 ? ActTo::SITTING : partner(g, w.who) == player(g) ? ActTo::PLAYER : ActTo::SOMEBODY;
    return uint8_t(acts_choose(l.acts, to, line ? line->mood : 0, mixed(l.clip * 64 + l.count + w.who * 65599u)));
}

void gesture_step(Game &g, const Walker &w, Living &v, bool speaks, float dt) {
    Gesture &a = v.gesture;
    a.time += dt;
    const Foe *foe = minds_of(g, w.who);
    const bool may = speaks && g.life.begun && !w.creature && w.down <= 0.0f && (w.role == ANIMATION_IDLE || w.role == ANIMATION_SIT) && !(foe && foe->enemy);
    if (!may) {
        a.act = 0;
        return;
    }
    if (a.act) {
        const Act &now = acts_of(g.life.acts, a.act);
        if (now.loops || a.time < float(now.poses - 1) / now.rate - FADE) return;
    }
    a.act = choose(g, w);
    ++g.life.count;
    a.time = 0.0f;
    a.shown = 0;
}

void gesture_show(const ActsHeader *acts, const Walker &w, Gesture &a, Joint *pose, float dt) {
    if (!acts || (!a.act && !(a.weight > 0.0f))) return;
    if (a.act != a.shown) {
        memcpy(a.held, a.now, sizeof a.held);
        a.shown = a.act;
        a.mix = a.weight > 0.0f ? 0.0f : 1.0f;
    }
    a.weight = fminf(fmaxf(a.weight + (a.act ? dt : -dt) / FADE, 0.0f), 1.0f);
    if (a.act) {
        a.mix = fminf(a.mix + dt / FADE, 1.0f);
        acts_sample(acts, acts_of(acts, a.act), a.time, a.now);
        if (a.mix < 1.0f)
            for (uint32_t b = 0; b < ACT_BONES; ++b) turn_between(a.held[b], a.now[b], soft(a.mix), a.now[b]);
    }
    acts_apply(w.file, a.now, soft(a.weight), pose);
}

void eyes_of(const Walker &w, float out[3]) {
    memcpy(out, w.body.feet, sizeof w.body.feet);
    out[2] += w.file->height * (w.sits ? 0.7f : 0.92f);
}

} // namespace

float life_blink(uint32_t clock, uint32_t number) {
    clock += mixed(number) % (ROUND * 64);
    const uint32_t round = clock / ROUND, at = clock % ROUND, begins = mixed(round * 65599u + number) % LATE;
    if (at < begins || at >= begins + SHUTS + OPENS) return 0.0f;
    const uint32_t t = at - begins;
    return t < SHUTS ? float(t) / float(SHUTS) : float(SHUTS + OPENS - t) / float(OPENS);
}

void life_step(Game &g, float dt) {
    Life &l = g.life;
    l.clock += uint32_t(dt * 1000.0f + 0.5f);
    for (int i = 0; i < g.heard_count; ++i) {
        const Heard &h = g.heard[i];
        if (h.kind == Heard::LINE) l.speaks = h.who, l.clip = h.clip, l.since = 0.0f, l.begun = false, l.count = 0;
        else if (h.kind == Heard::HUSH) l.speaks = 0;
    }
    l.since += dt;
    l.begun |= g.mouth > 0.0f || l.since > LATEST;
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        Living &v = l.list[i];
        if (v.who != g.people.list[i].who) v = {}, v.who = g.people.list[i].who;
        v.waited += dt;
        if (v.who && l.acts) gesture_step(g, g.people.list[i], v, l.speaks == v.who, dt);
    }
}

void life_show(Game &g, uint32_t place, Joint *pose, Actor &a) {
    const Walker &w = g.people.list[place];
    Living &v = g.life.list[place];
    a.open = a.shut = 0.0f;
    if (v.who != w.who || w.creature) return;
    const story::State &s = *g.story.state;
    const uint16_t flags = g.story.placed_now(w.who).flags;
    const bool dead = flags & story::DEAD, sleeps = !dead && (flags & story::ASLEEP || w.sits == 2);
    const bool speaks = g.life.speaks == w.who && !dead;
    if (speaks) a.open = fminf(fmaxf(g.mouth, 0.0f), 1.0f);

    float eye[3];
    eye_of(g, eye);
    const float x = w.body.feet[0] - eye[0], y = w.body.feet[1] - eye[1];
    if (!dead && x * x + y * y < BLINK_NEAR * BLINK_NEAR) a.shut = sleeps && !speaks && s.talk.who != w.who ? 1.0f : life_blink(g.life.clock, w.who);

    const float dt = fminf(v.waited, MOST_STEP);
    v.waited = 0.0f;
    gesture_show(g.life.acts, w, v.gesture, pose, dt);
    Neck neck;
    if (!neck_read(w.file, pose, neck)) return;
    const Foe *foe = minds_of(g, w.who);
    const bool may = !dead && !sleeps && w.down <= 0.0f && !(foe && foe->enemy);
    // Everything from here on as the person sees it from their feet.
    const float c = cosf(w.body.yaw), sn = sinf(w.body.yaw);
    float to[3], face[3];
    neck.at[2] += EYES;
    const auto own = [&](const float *at) {
        const float dx = at[0] - w.body.feet[0], dy = at[1] - w.body.feet[1];
        to[0] = c * dx + sn * dy, to[1] = c * dy - sn * dx, to[2] = at[2] - w.body.feet[2];
    };
    bool sees = false;
    const Form with = may ? partner(g, w.who) : Form(0), told = with ? with : may ? w.look : Form(0);
    if (told && told != player(g)) {
        const Walker *other = people_find(g, told);
        if (other && other->who != w.who) eyes_of(*other, face), own(face), sees = true;
        v.looks = false;
    }
    if (may && !sees) {
        head_of(g, face);
        own(face);
        const float dx = to[0] - neck.at[0], dy = to[1] - neck.at[1], dz = to[2] - neck.at[2], far = sqrtf(dx * dx + dy * dy + dz * dz);
        v.looks = told != 0 || (far < (v.looks ? LOOK_KEEP : LOOK_NEAR) && fabsf(atan2f(dy, dx)) < (v.looks ? LOOK_ROUND : LOOK_AHEAD));
        sees = v.looks;
    } else if (!may) v.looks = false;
    gaze_step(v.gaze, neck, sees ? to : nullptr, dt);
    gaze_apply(v.gaze, neck, pose);
}

} // namespace play
