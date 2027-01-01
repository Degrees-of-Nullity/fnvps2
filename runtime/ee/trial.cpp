#include "trial.h"
#include "disc.h"
#include "region.h"
#include "show.h"
#include "system.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

namespace {

// Written by converter/crates/roomtool/src/trial.rs. Everything counts from the start of the file.
struct Header {
    char magic[4]; // TRIA
    u32 people, things;
    u32 models, models_size; // models for the things
    u32 zero[3];
};
struct Person {
    u32 file, size; // those with the same file have the same numbers
    float feet[3], yaw;
    u32 role; // of the animation
    u32 zero;
};
struct Thing {
    float at[3];
    u32 part;
};

const Header *trial; // null: there is none
Joint (*pose)[ACTOR_BONES];
bool missing;        // so do not look for it with every room
float seconds;

const Person *people_of(const Header *t) { return reinterpret_cast<const Person *>(t + 1); }
const Thing *things_of(const Header *t) { return reinterpret_cast<const Thing *>(people_of(t) + t->people); }
template <class T> const T *at(u32 offset) { return reinterpret_cast<const T *>(reinterpret_cast<const u8 *>(trial) + offset); }

constexpr u32 rgba(u32 r, u32 g, u32 b, u32 a) { return r | g << 8 | b << 16 | a << 24; }

void write_page(Quads &q, const Letters &small) {
    constexpr u32 CLAY = rgba(184, 104, 66, 0x80), DARK = rgba(26, 18, 15, 0x6c), CREAM = rgba(236, 220, 190, 0x80), QUIET = rgba(170, 156, 132, 0x80);
    constexpr int X = 56, Y = 296, WIDTH = 528, HEIGHT = 122, EDGE = 18;
    const Letters large{small.font, FONT_LARGE, small.texture};
    quad_plain(q, X, Y, WIDTH, HEIGHT, DARK);
    quad_plain(q, X, Y, WIDTH, 2, CLAY);
    quad_plain(q, X, Y + HEIGHT - 2, WIDTH, 2, CLAY);
    int y = Y + 8;
    text_write(q, large, X + EDGE, y, "The night shift", WHOLE_TEXT, CREAM);
    static const char right[] = "3 of 7";
    text_write(q, small, X + WIDTH - EDGE - text_width(small, right), y + 7, right, WHOLE_TEXT, QUIET);
    y += static_cast<int>(text_size(large).line) + 2;
    static const char text[] = "The kiln wants wood every quarter of an hour until dawn. If the cone in the spy hole bends before the first bird sings, "
                               "close the damper by a hand\x92s width and wake me.";
    Line lines[3];
    const u32 count = text_break(small, text, WIDTH - 2 * EDGE, lines, 3);
    for (u32 i = 0; i < count && i < 3; ++i, y += static_cast<int>(text_size(small).line)) text_write(q, small, X + EDGE, y, text + lines[i].start, lines[i].length, CREAM);
}

} // namespace

const char *trial_load(RoomSet &set) {
    pose = nullptr;
    if (missing) return nullptr;
    u32 size = 0;
    trial = static_cast<const Header *>(disc_read_room("TRIAL.DAT", &size));
    missing = !trial;
    if (missing) return nullptr;
    auto inside = [size](u32 offset, u32 bytes) { return offset % 16 == 0 && offset <= size && bytes <= size - offset; };
    if (size < sizeof(Header) || memcmp(trial->magic, "TRIA", 4) != 0 || trial->people > MAX_ACTORS || trial->things > MAX_THINGS ||
        size < sizeof(Header) + trial->people * sizeof(Person) + trial->things * sizeof(Thing))
        return "TRIAL.DAT is damaged";
    if (trial->models_size > 0) {
        if (!inside(trial->models, trial->models_size)) return "TRIAL.DAT is damaged";
        set.things = const_cast<ModelHeader *>(at<ModelHeader>(trial->models));
        if (const char *problem = things_check(set.things, trial->models_size)) return problem;
    }
    for (u32 i = 0; i < trial->people; ++i) {
        const Person &p = people_of(trial)[i];
        if (!inside(p.file, p.size)) return "TRIAL.DAT is damaged";
        const auto *file = at<ActorHeader>(p.file);
        u32 k = 0;
        while (k < set.body_count && set.bodies[k] != file) ++k;
        if (k < set.body_count) continue;
        if (const char *problem = actor_check(file, p.size)) return problem;
        set.bodies[set.body_count++] = file;
    }
    pose = static_cast<Joint (*)[ACTOR_BONES]>(region_take(sizeof(Joint) * MAX_ACTORS * ACTOR_BONES));
    if (!pose) return "TRIAL.DAT does not fit in memory";
    set.actors = trial->people;
    return nullptr;
}

u32 trial_people() { return trial ? trial->people : 0; }

void trial_show(Scene &s, const Glow &glow, const Letters &small, u32 people, bool page, float dt) {
    if (!trial || !pose) return;
    seconds += dt;
    for (u32 i = 0; i < people && i < trial->people; ++i) {
        const Person &p = people_of(trial)[i];
        const auto *file = at<ActorHeader>(p.file);
        const ActorAnimation *moves = actor_animation(file, static_cast<AnimationRole>(p.role));
        if (!moves) moves = actor_animation(file, ANIMATION_IDLE);
        if (!moves) continue;
        actor_sample(file, moves, seconds + static_cast<float>(i) * 1.3f, pose[i]); // not all in step
        renderer_dress(i, file);
        Actor &a = s.actors[s.actor_count++];
        a.who = i;
        a.pose = pose[i];
        memcpy(a.feet, p.feet, sizeof a.feet);
        a.yaw = p.yaw;
        a.open = a.shut = 0.0f;
        a.parts = nullptr;
        a.gone_mask = 0;
        a.pick_rgb[0] = a.pick_rgb[1] = a.pick_rgb[2] = 0;
        light(glow, p.feet, a.lit);
    }
    for (u32 i = 0; i < trial->things; ++i) {
        const Thing &t = things_of(trial)[i];
        Placed &p = s.things[s.thing_count++];
        const float c = cosf(seconds), n = sinf(seconds);
        p = {t.part, {{{c, n, 0}, {-n, c, 0}, {0, 0, 1}}, {t.at[0], t.at[1], t.at[2]}}, {}};
        light(glow, t.at, p.tint);
    }
    if (page) write_page(s.quads, small);
}
