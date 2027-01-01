// The marks of the compass and the doors behind them, for signs.rs: what the story file says, and what the engine makes of it.
#include "playing.h"
#include "menu_inner.h"

#include <math.h>
#include <string.h>

using story::Form;

struct SignsDoor { // as in signs.rs
    int32_t form, room, behind, usable, locked;
    float at[3], comes[3], middle[3];
};
struct SignsTarget {
    int32_t form, room, holds, kind;
    float at[3];
};

namespace {
struct Unasked { // a tick allows so many conditions, and none goes by here: what is asked meanwhile does not count
    story::Story &s;
    const story::Story was;
    explicit Unasked(story::Story &of) : s(of), was(of) {}
    ~Unasked() { s = was; }
};
} // namespace

extern "C" {
// The entry `i` of everything placed. 0: there are no more, 1: it is no door to anywhere, 2: it is one.
int signs_door(const Playing *p, int i, SignsDoor *out) {
    const story::Story &s = p->game.story;
    if (uint32_t(i) >= story::count(s.file, story::PLACED)) return 0;
    const story::Placed &q = story::table<story::Placed>(s.file, story::PLACED)[i];
    if (q.type != story::PLACED_DOOR || !q.other) return 1;
    const uint16_t room = play::room_of(p->game, q.place), behind = play::room_of(p->game, q.other);
    if (room == story::NO_ROOM || behind == story::NO_ROOM) return 1;
    *out = {q.form, room, behind, s.visible(q.form) && !s.refuses(q.form), s.shut(q.form) != story::Shut::OPEN, {}, {}, {}};
    memcpy(out->at, q.at, sizeof q.at), memcpy(out->comes, q.half, sizeof q.half), memcpy(out->middle, q.middle, sizeof q.middle);
    return 2;
}
int signs_spot(const Playing *p, int i, int *room, float *at) {
    const story::Story &s = p->game.story;
    if (uint32_t(i) >= story::count(s.file, story::PLACED)) return 0;
    *room = play::room_of(p->game, s.placed[i].place);
    memcpy(at, s.placed[i].at, sizeof s.placed[i].at);
    return 1;
}
int signs_first(const Playing *p, int room, const float *from, int to_room, const float *to, float *way) {
    return play::first_door(p->game, uint16_t(room), from, uint16_t(to_room), to, way);
}
void signs_flags(Playing *p, Form f, int on, int off) {
    uint16_t &flags = p->game.story.placed_now(f).flags;
    flags = uint16_t((flags & ~off) | on);
}
// Only this quest runs, and of its goals only the one at place `i` is to be done; `i` below 0: none. False: it has no such goal.
int signs_goal(Playing *p, Form quest, int i, int chosen) {
    story::Story &s = p->game.story;
    for (uint32_t k = 0; k < story::count(s.file, story::QUESTS) && chosen; ++k) s.quests[k].flags &= uint8_t(~story::RUNNING);
    if (chosen) s.state->active_quest = quest;
    const story::Quest &q = story::table<story::Quest>(s.file, story::QUESTS)[s.index(quest)];
    if (i >= q.goals) return 0;
    s.quest_now(quest).flags = story::RUNNING;
    for (int k = 0; k < q.goals; ++k) s.goals[q.first_goal + k] = k == i ? story::GOAL_SHOWN : 0;
    return 1;
}
void signs_show(Playing *p, Form quest, int number, int state) { // as a script does it
    p->game.story.quest_now(quest).flags |= story::RUNNING;
    p->game.story.set_goal(quest, number, state, true);
}
void signs_over(Playing *p, Form quest) { p->game.story.quest_now(quest).flags = story::COMPLETED; }
void signs_stop(Playing *p, Form quest) { p->game.story.quest_now(quest).flags &= uint8_t(~story::RUNNING); }
void signs_state(Playing *p, Form quest, int i, int state) {
    const story::Quest &q = story::table<story::Quest>(p->game.story.file, story::QUESTS)[p->game.story.index(quest)];
    p->game.story.goals[q.first_goal + i] = uint8_t(state);
}
int signs_target(Playing *p, Form quest, int i, int k, SignsTarget *out) {
    story::Story &s = p->game.story;
    const story::Quest &q = story::table<story::Quest>(s.file, story::QUESTS)[s.index(quest)];
    const story::Goal &g = story::table<story::Goal>(s.file, story::GOALS)[q.first_goal + i];
    if (!g.targets) return 0; // targetless goals are checked against an external oracle in signs.rs, never a duplicate parser
    if (k >= g.targets) return 0;
    const Unasked back(s);
    const story::Target &t = story::table<story::Target>(s.file, story::TARGETS)[g.first_target + k];
    if (!s.is(t.placed, story::Kind::PLACED)) return *out = {0, story::NO_ROOM, 0, 0, {}}, 1;
    const story::PlacedNow &now = s.placed_now(t.placed);
    *out = {t.placed, play::room_of(p->game, now.place), !t.condition || s.holds(t.condition, t.placed, 0), play::placed(p->game, t.placed).type, {now.at[0], now.at[1], now.at[2]}};
    if (now.flags & story::GONE || (s.person(t.placed) && !s.visible(t.placed))) out->holds = 0;
    return 1;
}
// The marks for somebody who stands there; what is loaded does not matter to them. Yaw and kind each. How many.
int signs_marks(Playing *p, int room, const float *feet, float (*out)[2]) {
    play::Game &g = p->game;
    const Unasked back(g.story);
    const uint16_t was = g.number;
    float stood[3];
    memcpy(stood, g.me.feet, sizeof stood);
    if (room >= 0) g.number = uint16_t(room), memcpy(g.me.feet, feet, sizeof stood);
    play::marks_find(g);
    g.number = was, memcpy(g.me.feet, stood, sizeof stood);
    for (int i = 0; i < g.hud.mark_count; ++i) out[i][0] = g.hud.marks[i].yaw, out[i][1] = g.hud.marks[i].kind;
    return g.hud.mark_count;
}
Form signs_followed(const Playing *p) { return play::followed(p->game.story); }
int signs_note(const Playing *p, int *kind, int *what, float *number, int *together) {
    const Menus &m = p->game.menus;
    if (m.notes) *kind = m.note[0].kind, *what = m.note[0].what, *number = m.note[0].number, *together = menu::notes_together(m);
    return m.notes;
}
void signs_choose(Playing *p, Form quest) { p->game.story.state->active_quest = quest; }
void signs_keep(Playing *p, Form quest) { play::follow(p->game.story, quest); }
void signs_set_own(Playing *p, Form placed, int which, float val) {
    const story::Story &s = p->game.story;
    const uint16_t inst = story::table<story::Placed>(s.file, story::PLACED)[s.index(placed)].instance;
    if (inst != story::NO_INSTANCE) s.variables[story::table<story::Instance>(s.file, story::INSTANCES)[inst].first_variable + which] = val;
}
Form signs_form_of(const Playing *p, uint32_t id) {
    const story::Story &s = p->game.story;
    for (uint32_t i = 1; i < story::count(s.file, story::FORMS); ++i)
        if (s.forms[i].id == id) return Form(i);
    return 0;
}
int signs_goal_index(const Playing *p, Form quest, int number) {
    const story::Story &s = p->game.story;
    const story::Quest &q = story::table<story::Quest>(s.file, story::QUESTS)[s.index(quest)];
    const story::Goal *goals = story::table<story::Goal>(s.file, story::GOALS);
    for (int k = 0; k < q.goals; ++k)
        if (goals[q.first_goal + k].number == number) return k;
    return -1;
}
int signs_placed_target(const Playing *p, Form placed, SignsTarget *out) {
    const story::Story &s = p->game.story;
    if (!s.is(placed, story::Kind::PLACED)) return 0;
    const story::PlacedNow &now = s.placed_now(placed);
    *out = {placed, play::room_of(p->game, now.place), !(now.flags & story::GONE) && s.visible(placed), play::placed(p->game, placed).type, {now.at[0], now.at[1], now.at[2]}};
    return 1;
}
} // extern "C"
