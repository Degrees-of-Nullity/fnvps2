// Everything that one can touch, for tries.rs: what there is, the player put before it, and what the story tells while it is used.
#include "playing.h"
#include "ray.h"
#include "save.h"

#include <math.h>
#include <string.h>

using story::Form;

struct TryThing { // as in tries.rs
    uint32_t id;
    int32_t form, type, count, flags, now, script, thing, room, leads, visible, items, shape;
};
struct TryTalk {
    int32_t who, speaking, answers, at, choosing, topic[story::ANSWERS], line[story::ANSWERS], ends[story::ANSWERS];
};

extern "C" {
// Something placed; false: there are no more.
int tries_thing(const Playing *p, int i, TryThing *out) {
    const story::Story &s = p->game.story;
    if (uint32_t(i) >= story::count(s.file, story::PLACED)) return 0;
    const story::Placed &q = story::table<story::Placed>(s.file, story::PLACED)[i];
    const story::PlacedNow &now = s.placed[i];
    const bool thing = s.is(q.base, story::Kind::THING);
    int items = 0;
    for (uint32_t f = 1; f < story::count(s.file, story::FORMS) && q.type == story::PLACED_CONTAINER; ++f)
        if (s.is(Form(f), story::Kind::ITEM)) items += s.count_of(q.form, Form(f)) > 0;
    int script = 0; // 1: it has one, 2: that one listens to who uses it
    if (q.instance != story::NO_INSTANCE) {
        const story::Script &of = story::table<story::Script>(s.file, story::SCRIPTS)[story::table<story::Instance>(s.file, story::INSTANCES)[q.instance].script];
        const story::Block *b = story::table<story::Block>(s.file, story::BLOCKS) + of.first_block;
        script = 1;
        for (int k = 0; k < of.blocks; ++k)
            if (b[k].event == story::ON_ACTIVATE) script = 2;
    }
    bool taken = false;
    for (uint32_t k = 1; k < story::count(s.file, story::PLACED); ++k)
        if (const story::PersonNow *w = s.person(story::table<story::Placed>(s.file, story::PLACED)[k].form)) taken |= w->seat == q.form;
    *out = {s.forms[q.form].id, q.form, q.type, q.count, q.flags, now.flags, script | (taken ? 4 : 0),
            thing ? story::table<story::Thing>(s.file, story::THINGS)[s.index(q.base)].flags : 0,
            play::room_of(p->game, now.place), q.other ? int(play::room_of(p->game, q.other)) : -1, s.visible(q.form), items,
            q.size > 0 && (q.type != story::PLACED_ITEM || q.model != story::NO_BODY || q.flags & story::PLACED_LOOSE)};
    return 1;
}
// To where it is. False: that room is not there.
int tries_go(Playing *p, Form f) {
    const story::PlacedNow &now = p->game.story.placed_now(f);
    return play::play_go(p->game, now.place, now.at, 0);
}
// The player before it, looking at it: the n-th place around it where one can stand. -1: there are no more, 0: not at this one.
int tries_spot(Playing *p, Form f, int n) {
    constexpr int AROUND = 16;
    static const float FAR[] = {70, 105, 145, 45};
    if (n >= AROUND * int(sizeof FAR / sizeof *FAR)) return -1;
    play::Game &g = p->game;
    float middle[3];
    if (const play::Walker *w = play::people_find(g, f)) {
        memcpy(middle, w->body.feet, sizeof middle);
        middle[2] += w->down > 0.5f ? 15 : w->sits == 2 ? 45 : w->file->height * (w->sits ? 0.55f : 0.7f);
    } else {
        const story::Placed &q = play::placed(g, f);
        for (int k = 0; k < 3; ++k) middle[k] = (q.size > 0 ? q.middle[k] - q.at[k] : 0) + g.story.placed_now(f).at[k];
    }
    const float a = play::turned(g.story.placed_now(f).yaw) + float(n % AROUND) * 6.2831853f / AROUND, far = FAR[n / AROUND];
    const float from[3] = {middle[0] + cosf(a) * far, middle[1] + sinf(a) * far, middle[2] + 60}, down[3] = {0, 0, -1};
    RayHit hit;
    if (!ray_room(g.room, from, down, 260, hit) || hit.normal[2] < 0.6f) return 0;
    Player me{};
    me.feet[0] = from[0], me.feet[1] = from[1], me.feet[2] = from[2] - hit.distance + 1;
    me.grounded = true;
    for (int i = 0; i < 6; ++i) player_move(me, g.room, {}, 1.0f / 30);
    me.eye_lag = 0; // stands there for a while already
    if (!me.grounded || fabsf(me.feet[0] - from[0]) + fabsf(me.feet[1] - from[1]) > 25) return 0;
    float eye[3];
    player_eye(me, eye);
    const float x = middle[0] - eye[0], y = middle[1] - eye[1];
    me.yaw = atan2f(y, x), me.pitch = atan2f(middle[2] - eye[2], sqrtf(x * x + y * y));
    if (me.pitch < -1.35f) me.pitch = -1.35f;
    if (me.pitch > 1.35f) me.pitch = 1.35f;
    g.story.persons[0].seat = 0;
    g.me = me;
    return 1;
}
// From now on it is written down what the story tells. After every playing_take anew.
void tries_listen(Playing *p) {
    p->told.clear();
    p->game.story.trace_to = p;
    p->game.story.trace = [](void *to, const char *what, int a, int b, float c) {
        Playing *q = static_cast<Playing *>(to);
        const story::Header *file = q->game.story.file;
        const bool named = !strcmp(what, "lacks") && a == 0 && b > 0 && uint32_t(b) < story::count(file, story::TEXTS);
        q->told.push_back({what, named ? story::text(file, story::Text(b)) : "", a, b, c});
    };
}
int tries_told(const Playing *p, int i, PlayingTold *out) {
    if (size_t(i) >= p->told.size()) return 0;
    *out = p->told[size_t(i)];
    return 1;
}
void tries_talk(const Playing *p, TryTalk *t) {
    const story::Story &s = p->game.story;
    const story::Talk &k = s.state->talk;
    *t = {k.who, k.speaking, k.answers, p->game.menus.at[0], p->game.menus.choosing, {}, {}, {}};
    for (int i = 0; i < k.answers; ++i) t->topic[i] = k.answer[i].topic, t->line[i] = k.answer[i].line, t->ends[i] = k.answer[i].ends;
}
// Bit 0: a page, a script or a way to somewhere else holds the player; bit 1: a script has forbidden to walk; bit 2: a save is not possible.
int tries_held(const Playing *p) {
    const play::Game &g = p->game;
    return (g.menus.page != Page::NONE || g.story.halted() || g.travels || g.eyes.sight ? 1 : 0) | (g.story.state->player.held_controls & 1 ? 2 : 0) | (play::save_can(g) ? 0 : 4);
}
// All pieces that somebody has.
int tries_pieces(const Playing *p, Form who) {
    const story::Story &s = p->game.story;
    int n = 0;
    for (uint32_t f = 1; f < story::count(s.file, story::FORMS); ++f)
        if (s.is(Form(f), story::Kind::ITEM)) n += s.count_of(who, Form(f));
    return n;
}
} // extern "C"
