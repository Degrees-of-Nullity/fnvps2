// The way to what the task that is followed asks for: which of them that is, through which door the way begins, and the marks of the compass.
#include "play.h"
#include "scratch.h"

#include <math.h>

namespace play {

using story::Form;
using story::Kind;
using story::PlacedNow;

namespace {

// A way through fewer doors is always the shorter one, and one through a lock is the last that is taken.
constexpr float PER_DOOR = 1e5f, PER_LOCK = 1e7f, NO_WAY = 1e30f, NOT_ON_FOOT = 1e6f; // the last: one has to climb, if there is a way at all

enum : uint16_t {
#define F(name, low, high) FN_##name,
#include "functions.def"
#undef F
};

float between(const float *a, const float *b) {
    const float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    return sqrtf(x * x + y * y + z * z);
}

} // namespace

// Whether a script's ON_HIT/ON_HIT_WITH block completes this goal; `flag` receives the own variable tested against 0 (or -1).
bool hits_goal(const story::Story &s, const story::Script &sc, Form quest, uint16_t number, int &flag) {
    const story::Block *blocks = story::table<story::Block>(s.file, story::BLOCKS);
    const uint32_t *code = story::table<uint32_t>(s.file, story::CODE), codes = story::count(s.file, story::CODE);
    const auto op = [&](uint32_t p) { return uint8_t(code[p] & 0xff); };
    const auto arg = [&](uint32_t p) { return int32_t(code[p]) >> 8; };
    for (int b = sc.first_block; b < sc.first_block + sc.blocks; ++b) {
        if (blocks[b].event != story::ON_HIT && blocks[b].event != story::ON_HIT_WITH) continue;
        bool calls = false;
        int checked = -1;
        for (uint32_t p = blocks[b].code; p < codes && op(p) != story::OP_END; ++p) {
            if (checked < 0 && p + 2 < codes && op(p) == story::OP_GET_OWN && op(p + 1) == story::OP_INT && arg(p + 1) == 0 && op(p + 2) == story::OP_EQ) checked = arg(p);
            if (op(p) == story::OP_CALL && arg(p) == int32_t(FN_SetObjectiveCompleted | (3 << 16)) && p >= blocks[b].code + 3 &&
                op(p - 3) == story::OP_INT && arg(p - 3) == int32_t(quest) && op(p - 2) == story::OP_INT && arg(p - 2) == int32_t(number) && op(p - 1) == story::OP_INT && arg(p - 1) == 1)
                calls = true;
        }
        if (calls) return flag = checked, true;
    }
    return false;
}

void doors_find(Game &g) {
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    g.door_count = 0;
    for (uint32_t i = 0; i < story::count(g.story.file, story::PLACED); ++i) {
        if (all[i].type != story::PLACED_DOOR || !all[i].other || room_of(g, all[i].place) == story::NO_ROOM || room_of(g, all[i].other) == story::NO_ROOM) continue;
        if (g.door_count == DOORS) ++g.lost;
        else g.doors[g.door_count++] = uint16_t(i);
    }
}

uint16_t area_at(const Game &g, const float at[3]) {
    float on[3];
    const int tile = ways_tile(g.ways, at, 100, WAYS_NONE, on);
    return tile < 0 ? WAYS_NONE : ways_area(g.ways, tile);
}

void doors_here(Game &g) {
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    for (int i = 0; i < g.door_count; ++i) {
        const story::Placed &p = all[g.doors[i]];
        g.pairs[i] = g.doors[i], g.areas[i] = WAYS_NONE;
        if (room_of(g, p.place) != g.number) continue;
        float least = 400;
        for (int k = 0; k < g.door_count; ++k) {
            const story::Placed &q = all[g.doors[k]];
            if (room_of(g, q.place) != room_of(g, p.other) || room_of(g, q.other) != g.number || between(q.half, p.at) >= least) continue;
            least = between(q.half, p.at), g.pairs[i] = g.doors[k];
        }
        g.areas[i] = area_at(g, g.pairs[i] == g.doors[i] ? p.at : all[g.pairs[i]].half);
    }
}

Form first_door(const Game &g, uint16_t room, const float from[3], uint16_t to_room, const float to[3], float *far) {
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    struct Leaf { const float *at, *comes; float price, way; uint16_t room, behind, area; Form form; }; // way: from before it to the goal
    SCRATCH Leaf leaf[DOORS];
    int n = 0;
    for (int i = 0; i < g.door_count; ++i) {
        const story::Placed &p = all[g.doors[i]];
        if (!g.story.visible(p.form) || g.story.refuses(p.form)) continue;
        Leaf &l = leaf[n++];
        l = {p.at, p.half, PER_DOOR + (g.story.shut(p.form) == story::Shut::OPEN ? 0 : PER_LOCK), NO_WAY, room_of(g, g.story.placed[g.doors[i]].place), room_of(g, p.other), g.areas[i], p.form};
        if (l.behind == to_room) l.way = l.price + between(l.comes, to);
    }
    for (bool nearer = true; nearer;) { // each round knows the ways through one door more
        nearer = false;
        for (int i = 0; i < n; ++i)
            for (int k = 0; k < n; ++k) {
                if (leaf[k].room != leaf[i].behind || leaf[k].way + leaf[i].price >= leaf[i].way) continue;
                const float way = leaf[i].price + between(leaf[i].comes, leaf[k].at) + leaf[k].way;
                if (way < leaf[i].way) leaf[i].way = way, nearer = true;
            }
    }
    float least = room == to_room ? between(from, to) : NO_WAY;
    Form best = 0;
    const uint16_t area = room == g.number ? area_at(g, from) : WAYS_NONE;
    for (int i = 0; i < n; ++i) {
        if (leaf[i].room != room) continue;
        const float way = between(from, leaf[i].at) + leaf[i].way + (far_from(area, leaf[i].area) ? NOT_ON_FOOT : 0);
        if (way < least) least = way, best = leaf[i].form;
    }
    if (far) *far = least;
    return best;
}

Form followed(const story::Story &s) {
    const story::Quest *q = story::table<story::Quest>(s.file, story::QUESTS);
    const auto open = [&](uint32_t i) {
        if (s.quests[i].flags & (story::COMPLETED | story::FAILED)) return false;
        for (int k = q[i].first_goal; k < q[i].first_goal + q[i].goals; ++k)
            if ((s.goals[k] & (story::GOAL_SHOWN | story::GOAL_DONE)) == story::GOAL_SHOWN) return true;
        return false;
    };
    if (const Form f = s.state->active_quest; s.is(f, Kind::QUEST) && open(s.index(f))) return f;
    for (int runs = 1; runs >= 0; --runs) // one that runs goes before one that was stopped
        for (uint32_t i = 0; i < story::count(s.file, story::QUESTS); ++i)
            if (((s.quests[i].flags & story::RUNNING) != 0) == (runs != 0) && open(i)) return q[i].form;
    return 0;
}

void follow(story::Story &s, Form quest) {
    const Form now = s.state->active_quest;
    if (!s.is(now, Kind::QUEST)) {
        s.state->active_quest = quest;
        return;
    }
    const uint8_t flags = s.quests[s.index(now)].flags;
    if ((flags & (story::COMPLETED | story::FAILED)) || (!(flags & story::RUNNING) && next_goal(s, now) < 0)) s.state->active_quest = quest;
}

int next_goal(const story::Story &s, Form quest) {
    const story::Quest &q = story::table<story::Quest>(s.file, story::QUESTS)[s.index(quest)];
    for (int k = q.first_goal + q.goals - 1; k >= q.first_goal; --k) // what may be done besides stands before what must be
        if ((s.goals[k] & (story::GOAL_SHOWN | story::GOAL_DONE)) == story::GOAL_SHOWN) return story::table<story::Goal>(s.file, story::GOALS)[k].number;
    return -1;
}

void marks_find(Game &g) {
    story::Story &s = g.story;
    g.hud.mark_count = 0;
    const Form quest = followed(s);
    if (!quest) return;
    const story::Quest &q = story::table<story::Quest>(s.file, story::QUESTS)[s.index(quest)];
    const story::Goal *goals = story::table<story::Goal>(s.file, story::GOALS);
    const story::Target *targets = story::table<story::Target>(s.file, story::TARGETS);
    constexpr int MOST = int(sizeof g.hud.marks / sizeof *g.hud.marks);
    Form shown[MOST] = {};
    int main_goal = -1;
    float least = NO_WAY;
    for (int k = q.first_goal + q.goals - 1; k >= q.first_goal; --k) { // as next_goal
        if ((s.goals[k] & (story::GOAL_SHOWN | story::GOAL_DONE)) != story::GOAL_SHOWN) continue;
        const auto mark = [&](Form to) {
            if (!s.is(to, Kind::PLACED)) return;
            const PlacedNow &now = s.placed_now(to);
            const uint16_t room = room_of(g, now.place);
            if (now.flags & story::GONE || room == story::NO_ROOM || (s.person(to) && !s.visible(to))) return;
            float far;
            const Form door = first_door(g, g.number, g.me.feet, room, now.at, &far);
            if (far >= NO_WAY) return;
            if (main_goal < 0) main_goal = k; // the last one that leads anywhere
            if (door) to = door;
            int i = 0;
            while (i < g.hud.mark_count && shown[i] != to) ++i;
            if (i == MOST) return;
            if (i == g.hud.mark_count) {
                const story::Placed &p = placed(g, to);
                const float *at = door ? p.middle : s.placed_now(to).at; // a door may hang at its edge
                shown[i] = to;
                g.hud.marks[g.hud.mark_count++] = {atan2f(at[1] - g.me.feet[1], at[0] - g.me.feet[0]), MARK_BESIDES};
            }
            if (k == main_goal && far < least) {
                least = far;
                const Hud::Mark nearest = {g.hud.marks[i].yaw, MARK_TASK};
                for (int n = 0; n < g.hud.mark_count; ++n) g.hud.marks[n].kind = MARK_BESIDES;
                g.hud.marks[i] = nearest;
            }
        };
        if (goals[k].targets) {
            for (int m = goals[k].first_target; m < goals[k].first_target + goals[k].targets; ++m)
                if (const Form to = targets[m].placed; s.is(to, Kind::PLACED) && (!targets[m].condition || s.holds(targets[m].condition, to, 0))) mark(to);
        } else {
            if (g.hit_quest != quest || g.hit_goal_num != goals[k].number) {
                g.hit_quest = quest, g.hit_goal_num = goals[k].number, g.hit_count = 0;
                const story::Instance *insts = story::table<story::Instance>(s.file, story::INSTANCES);
                const story::Script *scripts = story::table<story::Script>(s.file, story::SCRIPTS);
                for (uint32_t j = 0; j < story::count(s.file, story::INSTANCES) && g.hit_count < HIT_TARGETS; ++j) {
                    const story::Script &sc = scripts[insts[j].script];
                    int flag = -1;
                    if (!hits_goal(s, sc, quest, goals[k].number, flag) || !s.is(insts[j].owner, Kind::PLACED)) continue;
                    const int32_t var = flag >= 0 && flag < sc.variables && insts[j].first_variable + uint32_t(flag) < s.file->variables ? int32_t(insts[j].first_variable) + flag : -1;
                    g.hit_forms[g.hit_count] = insts[j].owner, g.hit_vars[g.hit_count] = var, ++g.hit_count;
                }
            }
            for (uint16_t j = 0; j < g.hit_count; ++j) {
                if (g.hit_vars[j] >= 0 && s.variables[g.hit_vars[j]] != 0.0f) continue;
                if (s.visible(g.hit_forms[j])) mark(g.hit_forms[j]);
            }
        }
    }
}

} // namespace play
