// What wild.rs asks of a game after each picture: the books of all that anybody has, and what may never be seen.
#include "playing.h"
#include "ray.h"

#include <math.h>
#include <stdio.h>
#include <string.h>
#include <vector>

using story::Form;
using story::Kind;

namespace {
struct Wild {
    std::vector<int64_t> had;        // of each item, all there is but with those whose belongings are still as in the file
    std::vector<uint16_t> flags;     // of all that is placed
    float empty, stuck_eye;          // seconds that the hand holds what nobody has; that the picture is seen from within a wall
    int most[12];                    // how full each list was
    uint32_t shots, deaths, told;    // of the last picture
    int loads, held;
};
void add(std::vector<int64_t> &to, const story::Story &s, Form item, int64_t n) {
    if (s.is(item, Kind::ITEM)) to[size_t(s.index(item))] += n;
}
} // namespace

extern "C" {
Wild *wild_new() { return new Wild(); }
void wild_free(Wild *w) { delete w; }

// Every kind of thing: its form, story::ItemType, WeaponKind (-1: no weapon), its rounds, how many it holds, tenths of a pound, 1: a task needs it, 2: others shoot with it.
int wild_items(const Playing *p, int i, int *out) {
    const story::Story &s = p->game.story;
    if (i >= int(story::count(s.file, story::ITEMS))) return 0;
    const story::Item *all = story::table<story::Item>(s.file, story::ITEMS), &it = all[i];
    const auto *w = story::table<story::Weapon>(s.file, story::WEAPONS);
    out[0] = it.form, out[1] = it.type, out[2] = -1, out[3] = it.ammo, out[4] = it.rounds, out[5] = int(it.weight * 10), out[6] = s.needed(it.form);
    for (uint32_t k = 0; k < story::count(s.file, story::WEAPONS); ++k)
        if (w[k].item == it.form) out[2] = w[k].flags & story::WEAPON_GROWN ? -1 : w[k].kind;
    for (uint32_t k = 0; k < story::count(s.file, story::ITEMS); ++k)
        if (all[k].ammo == it.form) out[6] |= 2;
    if (it.ammo && s.is(it.ammo, Kind::LIST)) {
        const story::ListEntry &l = story::table<story::ListEntry>(s.file, story::LISTS)[s.index(it.ammo)];
        out[3] = l.count ? story::table<Form>(s.file, story::LINKS)[l.first] : 0;
    }
    return 1;
}
// Flags as the story has them, whose enemy, health and the most of it, limbs that are broken, and that are gone.
void wild_person(const Playing *p, Form who, float *out) {
    const play::Game &g = p->game;
    const story::PersonNow *n = g.story.is(who, Kind::PLACED) ? g.story.person(who) : nullptr;
    out[0] = float(g.story.placed_now(who).flags), out[1] = n ? float(n->enemy) : 0, out[2] = float(g.story.value(who, story::HEALTH)), out[3] = float(g.story.health_most(who)), out[4] = float(g.story.broken(who)), out[5] = n ? float(n->zero[0]) : 0;
}
// Whether a script lets the player fight: where it does not, nobody can come to harm by the player's hand.
int wild_fights(const Playing *p) { return !(p->game.story.state->player.held_controls & 4); } // NO_FIGHTING of weapon.cpp
void wild_disarm(Playing *p, Form who) { p->game.story.disarm(who); }
void wild_well(Playing *p) { p->game.story.person(play::player(p->game))->damage = 0; }
void wild_use(Playing *p, Form item) { p->game.story.use(item); }

// After each picture. Texts, one after the other with a 0 behind each: "+3 item 0123ABCD type 1 ...", or "! what is wrong". How many.
int wild_step(Wild *w, const Playing *p, float dt, char *out, int size) {
    const play::Game &g = p->game;
    const story::Story &s = g.story;
    const story::State &st = *s.state;
    int n = 0;
    const auto tell = [&](const char *f, auto... a) {
        const int used = snprintf(out, size_t(size), f, a...);
        if (used + 1 < size) out += used + 1, size -= used + 1, ++n;
    };
    // --- the books ---
    const uint32_t items = story::count(s.file, story::ITEMS), all = story::count(s.file, story::PLACED);
    const story::Placed *placed = story::table<story::Placed>(s.file, story::PLACED);
    const bool first = w->had.empty();
    std::vector<int64_t> now(items, 0);
    for (int i = 0; i < st.held; ++i) add(now, s, st.item[i].item, st.item[i].count);
    for (int i = 0; i < st.laid; ++i) add(now, s, st.laid_now[i].item, st.laid_now[i].count);
    for (const play::Flying &f : g.battle.flying)
        if (f.item) add(now, s, f.item, 1);
    if (first) w->had = now, w->flags.resize(all);
    // Whose belongings begin to be written down has had them before.
    for (uint32_t i = 0; i < all; ++i) {
        const uint16_t f = s.placed[i].flags;
        if (!first && f & story::HAS_OWN && !(w->flags[i] & story::HAS_OWN)) s.each_had(placed[i].form, [&](Form item, int count) { add(w->had, s, item, count); });
        w->flags[i] = f;
    }
    if (p->loads != w->loads || g.deaths != w->deaths) w->loads = p->loads, w->deaths = g.deaths, w->had = now; // a new place: what lay there may be the player's now
    const story::Item *item = story::table<story::Item>(s.file, story::ITEMS);
    for (uint32_t i = 0; i < items; ++i)
        if (now[i] != w->had[i]) tell("%+d item %08x type %d of %d in the bag, %d shots", int(now[i] - w->had[i]), s.forms[item[i].form].id, item[i].type, s.count_of(play::player(g), item[i].form), int(g.battle.shots - w->shots));
    w->had = now, w->shots = g.battle.shots;
    // --- what may not be ---
    const play::Arms &a = g.battle.arms;
    const Form me = play::player(g);
    const bool rests = !g.travels && g.room && g.dying <= 0;
    const int spare = a.rounds ? s.count_of(me, a.rounds) : 0;
    if (rests && a.loaded > spare && !menus_hold(g.menus)) tell("! %d rounds in the weapon, %d in the bag", a.loaded, spare);
    if (a.loaded < 0) tell("! %d rounds in the weapon", a.loaded);
    const story::Item *hand = s.item(a.item);
    w->empty = rests && g.menus.page == Page::NONE && hand && a.item != s.wields(me) && a.raise > 0 ? w->empty + dt : 0;
    if (w->empty > 5) tell("! holds %08x and wields %08x", s.forms[a.item].id, s.forms[s.wields(me)].id), w->empty = 0;
    const float points = s.value(me, story::ACTION_POINTS);
    if (!(points >= -0.01f && points < 1000)) tell("! %g points for aimed fire", double(points));
    for (int i = 0; i < st.worn; ++i)
        if (!(st.worn_now[i].left >= 0 && st.worn_now[i].left <= 1)) tell("! worn to %g", double(st.worn_now[i].left));
    for (int i = 0; i < st.worn; ++i)
        if (!s.count_of(st.worn_now[i].who, st.worn_now[i].item)) tell("! %08x is worn and with nobody", s.forms[st.worn_now[i].item].id);
    for (int i = 0; st.held != w->held && i < st.held; ++i)
        for (int k = 0; k < i; ++k)
            if (st.item[i].who == st.item[k].who && st.item[i].item == st.item[k].item) tell("! two rows of %08x with one owner", s.forms[st.item[i].item].id);
    w->held = st.held;
    // --- the picture ---
    const Camera c = play::camera_of(g);
    if (!isfinite(c.eye[0] + c.eye[1] + c.eye[2] + c.yaw + c.pitch + c.roll + c.closer)) tell("! the camera is %s", "nowhere");
    float head[3];
    play::head_of(g, head);
    if (rests && !g.eyes.sight && g.menus.page == Page::NONE && !play::aiming_plays(g.aiming)) {
        const float to[3] = {c.eye[0] - head[0], c.eye[1] - head[1], c.eye[2] - head[2]}, far = sqrtf(to[0] * to[0] + to[1] * to[1] + to[2] * to[2]);
        RayHit hit;
        bool wall = false;
        if (far > 1) {
            const float dir[3] = {to[0] / far, to[1] / far, to[2] / far};
            wall = ray_room(g.room, head, dir, far - 1, hit);
        }
        w->stuck_eye = wall || far > 160 ? w->stuck_eye + dt : 0;
        if (w->stuck_eye > 1) tell("! the eye is %g from the head, wall between %d, at %g %g %g", double(far), int(wall), double(g.me.feet[0]), double(g.me.feet[1]), double(g.me.feet[2])), w->stuck_eye = 0;
    } else w->stuck_eye = 0;
    // --- how full ---
    const int full[12] = {st.held, st.values, st.ranks, st.relations, st.pendings, st.learned, st.workings, st.worn, st.laid, st.speeches, st.picks, st.boxes};
    for (int i = 0; i < 12; ++i)
        if (full[i] > w->most[i]) w->most[i] = full[i];
    return n;
}
void wild_most(const Wild *w, int *out) { memcpy(out, w->most, sizeof w->most); }

// What a save must bring back beside the story's own state.
static float rows(const story::Story &s, Form me) {
    for (int i = 0; i < s.state->held; ++i)
        if (s.state->item[i].who == me && s.state->item[i].item == s.wields(me)) return s.state->item[i].loaded;
    return -1;
}
void wild_whole(const Playing *p, float *out) {
    const play::Game &g = p->game;
    const story::Story &s = g.story;
    const Form me = play::player(g);
    float at = 0;
    const auto put = [&](float v) { out[int(at++)] = v; };
    for (float f : g.me.feet) put(f);
    put(g.me.yaw), put(g.me.pitch), put(s.wields(me)), put(s.state->active_quest), put(rows(s, me)), put(g.battle.arms.out);
    for (int v = 0; v < 40; ++v) put(s.value(me, v));
    put(g.menus.options.level), put(0), put(float(s.state->laid)), put(float(s.state->worn)), put(s.condition(me, s.wields(me))), put(g.me.low), put(s.state->player.behind), put(s.carried(me));
    put(float(s.state->active_quest)), put(float(s.state->player.points)), put(float(s.state->player.choices));
}
} // extern "C"
