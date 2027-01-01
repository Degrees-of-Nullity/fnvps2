#include "limbs.h"
#include "menu_inner.h"
#include "play.h"
#include "ray.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;

namespace {

constexpr float DRAWS = 2.0f, TURNS = 0.25f, OPENS = 0.25f; // real seconds
constexpr float BEFORE = 0.25f, BETWEEN = 0.25f; // of the world, which is slow then: half a second each for who looks on
constexpr float HIT = 0.5f * AIM_SLOWER, LAST = 1.8f * AIM_SLOWEST; // the same: so long one sees it hit
constexpr float FLIES = 3.0f; // of the world: so long the end waits for what is still to go off
constexpr float MOST_AHEAD = 1.5f; // seconds of flight that are thought of
constexpr float NEAR = 0.7f; // of a blow's reach: the player runs up to there
constexpr float LATE = 1.0f; // of the world: a shot waits for so long for the weapon, or for the player to be near enough, and all of a queue together for somebody who is hidden
constexpr float SEES_FROM = 70.0f; // units: nearer to the head than that the player's own body fills the picture from behind
constexpr float MOVED = 150.0f; // units in one step: a script has put the player somewhere else
constexpr float PI = 3.14159265f;

const float *settings(const Game &g) { return story::table<float>(g.story.file, story::SETTINGS); }
float angle(float a) { return a > PI ? a - 2 * PI : a < -PI ? a + 2 * PI : a; }
float smooth(float t) { return t * t * (3 - 2 * t); }
float changed(float v, const story::Change &c) { return fmaxf(v * c.times + c.plus, 0.0f); }
bool dead(const Game &g, Form who) { return !g.story.visible(who) || g.story.placed_now(who).flags & story::DEAD; }

float cost_of(const Game &g, const AimWeapon &w, bool special = false) { return changed(special ? float(w.points) / 10 : w.cost, g.story.odds(story::POINT_AIMED_COST, g.battle.arms.item)); }
float points_of(const Game &g) { return g.story.lasting(story::ACTION_POINTS) + g.story.lent(story::ACTION_POINTS); } // all, spent or not
int uses_of(const story::Weapon &w) { return w.uses ? w.uses : 1; }
float reach_with(const Game &g, const story::Weapon &w) { return is_blow(w) ? aim_reach(settings(g), g.aims->rules, w) : fminf(w.range > 0 ? float(w.range) : 10000.0f, g.aims->rules.far); }

// What the queue may still take of it: rounds, or pieces; of a blow there is always one more.
int loads(const Game &g, Form item) {
    const story::Weapon &w = *g.story.weapon(item);
    return is_blow(w) ? AIM_QUEUE : leaves_hand(w) ? g.story.count_of(player(g), item) : g.battle.arms.loaded;
}
bool special_of(const Game &g, const AimWeapon &w, Form item) { // "with the skill for it only" (23.17)
    const story::Item *i = g.story.item(item);
    return w.points && is_blow(*g.story.weapon(item)) && (!i || !i->skill || g.story.value(player(g), i->skill) >= w.skill);
}
// How far a blow goes is measured on the ground, from middle to middle, as for one by hand.
bool within(const Game &g, const Walker &w, float reach) {
    const float x = w.body.feet[0] - g.me.feet[0], y = w.body.feet[1] - g.me.feet[1];
    return x * x + y * y < reach * reach && fabsf(w.body.feet[2] - g.me.feet[2]) <= BLOW_HIGH;
}
// The player's that will still go off.
bool flies(const Game &g) {
    for (const Flying &f : g.battle.flying)
        if (f.item && f.by == player(g) && (f.lit || f.state != Flying::LIES)) return true;
    return false;
}

void look_to(Aiming &a, const float yaw, const float pitch) {
    const float t = smooth(a.turned);
    a.from[0] = angle(a.from[0] + angle(a.to[0] - a.from[0]) * t), a.from[1] += (a.to[1] - a.from[1]) * t;
    a.to[0] = yaw, a.to[1] = pitch;
    a.turned = 0;
}
void way_to(const Game &g, const float at[3], float &yaw, float &pitch) {
    float eye[3];
    head_of(g, eye);
    const float x = at[0] - eye[0], y = at[1] - eye[1];
    yaw = atan2f(y, x), pitch = atan2f(at[2] - eye[2], sqrtf(x * x + y * y));
}

// Whether a shot at `at` would come there: what the line meets first is that one, or nothing. Beyond the land that is loaded nobody knows.
bool free_line(Game &g, const float eye[3], const float at[3], Form who) {
    float dir[3];
    for (int k = 0; k < 3; ++k) dir[k] = at[k] - eye[k];
    const float far = sqrtf(dot(dir, dir));
    if (far < 1) return true;
    for (float &d : dir) d /= far;
    const Struck s = strike(g, eye, dir, far, player(g));
    return (s.what == Struck::NOTHING && s.distance > far - 1) || (s.what == Struck::PERSON && s.form == who);
}

// All who could be meant, from left to right.
void gather(Game &g, float reach) {
    Aiming &a = g.aiming;
    a.count = 0;
    // From the eyes, also for who sees the player from behind: the same buttons are to give the same fight (law 23.9). Up and down do not count:
    // what bites at one's feet is below the picture, and the view will turn to it.
    float head[3];
    head_of(g, head);
    const View v = view_of({{}, g.me.yaw, 0});
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        if (!w.who || !aiming_alive(g, int(i), w.who)) continue;
        const AimBody *body = aim_body(g.aims, w.file->id, w.file->bones);
        if (!body) continue;
        const float to[3] = {w.body.feet[0] - head[0], w.body.feet[1] - head[1], w.body.feet[2] + w.file->height * 0.6f - head[2]};
        const float ahead = dot(to, v.ahead), x = dot(to, v.right), far2 = dot(to, to);
        const bool close = far2 < 150.0f * 150.0f;
        if (close ? !(ahead > 0.0f) : (ahead < VIEW_NEAR || fabsf(x) * v.scale_x > ahead * SCREEN_WIDTH / 2)) continue;
        if (far2 > (reach + 200) * (reach + 200)) continue; // each part is measured by itself later
        AimEnemy e{};
        e.who = w.who, e.body = body, e.place = uint8_t(i);
        const float up = atan2f(to[2], ahead) - g.me.pitch;
        e.side = x / fmaxf(ahead, 1.0f), e.off = e.side * e.side + up * up;
        int k = a.count++;
        for (; k && a.enemies[k - 1].side > e.side; --k) a.enemies[k] = a.enemies[k - 1];
        a.enemies[k] = e;
    }
    a.enemy = a.count;
}

// Which parts of one of them can be hit, and how likely. It costs one skin and as many lines as it has parts.
void look_at(Game &g, AimEnemy &e) {
    e.is = AimEnemy::HIDDEN;
    if (const Walker &w = g.people.list[e.place]; w.who != e.who || !w.file || dead(g, e.who)) return; // gone in the picture in which it opened
    const Arms &arms = g.battle.arms;
    const story::Weapon &w = *g.story.weapon(arms.item);
    const story::Item *item = g.story.item(arms.item);
    const Form me = player(g);
    const float skill = item && item->skill ? g.story.value(me, item->skill) : 50.0f, reach = reach_with(g, w);
    const bool blow = is_blow(w);
    const story::Throw *sent = g.story.thrown(arms.item);
    if (blow && !within(g, g.people.list[e.place], reach)) return;
    const float cone = blow ? -1.0f : aim_cone(settings(g), w, g.story.rounds(arms.rounds), skill, g.story.value(me, story::STRENGTH), g.story.odds(story::POINT_SPREAD, arms.item), limb_spread(g, me, w));
    const story::Change odds = g.story.odds(story::POINT_AIMED, arms.item, e.who);
    float eye[3];
    head_of(g, eye);
    e.skin = strike_parts(g.people.list[e.place], e.place, *e.body, e.at);
    for (int i = 0; i < e.body->parts; ++i) {
        e.chance[i] = 0;
        const float to[3] = {e.at[i][0] - eye[0], e.at[i][1] - eye[1], e.at[i][2] - eye[2]}, far = sqrtf(dot(to, to));
        if (!(e.skin >> i & 1) || (!blow && far > reach) || !free_line(g, eye, e.at[i], e.who)) continue;
        if (float slope; sent && !lob(leaves_hand(w) ? throw_speed(g, *sent) : float(sent->speed), sent->falls * settings(g)[story::THROW_FALLS], sqrtf(to[0] * to[0] + to[1] * to[1]), to[2], slope)) continue; // it falls down before
        const AimPart &p = aim_parts(g.aims)[e.body->first + i];
        e.chance[i] = aim_chance(g.aims->rules, {float(p.base), float(p.size) / 100, far, cone, skill}, odds);
        if (e.chance[i] > 0) e.is = AimEnemy::FREE;
    }
}

void choose(Game &g, int enemy, int part) {
    Aiming &a = g.aiming;
    const AimEnemy &e = a.enemies[enemy];
    a.enemy = uint8_t(enemy);
    if (part < 0) {
        part = 0;
        for (int i = 0; i < e.body->parts; ++i)
            if (e.chance[i] > e.chance[part]) part = i;
    }
    a.part = uint8_t(part);
    float yaw, pitch;
    way_to(g, e.at[part], yaw, pitch);
    look_to(a, yaw, pitch);
}

uint16_t mine_where(const Game &g) {
    const float yaw = g.me.yaw, c = cosf(yaw), s = sinf(yaw);
    float best = 1e30f;
    uint16_t packed = 0;
    for (const Flying &f : g.battle.flying) {
        if (!f.item || f.by != player(g) || f.lit || f.state != Flying::LIES) continue;
        const story::Throw *t = g.story.thrown(f.item);
        if (!t || t->way != story::THROW_WAITS) continue;
        const float dx = f.at[0] - g.me.feet[0], dy = f.at[1] - g.me.feet[1], d2 = dx * dx + dy * dy;
        if (d2 >= best) continue;
        best = d2;
        const float ahead = dx * c + dy * s, right = dx * s - dy * c;
        const float angle = atan2f(right, ahead), oct = 0.39269908f;
        int dir = int(floorf(angle / oct + 0.5f));
        dir = (dir % 8 + 8) % 8;
        int tenths = int(sqrtf(d2) / 70.0f * 10.0f + 0.5f);
        if (tenths > 4095) tenths = 4095;
        packed = uint16_t(1u | uint16_t(dir) << 1 | uint16_t(tenths) << 4);
    }
    return packed;
}

void refuse(Game &g, int why) {
    if (why == TOLD_MINE) menus_refuse_mine(g.menus, g.story, mine_where(g));
    else menus_refuse(g.menus, g.story, why);
}
void off(Game &g, int why) { aiming_off(g), refuse(g, why); }

// The world stands from now on. It has just looked again who is there, and whether it can be ("looks again before it opens", V-2).
void open(Game &g, Form prefer = 0) {
    Aiming &a = g.aiming;
    a.state = Aiming::LOOKS;
    a.prefer = prefer;
    a.queue.count = 0;
    g.lock.vats_who = g.lock.who;
    lock_drop_hard(g.lock, g.lock.l1);
    // A press from before is not meant for afterwards.
    Arms &arms = g.battle.arms;
    arms.held = arms.wanted = arms.winds = 0, arms.turned = false; // nor is a throw that was drawn back
    a.since = a.open = 0, a.turned = 1;
    a.from[0] = a.to[0] = g.me.yaw, a.from[1] = a.to[1] = g.me.pitch;
    menus_open(g.menus, Page::AIM);
}

// Why it cannot be; TOLD_NOTHING: it can. What is loaded in a weapon that is still on its way is not known yet; it is asked again.
int refused(Game &g) {
    const Arms &arms = g.battle.arms;
    const Form item = g.story.wields(player(g));
    const story::Weapon &w = *g.story.weapon(item);
    const AimWeapon *cost = aim_weapon(g.aims, g.story.forms[item].id);
    const story::Throw *sent = g.story.thrown(item);
    if (sent && sent->way == story::THROW_WAITS) return TOLD_MINE; // a mine asks nobody to come, and says so
    if (!cost || (leaves_hand(w) && !sent)) return TOLD_NOT_WITH_THIS;
    if (shoots(w) && item == arms.item && arms.reload > 0) return TOLD_LOADING;
    if (shoots(w) && item == arms.item && arms.loaded < uses_of(w)) return TOLD_EMPTY;
    if (g.story.value(player(g), story::ACTION_POINTS) + 1e-3f < cost_of(g, *cost)) return TOLD_NO_POINTS;
    gather(g, reach_with(g, w));
    return g.aiming.count ? TOLD_NOTHING : TOLD_NOBODY;
}
// It can shoot now.
bool in_hand(const Game &g) {
    const Arms &arms = g.battle.arms;
    return arms.out && arms.raise >= 1 && arms.lands <= 0 && arms.reload <= 0 && arms.item == g.story.wields(player(g));
}
// "Another weapon ends it" (V-9), and so does all that keeps the player from fighting: a seat, a talk, led eyes, death.
bool same(const Game &g) {
    return weapon_can(g) && !g.travels && g.battle.arms.item == g.aiming.weapon && g.story.wields(player(g)) == g.aiming.weapon;
}

void step_aside(Game &g, int by) {
    const Aiming &a = g.aiming;
    for (int n = 1, i = a.enemy; n < a.count; ++n) {
        i = (i + by + a.count) % a.count;
        if (a.enemies[i].is == AimEnemy::FREE) return choose(g, i, -1);
    }
}
void step_down(Game &g, int by) {
    const Aiming &a = g.aiming;
    const AimEnemy &e = a.enemies[a.enemy];
    for (int n = 1, i = a.part; n < e.body->parts; ++n) {
        i = (i + by + e.body->parts) % e.body->parts;
        if (e.skin >> i & 1) return choose(g, a.enemy, i);
    }
}

void queue(Game &g, bool special) {
    Aiming &a = g.aiming;
    const AimEnemy &e = a.enemies[a.enemy];
    const story::Weapon &w = *g.story.weapon(a.weapon);
    const story::Item *item = g.story.item(a.weapon);
    const AimWeapon *cost = aim_weapon(g.aims, g.story.forms[a.weapon].id);
    if (special && !special_of(g, *cost, a.weapon)) return;
    // Nothing is said when it cannot: the word beside the button is grey, and a line would be read when the page is gone.
    if (e.chance[a.part] > 0) aim_add(a.queue, {e.who, a.part, 0, e.chance[a.part], cost_of(g, *cost, special), special}, g.story.value(player(g), story::ACTION_POINTS), loads(g, a.weapon), shoots(w) ? uses_of(w) : 1, shoots(w) ? aim_burst(w, item->seconds) : 1);
}

void film(Game &g, const AimEnemy &e, uint8_t part);

// LOOKS and CHOOSES. The world stands, but in the rest of the picture in which it opened a script may have done anything ("a box ends it", V-10).
void chooses(Game &g, const Input &in, float dt) {
    Aiming &a = g.aiming;
    if (g.menus.own != Page::AIM || g.menus.page != Page::AIM || !same(g)) return aiming_off(g);
    a.open = fminf(a.open + dt / OPENS, 1.0f), a.turned = fminf(a.turned + dt / TURNS, 1.0f);
    // One of them in each picture, locked target first (#79.4), then nearest to the cross.
    AimEnemy *next = nullptr;
    for (int i = 0; i < a.count; ++i) {
        AimEnemy &e = a.enemies[i];
        if (e.is != AimEnemy::UNKNOWN) continue;
        if (e.who == a.prefer && a.prefer) { next = &e; break; }
        if (!next || e.off < next->off) next = &e;
    }
    if (next) look_at(g, *next);
    const uint16_t p = in.pressed;
    if (p & BUTTON_L2 || (p & BUTTON_CIRCLE && !a.queue.count)) return aiming_off(g);
    if (a.state == Aiming::LOOKS) {
        if (!next) off(g, TOLD_NOBODY);
        else if (next->is == AimEnemy::FREE) a.state = Aiming::CHOOSES, choose(g, int(next - a.enemies), -1);
        return;
    }
    if (p & BUTTON_CIRCLE) --a.queue.count;
    else if (p & (BUTTON_LEFT | BUTTON_RIGHT)) step_aside(g, p & BUTTON_RIGHT ? 1 : -1);
    else if (p & (BUTTON_UP | BUTTON_DOWN)) step_down(g, p & BUTTON_DOWN ? 1 : -1);
    else if (p & (BUTTON_R1 | BUTTON_SQUARE)) queue(g, !(p & BUTTON_R1));
    else if (p & BUTTON_CROSS && a.queue.count) { // "nothing queued, nothing plays" (V-8)
        menus_open(g.menus, Page::NONE);
        a.state = Aiming::PLAYS;
        a.seen = a.shown = 0, a.behind = a.rolled = false, a.holds = 0;
        framed_leaves(a.framed);
        a.next = a.left = 0, a.wait = BEFORE, a.since = a.late = a.shut = a.sent = 0;
        a.runs = false;
        memcpy(a.feet, g.me.feet, sizeof a.feet);
        // Decide the first shot's view now so behind_step(g, 0) never flashes eyes for 1 frame; clear
        // `seen` afterwards so plays() still initializes `was`/`went` identically on the next frame (#243.2).
        const AimShot &first = a.queue.shot[0];
        for (int i = 0; i < a.count; ++i)
            if (a.enemies[i].who == first.who) {
                const Walker *w = g.people.list + a.enemies[i].place;
                if (w->who == first.who && w->file && !dead(g, first.who) && minds_me(g, *w)) film(g, a.enemies[i], first.part);
                break;
            }
        a.seen = 0;
    }
}

// Whether the shots at this one are seen from behind the player: once for each, so that the picture does not jump to and fro. It is only the
// picture: where a shot goes begins at the head in both (23.9).
void film(Game &g, const AimEnemy &e, uint8_t part) {
    g.aiming.seen = e.who;
    framed_leaves(g.aiming.framed);
    if (!(g.aims->view & AIM_BEHIND) || !g.behind.body.file) return;
    float yaw, pitch, eye[3];
    way_to(g, e.at[part], yaw, pitch);
    const bool can = behind_from(g, yaw, pitch, BEHIND_FAR, eye) > SEES_FROM && free_line(g, eye, e.at[part], e.who);
    if (can && !g.aiming.behind) g.behind.far = BEHIND_FAR; // a cut, no flight
    g.aiming.behind = can;
}

bool ends(const Game &g, bool busy) {
    const Aiming &a = g.aiming;
    const float x = g.me.feet[0] - a.feet[0], y = g.me.feet[1] - a.feet[1], z = g.me.feet[2] - a.feet[2];
    // The last one that was thrown has left the hand empty: that is no other weapon.
    const bool other = a.next < a.queue.count || !leaves_hand(*g.story.weapon(a.weapon)) ? !same(g) : !weapon_can(g) || g.travels;
    return g.menus.page != Page::NONE || (busy && a.since > 0) || other || x * x + y * y + z * z > MOVED * MOVED;
}

// Where something goes that is thrown or launched at `at`: there, or, if it is to miss, beside it, where nobody stands in its way who is no enemy.
void goes_to(Game &g, const Struck &s, const float eye[3], bool hits, float at[3]) {
    memcpy(at, s.at, 3 * sizeof(float));
    for (int tries = 0; !hits && tries < 6; ++tries) {
        const float a = chance(g.battle), b = chance(g.battle);
        aim_beside(s.at, a, b, at);
        float dir[3];
        for (int k = 0; k < 3; ++k) dir[k] = at[k] - eye[k];
        const float far = fmaxf(sqrtf(dot(dir, dir)), 1e-3f);
        for (float &d : dir) d /= far;
        if (!weapon_spares(g, strike(g, eye, dir, far, player(g), 0, true, s.form))) return;
    }
}

// Nobody runs over an edge towards them, nor onto what nobody can stand on.
bool ground_ahead(const Game &g, const float to[3]) {
    constexpr float STEP = 30, OVER = 40, DEEP = 90;
    const float d[2] = {to[0] - g.me.feet[0], to[1] - g.me.feet[1]}, k = STEP / fmaxf(sqrtf(d[0] * d[0] + d[1] * d[1]), 1.0f);
    const float from[3] = {g.me.feet[0] + d[0] * k, g.me.feet[1] + d[1] * k, g.me.feet[2] + OVER}, down[3] = {0, 0, -1};
    RayHit hit;
    return g.room && g.room->grid_offset && ray_room(g.room, from, down, OVER + DEEP, hit) && hit.normal[2] > 0.5f;
}

// From the last shot to the one in turn.
void looks_on(Aiming &a) {
    const AimShot &was = a.queue.shot[a.next - 1], &now = a.queue.shot[a.next];
    if (was.who != now.who || was.part != now.part) look_to(a, a.to[0], a.to[1]);
}

// Now one sees it hit, for a moment or, when it was the last one or has killed them, for longer (23.22).
void shows(Game &g, bool last) {
    Aiming &a = g.aiming;
    const Walker *w = people_find(g, a.shown);
    if (!w || !w->file) return;
    for (int i = 0; i < a.count; ++i)
        if (a.enemies[i].who == a.shown) return a.holds = last ? LAST : HIT, framed_hits(g, *w, a.enemies[i].at[a.struck], last);
}

void plays(Game &g, const Input &in, float dt, bool busy) {
    Aiming &a = g.aiming;
    if (ends(g, busy)) return aiming_off(g);
    a.since += dt;
    memcpy(a.feet, g.me.feet, sizeof a.feet);
    framed_step(g, dt);
    a.runs = false;
    if (a.holds > 0) { // "nothing leaves while a hit is shown" (V-17), "a hit is shown for so long only" (V-16)
        a.holds = in.pressed & BUTTON_CIRCLE ? 0 : a.holds - dt;
        if (a.holds > 0) return;
        a.holds = 0, a.seen = 0; // the next picture is decided anew
        framed_leaves(a.framed);
        return a.next < a.queue.count ? looks_on(a) : aiming_off(g);
    }
    a.turned = fminf(a.turned + dt / AIM_SLOW / TURNS, 1.0f);
    // The one in turn, or the last.
    const AimShot &shot = a.queue.shot[a.next < a.queue.count ? a.next : a.queue.count - 1];
    AimEnemy *e = nullptr;
    for (int i = 0; i < a.count; ++i)
        if (a.enemies[i].who == shot.who) e = a.enemies + i;
    const Walker *w = e ? g.people.list + e->place : nullptr;
    const story::Weapon &weapon = *g.story.weapon(a.weapon);
    const bool blow = is_blow(weapon), lands = blow && a.left; // the arm was back already, and comes down whatever stands there now
    // Who has made peace is no enemy any more (23.11).
    const bool here = w && w->who == shot.who && w->file && !dead(g, shot.who), foe = here && minds_me(g, *w), there = foe || (here && lands);
    if (there) {
        strike_parts(*w, e->place, *e->body, e->at);
        way_to(g, e->at[shot.part], a.to[0], a.to[1]);
        for (int k = 0; k < 3; ++k) a.went[k] = a.seen == shot.who && dt > 0 ? (w->body.feet[k] - a.was[k]) / dt : 0, a.was[k] = w->body.feet[k];
        if (a.seen != shot.who) film(g, *e, shot.part);
        // Who strikes stays close, also while the arm comes down.
        a.runs = blow && foe && a.next < a.queue.count && (a.left || a.wait <= dt) && !within(g, *w, NEAR * reach_of(settings(g), weapon)) && ground_ahead(g, w->body.feet);
    }
    float closer;
    aiming_view(g, g.me.yaw, g.me.pitch, closer);
    a.wait -= dt;
    if (a.wait > 0) return;
    if (a.next >= a.queue.count) { // "what was sent is waited for" (V-15), so that it is seen
        a.wait = 0;
        if (g.story.thrown(a.weapon) && a.sent >= 0 && a.sent < FLIES) {
            if (flies(g)) return void(a.sent += dt);
            a.sent = -1;
            shows(g, true);
            if (a.holds > 0) return;
        }
        return aiming_off(g);
    }
    float eye[3];
    head_of(g, eye);
    const auto onward = [&](float wait) {
        const bool hit = a.left && a.rolled && !g.story.thrown(a.weapon); // what is thrown has still to come down
        a.left = 0, a.late = 0, a.rolled = false;
        a.wait = ++a.next < a.queue.count ? wait : 0;
        if (hit) shows(g, a.next >= a.queue.count || dead(g, shot.who));
        else if (a.next < a.queue.count) looks_on(a);
    };
    const auto lose = [&](Aiming::Lost why) {
        a.lost[why] += !a.left;
        onward(0);
    };
    // "Who is gone is left out" (V-5): it does not leave, and costs nothing.
    if (!there) return lose(Aiming::GONE);
    if (shoots(weapon) ? g.battle.arms.loaded < uses_of(weapon) || g.story.count_of(player(g), g.battle.arms.rounds) < uses_of(weapon) : loads(g, a.weapon) < 1) return lose(Aiming::SPENT);
    // "Points are asked again" (V-6): what lent agility may have run out since it was queued. A burst is paid with its first round.
    if (!a.left && g.story.value(player(g), story::ACTION_POINTS) + 1e-3f < shot.cost) return lose(Aiming::SPENT);
    // "Struck only from as near as by hand" (23.14).
    const bool close = !blow || within(g, *w, reach_of(settings(g), weapon));
    if (!close && !a.left) {
        a.wait = 0;
        if ((a.late += dt) < LATE) return;
        refuse(g, TOLD_FAR);
        return lose(Aiming::TOO_LATE);
    }
    // "A shut line is waited for so long only" (V-13): they may come out again. "What does not leave is told" (V-14).
    const bool open = lands ? free_way(g, eye, e->at[shot.part], 8) : free_line(g, eye, e->at[shot.part], shot.who);
    if (!open && !lands) {
        a.wait = 0;
        if ((a.shut += dt) < LATE) return;
        refuse(g, TOLD_SHUT);
        return lose(Aiming::SHUT);
    }
    if (!in_hand(g) && !lands) { // "a shot waits for so long only" (V-4)
        if ((a.late += dt) >= LATE) lose(Aiming::TOO_LATE);
        return;
    }
    const auto pay = [&] {
        if (!a.left) a.left = shot.rounds, g.story.change_damage(player(g), story::ACTION_POINTS, shot.cost);
    };
    if (blow && !lands) return pay(), void(a.wait = weapon_swings(g));
    Struck s{Struck::PERSON, aim_is_head(w->file, *e->body, shot.part), shot.who, 0, {}, {}};
    for (int k = e->body->bones; k--;)
        if (e->body->of[k] == shot.part) s.bone = uint8_t(k);
    for (int k = 0; k < 3; ++k) s.at[k] = e->at[shot.part][k], s.normal[k] = eye[k] - s.at[k];
    s.distance = sqrtf(dot(s.normal, s.normal));
    for (float &n : s.normal) n /= fmaxf(s.distance, 1e-3f);
    const bool hits = chance(g.battle) * 100 < shot.chance;
    if (const story::Throw *t = g.story.thrown(a.weapon)) {
        float at[3];
        goes_to(g, s, eye, hits, at);
        // To where they will be when it comes down, if they go on like that.
        const float ahead = fminf(s.distance / fmaxf(leaves_hand(weapon) ? throw_speed(g, *t) : float(t->speed), 1.0f), MOST_AHEAD);
        for (int k = 0; k < 2; ++k) at[k] += a.went[k] * ahead;
        if (!weapon_sends(g, eye, at)) return lose(Aiming::TOO_LATE); // too much flies already
        pay();
    } else if (blow) {
        const AimWeapon *special = shot.special ? aim_weapon(g.aims, g.story.forms[a.weapon].id) : nullptr;
        weapon_strikes(g, s, hits && close && open && foe, g.aims->rules.critical, special ? float(special->times) / 100 : 1.0f, special && special->fells);
    } else {
        pay();
        weapon_aimed(g, s, eye, hits, g.aims->rules.critical);
    }
    ++a.rolls, a.hits += hits, a.told += shot.chance;
    a.rolled = true, a.shown = shot.who, a.struck = shot.part;
    if (a.left > 1) --a.left, a.wait += fmaxf(g.story.item(a.weapon)->seconds, 0.02f);
    else onward(BETWEEN);
}

} // namespace

void aiming_view(const Game &g, float &yaw, float &pitch, float &closer) {
    const Aiming &a = g.aiming;
    const float t = smooth(a.turned);
    yaw = angle(a.from[0] + angle(a.to[0] - a.from[0]) * t), pitch = a.from[1] + (a.to[1] - a.from[1]) * t;
    closer = aiming_plays(a) && a.behind ? 0.0f : CLOSEST * smooth(a.open); // from behind both are to be seen
}

Form aiming_whom(const Game &g) {
    const Aiming &a = g.aiming;
    return !aiming_plays(a) ? Form(0) : a.holds > 0 || a.next >= a.queue.count ? a.shown : a.queue.shot[a.next].who;
}

// While a hit is shown the world goes on, slowly, and the player can do nothing: what is only there to be looked at must cost nothing (23.22).
float aiming_borne(const Game &g) { return !g.aims || !aiming_plays(g.aiming) ? 1.0f : g.aiming.holds > 0 ? 0.0f : g.aims->rules.borne; }

void aiming_show(const Game &g, uint32_t place, Actor &out) {
    const Aiming &a = g.aiming;
    out.parts = nullptr;
    if (a.state != Aiming::CHOOSES || a.enemy == a.count || a.enemies[a.enemy].place != place) return;
    out.parts = a.enemies[a.enemy].body->of, out.part = a.part;
    for (float &t : out.lit.tint) t = fminf(fmaxf(t * 1.6f, 0.7f), MOST_TINT); // also where it is dark
}

void aiming_tell(Game &g) {
    AimSheet &s = g.hud.aim;
    s = {};
    if (!g.aims) return;
    const Aiming &a = g.aiming;
    s.points = g.story.value(player(g), story::ACTION_POINTS), s.all = points_of(g);
    if (a.state != Aiming::CHOOSES) return;
    s.reserved = aim_reserved(a.queue);
    const story::Weapon &w = *g.story.weapon(a.weapon);
    s.left = loads(g, a.weapon), s.kind = is_blow(w) ? AimSheet::BLOWS : leaves_hand(w) ? AimSheet::THROWS : AimSheet::SHOTS;
    for (int i = 0; i < a.queue.count; ++i) s.left -= a.queue.shot[i].rounds * (shoots(w) ? uses_of(w) : 1);
    if (const AimWeapon *own = aim_weapon(g.aims, g.story.forms[a.weapon].id); own && special_of(g, *own, a.weapon)) s.special_times = float(own->times) / 100, s.special_cost = cost_of(g, *own, true), s.special_fells = own->fells;
    s.can_go = a.queue.count > 0;
    // What bursts says when and how far (70 units a metre), and whether the player stands in it by the chosen enemy (#157.2).
    const story::Throw *sent = g.story.thrown(a.weapon);
    if (sent && sent->radius > 0 && sent->way != story::THROW_WAITS) s.burst[0] = fmaxf(sent->fuse, 0.0f), s.burst[1] = float(sent->radius) / 70.0f;
    if (a.enemy == a.count) return;
    const AimEnemy &e = a.enemies[a.enemy];
    if (sent && s.burst[1] > 0) {
        const float *at = g.people.list[e.place].body.feet, *me = g.me.feet;
        const float dx = at[0] - me[0], dy = at[1] - me[1], dz = at[2] - me[2];
        s.near = dx * dx + dy * dy + dz * dz <= float(sent->radius) * float(sent->radius);
    }
    s.name = g.story.name_of(e.who);
    const float most = g.story.health_most(e.who);
    s.health = most > 0 ? fminf(fmaxf(g.story.value(e.who, story::HEALTH) / most, 0.0f), 1.0f) : 0;
    s.parts = e.body->parts, s.at = a.part;
    for (int i = 0; i < s.parts; ++i) {
        const AimPart &p = aim_parts(g.aims)[e.body->first + i];
        const float whole = p.limb ? g.story.value(e.who, p.limb) : 100.0f;
        s.part[i] = {p.name, uint8_t(e.chance[i] + 0.5f), 0, uint8_t(whole > 0 ? fminf(fmaxf(whole, 1), 100) : 0)};
        if (i == a.part && p.limb) s.does = menu::limb_does(p.limb, g.story.wields(e.who) != 0);
        for (int k = 0; k < a.queue.count; ++k) s.part[i].queued += a.queue.shot[k].who == e.who && a.queue.shot[k].part == i ? a.queue.shot[k].rounds : 0;
    }
}

// Every way out goes through here, and what the mode has taken hangs on its state alone ("all is given back", V-11).
void aiming_off(Game &g) {
    const bool was = g.aiming.state != Aiming::OFF;
    if (aiming_plays(g.aiming)) g.aiming.lost[Aiming::BROKEN] += uint32_t(g.aiming.queue.count - g.aiming.next);
    g.aiming.state = Aiming::OFF;
    g.aiming.prefer = 0;
    g.aiming.behind = false;
    if (g.menus.own == Page::AIM) menus_open(g.menus, Page::NONE);
    if (was) {
        g.behind.far = BEHIND_FAR;
        g.me.pitch = fmaxf(-1.3f, fminf(1.3f, g.me.pitch));
    }
}

bool aiming_could(Game &g) { return g.aims && g.aiming.state == Aiming::OFF && weapon_can(g) && !refused(g); }
void aiming_gather(Game &g, float reach) { gather(g, reach); }
void aiming_look_at(Game &g, AimEnemy &e) { look_at(g, e); }
float aiming_reach(const Game &g, const story::Weapon &w) { return reach_with(g, w); }
bool aiming_alive(const Game &g, int slot, Form who) {
    if (slot < 0 || slot >= int(PEOPLE)) return false;
    const Walker &w = g.people.list[slot];
    return w.who == who && w.file && w.down <= 0.5f && !dead(g, who) && minds_me(g, w);
}
bool aiming_sees_slot(Game &g, int slot, Form who, const float eye[3]) {
    if (slot < 0 || slot >= int(PEOPLE)) return false;
    const Walker &w = g.people.list[slot];
    if (w.who != who || !w.file) return false;
    const float at[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + w.file->height * 0.65f};
    return free_line(g, eye, at, who);
}

// Of a rest: what comes back in so many seconds.
void aiming_hour(Game &g, float seconds) {
    if (!g.aims) return;
    const Form me = player(g);
    const float missing = g.story.state->player.damage[story::ACTION_POINTS];
    if (missing > 0) g.story.change_damage(me, story::ACTION_POINTS, aim_back(g.aims->rules, missing, points_of(g), seconds) - missing);
}

void aiming_step(Game &g, const Input &in, float dt, bool busy, bool still) {
    if (!g.aims) return;
    Aiming &a = g.aiming;
    switch (a.state) {
    case Aiming::OFF:
        if (busy || !(in.pressed & BUTTON_L2) || !weapon_can(g)) break;
        if (const int why = refused(g)) refuse(g, why);
        else {
            a.weapon = g.story.wields(player(g));
            if (in_hand(g)) open(g, g.lock.who);
            else a.state = Aiming::DRAWS, a.since = 0, a.prefer = g.lock.who, g.battle.arms.out = true;
        }
        break;
    case Aiming::DRAWS:
        a.since += dt;
        if (busy || (in.pressed & (BUTTON_CIRCLE | BUTTON_START | BUTTON_SELECT)) || a.since > DRAWS || !weapon_can(g)) aiming_off(g); // "drawing has an end" (V-3); L2 again does nothing (#87.1)
        else if (g.story.wields(player(g)) != a.weapon) off(g, TOLD_OTHER);
        else if (const int why = refused(g)) off(g, why);
        else if (in_hand(g)) open(g, a.prefer);
        break;
    case Aiming::LOOKS: case Aiming::CHOOSES: chooses(g, in, dt); break;
    case Aiming::PLAYS: plays(g, in, dt, busy); break;
    }
    // What was spent comes back, but not while it is being spent, on a page or in a talk.
    const Form me = player(g);
    const float missing = g.story.state->player.damage[story::ACTION_POINTS];
    if (missing > 0 && !still && !busy && a.state <= Aiming::DRAWS) g.story.change_damage(me, story::ACTION_POINTS, aim_back(g.aims->rules, missing, points_of(g), dt) - missing);
}

} // namespace play
