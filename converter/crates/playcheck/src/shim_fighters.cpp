// The observer of a fight (fighters.h) for fighters.rs.
#include "fighters.h"

#include <stdio.h>

using story::Form;

extern "C" {
Fighters *fighters_new() { return new Fighters(); }
void fighters_free(Fighters *f) { delete f; }
// The placed one with this number in the game's files is one of those who come.
void fighters_comes(Fighters *f, const Playing *p, uint32_t id) {
    const story::Header *file = p->game.story.file;
    for (uint32_t i = 1; i < story::count(file, story::FORMS); ++i)
        if (p->game.story.forms[i].id == id) f->those.push_back(Form(i));
}
void fighters_step(Fighters *f, Playing *p, float seconds) { f->step(p->game, seconds); }
void fighters_end(Fighters *f, const Playing *p) { f->end(p->game); }
// `who` of the rows is the number of the files afterwards. The rays of everybody, the most in a picture, and the pictures.
void fighters_rows(const Fighters *f, const Playing *p, Fighters::Row *out, uint32_t *rays) {
    memcpy(out, f->rows, sizeof f->rows);
    for (int i = 0; i < 2 * Fighters::WHATS; ++i)
        if (out[i].who) out[i].who = p->game.story.forms[out[i].who].id;
    rays[0] = f->rays, rays[1] = f->most_rays, rays[2] = f->steps;
}
// Chance falls otherwise from now on.
void fighters_chance(Playing *p, uint32_t seed) { p->game.battle.random = p->game.story.state->dice = seed * 2654435761u | 1; }
// What the n-th of those who come fights with now: the weapon's number, its kind and range.
uint32_t fighters_armed(const Fighters *f, const Playing *p, int n, int *kind, int *range) {
    const play::Foe *foe = play::minds_of(p->game, f->those[size_t(n)]);
    if (!foe || !foe->weapon) return 0;
    const story::Weapon &w = *p->game.story.weapon(foe->weapon);
    *kind = w.kind, *range = w.range;
    return p->game.story.forms[foe->weapon].id;
}
// One line for the n-th who is here, for looking at a run: number, side, whom it fights, what it does, how it moves, where, how far from the player, health.
int fighters_line(const Fighters *f, const Playing *p, int n, char *out, int size) {
    const play::Game &g = p->game;
    const auto id = [&](Form of) { return of ? g.story.forms[of].id : 0; };
    for (uint32_t i = 0; i < play::PEOPLE; ++i) {
        const play::Walker &w = g.people.list[i];
        const play::Foe &e = g.battle.foes[i];
        if (!w.who || n--) continue;
        bool comes = false;
        for (const Form t : f->those) comes |= t == w.who;
        return snprintf(out, size_t(size), "%08x %s enemy %08x doing %d sees %d unseen %4.1f moves %d role %d load %d at %.0f %.0f %.0f, %.0f away, health %.0f, plan %08x type %d stage %d, post %d wants %d tries %d hides %d there %d stays %.1f none %.1f nears %.1f runs %.1f stood %.1f strike %.1f wait %.1f stuck %.1f, last seen %.0f %.0f%s", id(w.who), comes ? "comes" : "town ", id(g.story.person(w.who)->enemy), e.doing, e.sees, double(e.unseen), w.moves, w.role, e.loaded, double(w.body.feet[0]), double(w.body.feet[1]), double(w.body.feet[2]), double(hypotf(w.body.feet[0] - g.me.feet[0], w.body.feet[1] - g.me.feet[1])), double(g.story.value(w.who, story::HEALTH)), id(w.plan), g.story.is(w.plan, story::Kind::PACKAGE) ? story::table<story::Package>(g.story.file, story::PACKAGES)[g.story.index(w.plan)].type : -1, w.stage, int(e.post), int(e.wants), e.tries, e.hides, e.there, double(e.stays), double(e.none), double(e.nears), double(e.runs), double(e.stood), double(e.strike), double(e.wait), double(w.stuck), double(e.last[0]), double(e.last[1]), w.waits ? ", no ground there" : "");
    }
    return 0;
}
// The player is where they are at once, for `fighters_before`. False: not yet, they are in another place.
bool fighters_near(const Fighters *f, Playing *p) {
    play::Game &g = p->game;
    const float *at = g.story.placed_now(f->those.back()).at;
    if (g.travels || !g.land || g.story.halted() || !playing_stand(p, at)) return false;
    memcpy(g.me.feet, at, sizeof g.me.feet);
    g.me.feet[2] += 5, g.people.next_gather = 0;
    return true;
}
// The player stands before them, about `far` away, where the most of them have a free line, and they fight nobody else. How many see that place.
int fighters_before(const Fighters *f, Playing *p, float far) {
    play::Game &g = p->game;
    std::vector<const play::Walker *> all;
    float middle[3] = {};
    for (const Form who : f->those)
        if (const play::Walker *w = play::people_find(g, who); w && !(g.story.placed_now(who).flags & story::DEAD)) all.push_back(w);
    for (const play::Walker *w : all)
        for (int k = 0; k < 3; ++k) middle[k] += w->body.feet[k] / float(all.size());
    int most = -1;
    float best[3] = {};
    for (int i = 0; i < 24; ++i) {
        const float a = float(i) * 0.2618f, want[3] = {middle[0] + cosf(a) * far, middle[1] + sinf(a) * far, middle[2]};
        float on[3];
        if (ways_tile(g.ways, want, 200, WAYS_NONE, on) < 0 || !play::ground(g, on)) continue;
        int sees = 0;
        const float breast[3] = {on[0], on[1], on[2] + 80};
        for (const play::Walker *w : all) {
            const float eye[3] = {w->body.feet[0], w->body.feet[1], w->body.feet[2] + 100};
            sees += play::free_way(g, eye, breast, 10);
        }
        if (sees > most) most = sees, memcpy(best, on, sizeof best);
    }
    if (most < 0) return 0;
    best[2] += 5;
    memcpy(g.me.feet, best, sizeof best);
    for (const play::Walker *w : all) g.story.fight(w->who, play::player(g));
    return most;
}
} // extern "C"
