// What lies under the middle of the picture, and the words below it: what it is, what CROSS does with it, where a door leads and how hard a lock is.
#include "menu_inner.h"
#include "play.h"
#include "lock.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;
using story::Kind;
using story::PlacedNow;

namespace {

constexpr float REACH = 180, NEAR_BELOW = 120, BELOW = 80; // NEAR_BELOW: how far away what the look passes over is still meant; BELOW: how far below

struct Box { Frame frame; float half[3]; }; // the frame's place is its middle

// The box is known as a direction from its middle to its corner: 15 steps from upright to level, 17 around, from 1 on.
void shape(uint8_t code, float size, float half[3]) {
    constexpr float RIGHT = 1.57079633f;
    if (!code) {
        half[0] = half[1] = half[2] = size * 0.577f;
        return;
    }
    const float down = float((code - 1) / 17) * RIGHT / 14, round = float((code - 1) % 17) * RIGHT / 16;
    half[0] = size * sinf(down) * fabsf(cosf(round)), half[1] = size * sinf(down) * sinf(round), half[2] = size * fabsf(cosf(down));
}

struct Meets { float off, at[3]; }; // how far the look passes beside the box, and the point of the box that it meets or comes nearest to

Meets meets(const Box &b, const float from[3], const float ahead[3]) {
    float o[3], d[3], begin = 0, end = 1e6f;
    const float to[3] = {from[0] - b.frame.at[0], from[1] - b.frame.at[1], from[2] - b.frame.at[2]};
    for (int k = 0; k < 3; ++k) {
        o[k] = dot(to, b.frame.axis[k]), d[k] = dot(ahead, b.frame.axis[k]);
        const float by = 1 / (fabsf(d[k]) < 1e-6f ? 1e-6f : d[k]), p = (-b.half[k] - o[k]) * by, q = (b.half[k] - o[k]) * by;
        begin = fmaxf(begin, fminf(p, q)), end = fminf(end, fmaxf(p, q));
    }
    Meets m{};
    float q[3];
    if (begin <= end) {
        for (int k = 0; k < 3; ++k) q[k] = o[k] + d[k] * begin;
    } else { // from the line to the box and back, which comes nearer each time
        float along = fmaxf(-dot(o, d), 0), off2 = 0;
        for (int n = 0; n < 8; ++n) {
            float a[3];
            for (int k = 0; k < 3; ++k) a[k] = o[k] + d[k] * along, q[k] = fminf(fmaxf(a[k], -b.half[k]), b.half[k]);
            const float w[3] = {q[0] - a[0], q[1] - a[1], q[2] - a[2]}, v[3] = {q[0] - o[0], q[1] - o[1], q[2] - o[2]};
            off2 = dot(w, w);
            along = fmaxf(dot(v, d), 0);
        }
        m.off = sqrtf(off2);
    }
    for (int k = 0; k < 3; ++k) m.at[k] = b.frame.at[k] + q[0] * b.frame.axis[0][k] + q[1] * b.frame.axis[1][k] + q[2] * b.frame.axis[2][k];
    return m;
}

Box upright(const float *feet, float low, float high, float wide) {
    return {{{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {feet[0], feet[1], feet[2] + (low + high) / 2}}, {wide, wide, (high - low) / 2}};
}

Box box_of(const Game &g, const story::Placed &p, const PlacedNow &now) {
    Box b;
    if (p.type == story::PLACED_DOOR && !p.other)
        for (int i = 0; i < g.solid_count; ++i) {
            const Solid &s = g.solids[i];
            if (s.form != p.form) continue;
            b.frame = frame_of(g, s);
            for (int k = 0; k < 3; ++k) b.half[k] = (s.high[k] - s.low[k]) / 2;
            float at[3];
            for (int k = 0; k < 3; ++k) at[k] = b.frame.at[k];
            for (int k = 0; k < 3; ++k)
                for (int i2 = 0; i2 < 3; ++i2) at[k] += (s.high[i2] + s.low[i2]) / 2 * b.frame.axis[i2][k];
            memcpy(b.frame.at, at, sizeof at);
            return b;
        }
    const float middle[3] = {p.middle[0] + now.at[0] - p.at[0], p.middle[1] + now.at[1] - p.at[1], p.middle[2] + now.at[2] - p.at[2]};
    const float turn[3] = {p.turn[0], p.turn[1], now.yaw};
    b.frame = standing(middle, turn);
    shape(p.shape, p.size, b.half);
    return b;
}

} // namespace

// Somebody or something is under the cross when the look goes through its box, or passes it as near as a hand moves; among several the smallest, which lies on
// or before the others. If nothing is, what stands low and close below the look is meant: a gate, a couch, somebody who lies there.
Form look_for(const Game &g) {
    float eye[3], head[3];
    eye_of(g, eye);
    head_of(g, head);
    const float c = cosf(g.me.pitch), ahead[3] = {cosf(g.me.yaw) * c, sinf(g.me.yaw) * c, sinf(g.me.pitch)};
    const float past = (head[0] - eye[0]) * ahead[0] + (head[1] - eye[1]) * ahead[1] + (head[2] - eye[2]) * ahead[2];
    if (past > 0) // seen from behind: only what lies before the player counts
        for (int k = 0; k < 3; ++k) eye[k] += ahead[k] * past;
    // Whether something is in the way costs most, and on a table lie many things: the likeliest is tried first, and mostly it is the only one.
    struct Likely { Form f; float score, at[3]; } likely[16];
    int waiting = 0;
    float best = 1e6f;
    Form found = 0;
    bool below = false;
    const auto decide = [&] {
        while (waiting) {
            int first = 0;
            for (int i = 1; i < waiting; ++i)
                if (likely[i].score < likely[first].score) first = i;
            const Likely l = likely[first];
            if (l.score >= best) break;
            if (free_way(g, eye, l.at, 4)) {
                best = l.score, found = l.f;
                break;
            }
            likely[first] = likely[--waiting];
        }
        waiting = 0;
    };
    const auto consider = [&](Form f, Box b, float size) {
        const float top = b.frame.at[2] + fabsf(b.frame.axis[0][2]) * b.half[0] + fabsf(b.frame.axis[1][2]) * b.half[1] + fabsf(b.frame.axis[2][2]) * b.half[2];
        if (below) { // as if it reached up to the eyes
            if (eye[2] <= top || eye[2] - top > BELOW || b.frame.axis[2][2] < 0.9f) return;
            const float up = (eye[2] - top) / 2 + 1;
            b.frame.at[2] += up, b.half[2] += up;
        }
        Meets m = meets(b, eye, ahead);
        const float to[3] = {m.at[0] - head[0], m.at[1] - head[1], m.at[2] - head[2]}, far = sqrtf(dot(to, to));
        if (far > (below ? NEAR_BELOW : REACH) || m.off > (below ? 0 : 3 + far * 0.04f)) return;
        if (below) m.at[2] = top;
        // Of two alike that lie on each other the one whose middle is nearer to the look.
        const float w[3] = {b.frame.at[0] - eye[0], b.frame.at[1] - eye[1], b.frame.at[2] - eye[2]}, along = dot(w, ahead), aside = sqrtf(fmaxf(dot(w, w) - along * along, 0));
        const float score = below ? far : fminf(size, 100) + 10 * m.off + fminf(aside, 100) * 0.3f;
        if (score >= best) return;
        if (waiting == 16) decide();
        if (score < best) likely[waiting++] = {f, score, {m.at[0], m.at[1], m.at[2]}};
    };
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    for (int pass = 0; pass < 2 && !found; ++pass) {
        below = pass == 1;
        for (const Walker &w : g.people.list) {
            if (!w.who) continue;
            const float *feet = w.body.feet, height = w.file->height;
            if (w.down > 0.5f || w.sits == 2) consider(w.who, upright(feet, w.sits == 2 ? 30.0f : 0.0f, w.sits == 2 ? 60.0f : 30.0f, 30), 20);
            else consider(w.who, upright(feet, 0, height * (w.sits ? 0.72f : 1.0f), 16), 20);
        }
        for (int i = 0; i < g.here_count; ++i) {
            const story::Placed &p = all[g.here[i]];
            // Of what notices who steps into it only what can be seen has a size: a trap.
            if ((p.type < story::PLACED_DOOR && p.type != story::PLACED_TRIGGER) || (p.type == story::PLACED_ITEM && (below || (p.model == story::NO_BODY && !(p.flags & story::PLACED_LOOSE)))) || p.size <= 0 || p.form == seat_of(g)) continue;
            const PlacedNow &now = g.story.placed[g.here[i]];
            const float x = p.middle[0] + now.at[0] - p.at[0] - head[0], y = p.middle[1] + now.at[1] - p.at[1] - head[1], z = p.middle[2] + now.at[2] - p.at[2] - head[2], near = REACH + p.size;
            const float along = fmaxf(x * ahead[0] + y * ahead[1] + z * ahead[2], 0), far2 = x * x + y * y + z * z, off = p.size + (below ? BELOW + near : 12);
            // The ball around it first, which is cheap. A door that swings may have left it.
            if (far2 >= near * near || (p.type != story::PLACED_DOOR && far2 - along * along > off * off) || !g.story.visible(p.form) || (g.story.refuses(p.form) && p.type != story::PLACED_DOOR)) continue; // no plant that was picked, no machine that is done for
            consider(p.form, box_of(g, p, now), p.size);
        }
        decide();
    }
    // Whoever fights the player, or would, has nothing to say. What stands behind them is not meant either.
    for (const Walker &w : g.people.list)
        if (found && w.who == found && !(g.story.placed_now(found).flags & story::DEAD) && minds_me(g, w)) return 0;
    return found;
}

namespace {

// What a lock asks for. Null: it is open.
const char *locked(const Game &g, Form f, menu::Words w) {
    static const char *const hard[] = {"very easy", "easy", "average", "hard", "very hard", ""};
    const story::Placed &p = placed(g, f);
    if (!(g.story.placed_now(f).flags & story::LOCKED)) return nullptr;
    const story::Shut shut = g.story.shut(f);
    if (shut == story::Shut::OPEN) return "Unlock";
    if (shut == story::Shut::KEY) return "Locked: needs its key";
    w.add(shut == story::Shut::PICK ? "Pick the lock: " : "Locked: "), w.add(hard[story::lock_class(p.lock)]);
    if (shut == story::Shut::PIN) w.add(", and no pin");
    if (shut == story::Shut::SKILL) w.add(", needs "), w.number(story::lock_needs(p.lock)), w.add(" "), w.add(menu::value_name(g.story, story::LOCKPICK));
    return w.to;
}

bool terminal_shut(const Game &g, Form f) {
    const story::Placed &p = placed(g, f);
    if (p.type != story::PLACED_ACTIVATOR || !p.other) return false;
    if (g.story.placed_now(f).flags & story::OPEN) return false;
    if (p.key && g.story.count_of(player(g), p.key) > 0) return false;
    return p.lock > 0 || story::lock_class(p.lock) == story::LOCK_CLASSES;
}

} // namespace

bool useless(const Game &g, Form f) {
    const story::Placed &p = placed(g, f);
    if (g.story.refuses(f)) return true;
    if (terminal_shut(g, f) && (g.story.placed_now(f).flags & story::HACK_LOCKED)) return true;
    if (p.type == story::PLACED_FURNITURE) return p.count && taken(g, f);
    return p.type == story::PLACED_DOOR && p.other && !(g.story.placed_now(f).flags & story::LOCKED) && room_of(g, p.other) == story::NO_ROOM;
}

const char *verb(const Game &g, Form f, char *into, uint32_t size) {
    const story::Placed &p = placed(g, f);
    const PlacedNow &now = g.story.placed_now(f);
    switch (p.type) {
    case story::PLACED_PERSON: return now.flags & story::DEAD ? "Search" : now.flags & story::ASLEEP || p.flags & story::PLACED_SILENT ? nullptr : "Talk";
    case story::PLACED_DOOR: {
        if (g.story.refuses(f)) return "Will not open now"; // a script holds it until the story has come so far
        if (const char *shut = locked(g, f, {into, size})) return shut;
        if (!p.other) return now.flags & story::OPEN ? "Close" : "Open";
        if (room_of(g, p.other) == story::NO_ROOM) return "Not on this disc";
        const story::Place &to = story::table<story::Place>(g.story.file, story::PLACES)[g.story.index(p.other)];
        const char *name = story::text(g.story.file, to.name);
        if (!*name) return to.world ? "Go outside" : "Open";
        menu::Words w(into, size);
        w.add("To: "), w.add(name);
        return into;
    }
    case story::PLACED_ITEM: return "Take";
    case story::PLACED_CONTAINER:
        if (const char *shut = locked(g, f, {into, size})) return shut;
        return "Search";
    case story::PLACED_FURNITURE: return !p.count ? "Use" : taken(g, f) ? "Taken" : p.count == 2 ? "Lie down" : "Sit";
    case story::PLACED_ACTIVATOR:
        if (!terminal_shut(g, f)) return "Use";
        if (now.flags & story::HACK_LOCKED) return "Locked out";
        {
            static const char *const hard[] = {"very easy", "easy", "average", "hard", "very hard", ""};
            const story::Shut shut = g.story.shut(f);
            menu::Words w(into, size);
            if (shut == story::Shut::KEY) return "Locked: needs its key";
            if (shut == story::Shut::SKILL) {
                w.add("Locked: "), w.add(hard[story::lock_class(p.lock)]), w.add(", needs "), w.number(story::lock_needs(p.lock)), w.add(" "), w.add(menu::value_name(g.story, story::SCIENCE));
                return w.to;
            }
            w.add("Hack: "), w.add(hard[story::lock_class(p.lock)]);
            return w.to;
        }
    default: return "Use";
    }
}

} // namespace play
