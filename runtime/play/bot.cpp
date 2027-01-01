#include "bot.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;
using story::Kind;

namespace {

constexpr float PI = 3.14159265f, BEAT = 0.12f, LONGEST = 150.0f, NEAR = 115.0f, SOFTLY = 0.55f; // the last: how far a stick is pushed that must not make the player run

float angle(float a) { return a > PI ? a - 2 * PI : a < -PI ? a + 2 * PI : a; }
float clamp(float v, float low, float high) { return v < low ? low : v > high ? high : v; }

Form form_of(const story::Story &s, uint32_t id) {
    for (uint32_t i = 1; i < story::count(s.file, story::FORMS); ++i)
        if (s.forms[i].id == id) return Form(i);
    return 0;
}

// Where something is, and what one looks at to use it. False: not in this room.
bool where(Game &g, Form f, float at[3], float middle[3]) {
    if (!g.story.is(f, Kind::PLACED) || room_of(g, g.story.placed_now(f).place) != g.number) return false;
    if (const Walker *w = people_find(g, f)) {
        memcpy(at, w->body.feet, sizeof w->body.feet);
        memcpy(middle, at, sizeof w->body.feet);
        middle[2] += w->down > 0.5f ? 15.0f : w->file->height * 0.7f;
        return true;
    }
    const story::Placed &p = placed(g, f);
    const story::PlacedNow &now = g.story.placed_now(f);
    for (int k = 0; k < 3; ++k) at[k] = now.at[k], middle[k] = p.size > 0 ? p.middle[k] + now.at[k] - p.at[k] : now.at[k];
    return true;
}

bool free_to_shoot(Game &g, Form at) {
    float feet[3], middle[3], eye[3];
    eye_of(g, eye);
    return where(g, at, feet, middle) && free_way(g, eye, middle, 15);
}

void look_at(const Game &g, const float *to, Input &in, float dt) {
    float eye[3];
    eye_of(g, eye);
    const float x = to[0] - eye[0], y = to[1] - eye[1], z = to[2] - eye[2], quick = 0.5f / (PLAYER_TURN * dt);
    in.look_x = clamp(-angle(atan2f(y, x) - g.me.yaw) * quick, -1.0f, 1.0f);
    in.look_y = clamp((atan2f(z, sqrtf(x * x + y * y)) - g.me.pitch) * quick, -1.0f, 1.0f);
    if (g.menus.options.swapped) in.look_y = -in.look_y;
}

void walk_along(const Game &g, float yaw, Input &in) {
    const float a = yaw - g.me.yaw;
    in.move_y = cosf(a);
    in.move_x = -sinf(a);
}

// The way to a point over the floor that is known; straight on where nothing is. False: it is not found yet.
bool way_to(Bot &b, Game &g, const float *at, float &yaw) {
    float aim[3] = {at[0], at[1], at[2]};
    b.waits = ways_to(g.ways, b.travels, g.me.feet, at, aim) == Way::LATER;
    if (b.waits) return false;
    yaw = atan2f(aim[1] - g.me.feet[1], aim[0] - g.me.feet[0]);
    return true;
}

// Past whoever stands in the way, for somebody may stand there for good: on the side that is nearer at first, and then on that one.
float past(Bot &b, const Game &g, Form to, float yaw) {
    constexpr float WIDE = 42.0f;
    for (const Walker &w : g.people.list) {
        if (!w.who || w.who == to || w.down > 0) continue;
        const float x = w.body.feet[0] - g.me.feet[0], y = w.body.feet[1] - g.me.feet[1], far = sqrtf(x * x + y * y);
        if (far > 110.0f || fabsf(w.body.feet[2] - g.me.feet[2]) > PLAYER_HEIGHT) continue;
        const float at = atan2f(y, x), off = angle(yaw - at), wide = far > WIDE ? asinf(WIDE / far) : 0.5f * PI;
        if (fabsf(off) >= (b.passes == w.who ? 0.5f * PI : wide)) continue;
        if (b.passes != w.who) b.passes = w.who, b.left = off >= 0;
        return angle(at + (b.left ? wide : -wide));
    }
    b.passes = 0;
    return yaw;
}

// A closed door that hangs where one is going.
Form shut(const Game &g, float yaw, float middle[3]) {
    for (int i = 0; i < g.solid_count; ++i) {
        const story::Placed &p = placed(g, g.solids[i].form);
        if (p.type != story::PLACED_DOOR || g.solids[i].open > 0.5f || g.story.placed_now(p.form).flags & (story::LOCKED | story::OPEN) || !g.story.visible(p.form)) continue;
        const float x = p.middle[0] - g.me.feet[0], y = p.middle[1] - g.me.feet[1];
        if (x * x + y * y > 120.0f * 120.0f || fabsf(p.middle[2] - g.me.feet[2] - 60.0f) > 100.0f || fabsf(angle(atan2f(y, x) - yaw)) > 1.2f) continue;
        memcpy(middle, p.middle, sizeof p.middle);
        return p.form;
    }
    return 0;
}

// Near a thing, or in a trigger.
bool there(const Game &g, Form to, float far) {
    for (int i = 0; i < g.trigger_count; ++i)
        if (g.triggers[i].form == to) return g.triggers[i].inside & 1;
    return far < NEAR;
}

// True: one is there, and only going there matters. To use it the button is pressed; whether that met it shows in the next step.
bool go(Bot &b, Game &g, Form to, bool use, Input &in, float dt) {
    float at[3], middle[3];
    bool door = false;
    if (!where(g, to, at, middle)) {
        if (!g.story.is(to, Kind::PLACED)) return false;
        to = door_to(g, g.story.placed_now(to).place, g.me.feet, area_at(g, g.me.feet));
        door = true;
        if (!to || !where(g, to, at, middle)) return false;
    }
    if (to != b.heads) b.heads = to, b.nearest = 1e30f, b.stuck = 0;
    const float x = middle[0] - g.me.feet[0], y = middle[1] - g.me.feet[1], far = sqrtf(x * x + y * y);
    if (!use && !door && there(g, to, far)) return true;
    if (g.aim == to && (use || door)) {
        if (b.beat > 0 || !menus_hears(g.menus)) return look_at(g, middle, in, dt), false; // where a press does not count yet none is made
        b.beat = 4 * BEAT;
        in.pressed = BUTTON_CROSS; // without turning on: what lies beside it could come under the cross
        return false;
    }
    const float mx = g.me.feet[0] - b.was[0], my = g.me.feet[1] - b.was[1];
    const float slow = slowness(g); // who goes softly or carries too much needs as much longer to get around anything
    const bool walks = far > 2.0f * NEAR && sqrtf(mx * mx + my * my) > 0.3f * slow * PLAYER_SPEED * dt; // the way may lead away from it at first
    b.was[0] = g.me.feet[0], b.was[1] = g.me.feet[1];
    if (far < b.nearest - 5.0f) b.nearest = far, b.stuck = 0;
    else if (!walks) b.stuck += dt * slow;
    else b.stuck = fmaxf(b.stuck - 0.3f * dt * slow, 0.0f);
    // Within reach of the hand one looks first: the way to what lies on a table may lead down from it and out of reach.
    if (const float up = middle[2] - g.me.feet[2] - PLAYER_EYE; use && far * far + up * up < 150.0f * 150.0f && b.stuck < 1.0f) return look_at(g, middle, in, dt), false;
    float yaw, leaf[3];
    if (!way_to(b, g, at, yaw)) {
        b.stuck = 0; // who waits for the way is not stopped by anything
        return false;
    }
    if (const Form f = shut(g, yaw, leaf)) {
        look_at(g, leaf, in, dt);
        walk_along(g, yaw, in);
        if (g.aim == f && b.beat <= 0 && menus_hears(g.menus)) in.pressed = BUTTON_CROSS, b.beat = 8 * BEAT;
        return false;
    }
    if (far < 300.0f) {
        look_at(g, middle, in, dt);
    } else {
        const float ahead[3] = {g.me.feet[0] + cosf(yaw) * 200.0f, g.me.feet[1] + sinf(yaw) * 200.0f, g.me.feet[2] + PLAYER_EYE};
        look_at(g, ahead, in, dt);
    }
    // Near enough, but something else is in front of it: around it, one way and then the other, then straight on, where both sides are walls.
    if (b.stuck > 1.5f) yaw += float(1 - int(b.since * 0.5f) % 3) * 1.5f;
    else if (far < NEAR * 0.5f && use) return false;
    else yaw = past(b, g, to, yaw);
    walk_along(g, yaw, in);
    return false;
}

// Somebody who fights the player and is near.
Form threat(Game &g) {
    Form best = 0;
    float least = 900;
    for (const Walker &w : g.people.list) {
        if (!w.who || g.story.person(w.who)->enemy != player(g) || g.story.placed_now(w.who).flags & (story::DEAD | story::ASLEEP) || !g.story.visible(w.who)) continue;
        const float x = w.body.feet[0] - g.me.feet[0], y = w.body.feet[1] - g.me.feet[1], far = sqrtf(x * x + y * y);
        if (far < least) least = far, best = w.who;
    }
    return best;
}

// Whether the weapon in the hand is the best that the player has: the most damage of those that have rounds, or of those that strike.
bool well_armed(const Game &g, bool by_hand) {
    const story::State &s = *g.story.state;
    const Form me = player(g);
    const auto worth = [&](Form f) {
        const story::Item *i = g.story.item(f);
        if (!i || i->type != story::ITEM_WEAPON || g.story.condition(me, f) <= 0) return 0.0f;
        const story::Weapon &w = *g.story.weapon(f);
        if (is_blow(w)) return 1.0f + float(i->damage) * 0.01f;
        if (by_hand) return 0.0f;
        return w.kind < story::WEAPON_THROWN && w.kind && g.story.rounds_of(me, f) ? 10.0f + float(i->damage) : 0.0f;
    };
    const float now = worth(g.story.wields(me));
    for (int i = 0; i < s.held; ++i)
        if (s.item[i].who == me && s.item[i].count && worth(s.item[i].item) > now) return false;
    return true;
}

// It chooses as a player would in the bag (24.16, 24.17), only quicker: the weapon that comes after the one in its hand, and what heals it best.
void next_weapon(Bot &b, Game &g, Input &in) {
    if (b.beat > 0) return;
    const story::State &s = *g.story.state;
    const Form me = player(g), worn = g.story.wields(me);
    int at = -1;
    for (int i = 0; i < s.held; ++i)
        if (s.item[i].who == me && s.item[i].item == worn) at = i;
    for (int n = 0; n < s.held; ++n) {
        at = (at + 1) % s.held;
        const Form f = s.item[at].item;
        if (s.item[at].who != me || f == worn || !quick_usable(g.story, f)) continue;
        const story::Weapon &w = *g.story.weapon(f);
        if (!shoots(w) && !is_blow(w) && !g.story.thrown(f)) continue;
        g.menus.quick = {{f}, g.menus.quick.aid, 0, 0};
        break;
    }
    in.pressed |= BUTTON_RIGHT, b.beat = 2 * BEAT;
}
void press_up(Bot &b, Game &g, Input &in) {
    if (const Form cure = menus_cure(g.story)) g.menus.quick.aid = cure;
    in.pressed |= BUTTON_UP, b.beat = 10 * BEAT;
}

constexpr uint8_t BELONGINGS = 1; // the second page of the book (`Tab::TAB_BAG` in menu_inner.h, which only the menus include)

// Somebody who does the player no harm stands between: 1 to the left of the line, -1 to the right, 0 nobody.
int friend_between(const Game &g, const float *eye, const float *to, Form at) {
    const float x = to[0] - eye[0], y = to[1] - eye[1], far = fmaxf(sqrtf(x * x + y * y), 1.0f);
    for (const Walker &v : g.people.list) {
        if (!v.who || v.who == at || v.down > 0.5f || g.story.placed_now(v.who).flags & story::DEAD) continue;
        if (g.story.person(v.who)->enemy == player(g) || g.story.likes(v.who, player(g), story::ENEMY)) continue;
        const float a = v.body.feet[0] - eye[0], b = v.body.feet[1] - eye[1], along = (a * x + b * y) / far, left = (b * x - a * y) / far;
        const float high = eye[2] + (to[2] - eye[2]) * along / far - v.body.feet[2];
        if (along > 0 && along < far && fabsf(left) < 28 && high > -10 && high < v.file->height + 10) return left >= 0 ? 1 : -1;
    }
    return 0;
}

// Turns to it, comes near enough to see it, keeps away from its teeth, and shoots or strikes, but not through a friend: then it steps aside.
void attack(Bot &b, Game &g, Form at, bool by_hand, Input &in, float dt) {
    const Arms &a = g.battle.arms;
    float feet[3], middle[3];
    if (!where(g, at, feet, middle)) return;
    const Walker *w = people_find(g, at);
    if (w) middle[2] = w->body.feet[2] + (w->down > 0.5f ? 12.0f : w->file->height * 0.55f);
    float eye[3];
    eye_of(g, eye);
    const float x = middle[0] - eye[0], y = middle[1] - eye[1], z = middle[2] - eye[2], far = sqrtf(x * x + y * y + z * z), size = w ? 11.0f : fmaxf(placed(g, at).size * 0.4f, 3.0f);
    const story::Weapon &with = *g.story.weapon(a.item);
    const bool blow = is_blow(with), clear = free_way(g, eye, middle, size + 6);
    look_at(g, middle, in, dt);
    const float yaw = atan2f(y, x), off = fmaxf(fabsf(angle(yaw - g.me.yaw)), fabsf(atan2f(z, sqrtf(x * x + y * y)) - g.me.pitch)) * far;
    const float keep = blow ? 60.0f : w ? 700.0f : 450.0f;
    if (!clear || far > keep) {
        float along = yaw;
        if (far < 250 || way_to(b, g, feet, along)) walk_along(g, along, in);
    } else if (w && !blow && far < 260 && g.story.person(at)->enemy == player(g)) walk_along(g, yaw + PI, in);
    if (b.stuck > 2) b.aside = 1.5f, b.turn = !b.turn, b.stuck = 0; // long enough to be past a corner, and to the other side the next time
    const int spares = blow || !clear ? 0 : friend_between(g, eye, middle, at);
    if (spares && b.aside <= 0) b.aside = 0.6f, b.turn = spares < 0;
    if (b.aside > 0) b.aside -= dt, walk_along(g, yaw + (b.turn ? 1.6f : -1.6f), in);
    if (!well_armed(g, by_hand)) {
        next_weapon(b, g, in);
        return;
    }
    // With all its points, as a person would: for a single shot it is not worth standing still.
    if (b.aims && !blow && clear && !spares && b.beat <= 0 && g.story.state->player.damage[story::ACTION_POINTS] < 5 && aiming_could(g)) {
        in.pressed |= BUTTON_L2, b.beat = 8 * BEAT, b.queued = -1; // drawing and opening take their time
        return;
    }
    if (!blow) in.held |= BUTTON_L1;
    const bool fires = clear && !spares && far < (blow ? 95.0f : 1500.0f) && off < size && !b.fires;
    if (fires) in.pressed |= BUTTON_R1;
    b.fires = fires;
}

// Stands before somebody with something in the hand that strikes, and holds it up or not.
void bear(Bot &b, Game &g, Form who, bool guards, Input &in, float dt) {
    float feet[3], middle[3];
    if (!where(g, who, feet, middle)) return;
    look_at(g, middle, in, dt);
    const float x = feet[0] - g.me.feet[0], y = feet[1] - g.me.feet[1];
    if (sqrtf(x * x + y * y) > 70.0f) walk_along(g, atan2f(y, x), in);
    if (!is_blow(*g.story.weapon(g.battle.arms.item))) {
        next_weapon(b, g, in);
    } else if (!g.battle.arms.out) in.held |= BUTTON_SQUARE; // held, it draws
    else if (guards) in.held |= BUTTON_L1;
}

// Goes to where one throws well from, draws back, and lets go when the arc ends at it.
void toss(Bot &b, Game &g, Form at, Input &in, float dt) {
    const Arms &a = g.battle.arms;
    const story::Throw *t = g.story.thrown(a.item);
    float feet[3], middle[3], eye[3], slope;
    if (!where(g, at, feet, middle)) return;
    if (!t || t->way == story::THROW_WAITS) {
        next_weapon(b, g, in);
        return;
    }
    head_of(g, eye);
    const float *set = story::table<float>(g.story.file, story::SETTINGS), falls = t->falls * set[story::THROW_FALLS], x = middle[0] - eye[0], y = middle[1] - eye[1], far = sqrtf(x * x + y * y);
    const float speed = throw_speed(g, *t), yaw = atan2f(y, x), least = float(t->radius) * 0.7f, most = falls > 0 ? fminf(speed * speed / falls * 0.8f, 1100.0f) : 1100.0f;
    const bool there = lob(speed, falls, far, feet[2] - eye[2], slope);
    const float to[3] = {middle[0], middle[1], eye[2] + (there ? slope * far : 0.0f)};
    look_at(g, to, in, dt);
    const bool open = ground(g, feet) && free_to_shoot(g, at);
    if (open && far < least) return walk_along(g, yaw + PI, in);
    if (!there || far > most || !open) {
        float along = yaw;
        if (way_to(b, g, feet, along)) walk_along(g, along, in);
        return;
    }
    if (blast_waits(g)) return; // what the first one does is seen before another goes
    const bool aims = fabsf(angle(yaw - g.me.yaw)) < 0.03f && fabsf(atanf(slope) - g.me.pitch) < 0.03f;
    if (a.winds <= 0 && aims && a.wait <= 0) in.pressed |= BUTTON_R1;
    else if (a.winds > 0 && !(aims && a.winds >= set[story::THROW_WIND_UP])) in.held |= BUTTON_R1;
}

// Which of `count` was chosen least often; `key` makes a number of each.
template <class Key> int fair(const Bot &b, int count, Key key) {
    int best = 0;
    for (int i = 1; i < count; ++i)
        if (b.chosen[key(i) & 255] < b.chosen[key(best) & 255]) best = i;
    return best;
}

// The pin to where the lock opens, let go, then turn.
void picks(const Menus &m, Input &in) {
    if (!menus_hears(m)) return;
    const float off = (m.lock.span_from + m.lock.span_to) / 2 - m.lock.pin, near = (m.lock.span_to - m.lock.span_from) / 4;
    if (off > near || off < -near) in.move_x = off > 0 ? 0.6f : -0.6f;
    else in.held = BUTTON_CROSS;
}

// One button at a time. True: the answer that the errand asks for was given.
bool on_page(Bot &b, const Game &g, const Errand &e, Input &in) {
    const Menus &m = g.menus;
    if (m.page == Page::LOCK && e.what == Errand::PICK && m.of == b.form) return picks(m, in), false;
    if (b.beat > 0 || !menus_hears(m)) return false;
    b.beat = BEAT;
    const story::Talk &talk = g.story.state->talk;
    bool done = false;
    const auto take = [&](int which, uint32_t key) {
        if (m.at[0] != which) return void(in.pressed = BUTTON_DOWN);
        in.pressed = BUTTON_CROSS;
        ++b.chosen[key & 255];
    };
    ++b.rounds;
    switch (m.page) {
    case Page::TALK: {
        if (talk.speaking) {
            if (!b.patient && (b.hurries || b.rounds % 4 == 0)) in.pressed = BUTTON_CROSS;
            break;
        }
        if (!talk.answers || !m.choosing) break;
        int which = -1;
        for (int i = 0; i < talk.answers && e.what == Errand::ANSWER; ++i)
            if (talk.answer[i].topic == b.form) which = i;
        const bool asked = which >= 0;
        if (!asked) which = fair(b, talk.answers, [&](int i) { return talk.answer[i].topic; });
        take(which, talk.answer[which].topic);
        done = asked && in.pressed == BUTTON_CROSS;
        break;
    }
    case Page::BOX: {
        const auto key = [&](int i) { return uint32_t(g.story.state->box[0].message * 7 + m.list[i]); };
        const int which = m.list_count ? fair(b, m.list_count, key) : 0;
        take(which, m.list_count ? key(which) : 0);
        break;
    }
    case Page::RECIPES: { // the one of the errand, if it is there and can be made; everything else is left
        int which = -1;
        for (int i = 0; i < m.list_count && e.what == Errand::ANSWER; ++i)
            if (story::table<story::Recipe>(g.story.file, story::RECIPES)[m.list[i]].form == b.form && m.chosen[i]) which = i;
        if (which >= 0) take(which, b.form);
        else in.pressed = BUTTON_CIRCLE;
        done = which >= 0 && in.pressed == BUTTON_CROSS;
        break;
    }
    case Page::TRADE: { // the thing of the errand, then START; everything else is left
        const int side = e.what == Errand::SELL, first = side ? m.list_mine : 0, end = side ? m.list_count : m.list_mine;
        int at = -1;
        for (int i = first; i < end && (e.what == Errand::BUY || e.what == Errand::SELL); ++i)
            if (m.list[i] == b.form) at = i;
        if (at < 0) in.pressed = BUTTON_CIRCLE;
        else if (m.side != side) in.pressed = side ? BUTTON_RIGHT : BUTTON_LEFT;
        else if (m.at[side] != at - first) in.pressed = BUTTON_DOWN;
        else if (m.amount[at] < e.number && m.amount[at] < g.story.count_of(side ? player(g) : g.story.goods_of(g.story.state->trader), b.form)) in.pressed = BUTTON_CROSS;
        else if (m.refused > 0) break; // it was not enough: once more later
        else in.pressed = BUTTON_START, b.trades = g.story.count_of(player(g), b.form);
        break;
    }
    case Page::CONTAINER:
        done = e.what == Errand::TAKE && m.of == b.form;
        in.pressed = done ? BUTTON_TRIANGLE : BUTTON_CIRCLE;
        break;
    case Page::BOOK:
        if (e.what == Errand::WEAR) { // the page of belongings, the row of the thing and the cross: on or off, as the errand says; then closed
            int which = -1;
            for (int i = 0; i < m.list_count; ++i)
                if (m.list[i] == b.form) which = i;
            const bool worn = g.story.has_on(player(g), b.form);
            if (worn == (e.number == 0)) in.pressed = BUTTON_CIRCLE; // on or off, as the errand says
            else if (m.tab != BELONGINGS) in.pressed = BUTTON_R1;
            else if (which < 0) b.failed = true; // not carried: nothing can be done
            else in.pressed = m.at[0] == which ? BUTTON_CROSS : m.at[0] < which ? BUTTON_DOWN : BUTTON_UP;
        } else if (e.what != Errand::LEARN || !(g.story.state->player.points || g.story.state->player.choices)) in.pressed = BUTTON_CIRCLE;
        else in.pressed = m.tab ? BUTTON_R1 : BUTTON_TRIANGLE;
        break;
    case Page::LEARN: { // all points for the first skill that has room
        int given = 0;
        for (const uint8_t d : m.draft) given += d;
        in.pressed = e.what != Errand::LEARN ? BUTTON_CIRCLE : given == g.story.state->player.points ? BUTTON_START : m.refused > 0 ? BUTTON_DOWN : BUTTON_RIGHT;
        break;
    }
    case Page::PERKS: {
        int which = -1;
        for (int i = 0; i < m.list_count && e.what == Errand::LEARN; ++i)
            if (m.list[i] == b.form) which = i;
        if (which < 0) in.pressed = BUTTON_CIRCLE; // not offered: the errand fails after its time
        else if (m.at[0] != which) in.pressed = BUTTON_DOWN;
        else in.pressed = m.chosen[which] ? BUTTON_START : BUTTON_CROSS, done = m.chosen[which];
        break;
    }
    case Page::TITLE: in.pressed = BUTTON_CROSS; break;
    // What comes once: what is there is kept, and what is missing taken from above; then the question.
    case Page::NAME: in.pressed = m.ask == ASK_KEEP || !m.name[0] ? BUTTON_CROSS : BUTTON_START; break;
    case Page::LOOKS: case Page::TRAITS: in.pressed = m.ask == ASK_KEEP ? BUTTON_CROSS : BUTTON_START; break;
    case Page::ATTRIBUTES: {
        int left = m.total;
        for (int i = 0; i < story::SPECIALS; ++i) left -= m.draft[i];
        in.pressed = m.ask == ASK_KEEP ? BUTTON_CROSS : left <= 0 ? BUTTON_START : m.draft[m.at[0]] < 8 ? BUTTON_RIGHT : BUTTON_DOWN;
        break;
    }
    case Page::SKILLS: {
        int marked = 0, wished = -1, free = -1, other = -1; // the first that is asked for and not marked, that is not marked, and that nobody asked for
        for (int i = m.list_count - 1; i >= 0; --i) {
            const bool wish = b.wishes >> i & 1;
            marked += m.chosen[i];
            if (!m.chosen[i]) free = i, wished = wish ? i : wished;
            else if (!wish) other = i;
        }
        if (b.wishes >> m.list_count || (wished >= 0 && marked == m.total && other < 0)) { // no such row, or more than there is room for
            b.failed = true;
            break;
        }
        const int to = wished < 0 ? free : marked < m.total ? wished : other;
        if (m.ask == ASK_KEEP) in.pressed = BUTTON_CROSS, b.granted |= b.wishes;
        else if (wished < 0 && marked == m.total) in.pressed = BUTTON_START;
        else in.pressed = m.at[0] == to ? BUTTON_CROSS : BUTTON_DOWN;
        break;
    }
    case Page::AIM: { // what is easiest to hit is chosen already; now and then the next one or another part; until nothing more can be queued
        const Aiming &a = g.aiming;
        if (a.state != Aiming::CHOOSES) break;
        if (b.queued < 0 && b.rounds % 4 == 0) in.pressed = b.rounds % 8 ? BUTTON_RIGHT : BUTTON_DOWN;
        else if (b.queued != a.queue.count) in.pressed = g.hud.aim.special_times > 0 && b.rounds % 3 == 0 ? BUTTON_SQUARE : BUTTON_R1, b.queued = a.queue.count;
        else in.pressed = a.queue.count ? BUTTON_CROSS : BUTTON_CIRCLE;
        break;
    }
    default: in.pressed = BUTTON_CIRCLE; break;
    }
    return done;
}

// Title and pause: down to the row, and CROSS. True: the card has done it.
bool keeps(Bot &b, const Game &g, bool saves, bool formats, Input &in) {
    const Menus &m = g.menus;
    if (b.asked) {
        b.failed = card_wrong(m.card);
        if (m.card != (saves ? CardNews::SAVED : CardNews::LOADED)) return false;
        memcpy(saves ? b.before : b.chosen, saves ? b.chosen : b.before, sizeof b.chosen);
        return true;
    }
    b.failed = m.page != Page::NONE && card_wrong(m.card) && (m.card != CardNews::EMPTY || !formats); // looking has shown it already
    if (b.beat > 0 || !menus_hears(m) || card_works(m.card) || b.failed) return false;
    b.beat = BEAT;
    if (m.page == Page::NONE) {
        if (!saves || m.can_save) in.pressed = BUTTON_START;
        else if (g.story.persons[0].seat) in.move_y = 1; // gets up
        return false;
    }
    const bool asks = m.ask == ASK_SAVE || m.ask == ASK_LOAD || m.ask == ASK_FORMAT; // what the cards have; the newest save stands first
    const int row = asks ? m.ask == ASK_FORMAT : m.page == Page::TITLE || saves ? 2 : 3;
    if (m.at[0] != row) in.pressed = BUTTON_DOWN;
    else in.pressed = BUTTON_CROSS, b.asked = asks;
    return false;
}

} // namespace

void bot_start(Bot &b, const Errand *list, int count) {
    memset(static_cast<void *>(&b), 0, sizeof b);
    b.list = list;
    b.count = count;
    b.nearest = 1e30f;
    b.trades = -1;
}

Input bot_step(Bot &b, Game &g, float dt) {
    Input in{};
    if (g.deaths > b.deaths) {
        b.at = b.calm, b.since = 0, b.form = 0, b.heads = 0, b.asked = false;
        memcpy(b.chosen, b.then, sizeof b.chosen);
    } else if (g.keeps != b.keeps) {
        b.calm = b.at;
        memcpy(b.then, b.chosen, sizeof b.then);
    }
    b.deaths = g.deaths, b.keeps = g.keeps;
    if (g.travels || b.failed || b.at >= b.count) return in;
    const Errand &e = b.list[b.at];
    if (!b.form) b.form = form_of(g.story, e.id);
    b.beat -= dt;
    b.since += dt;
    b.waits = false;
    const bool page = g.menus.page != Page::NONE, uses = e.what == Errand::USE || e.what == Errand::TAKE || e.what == Errand::PICK, moves = e.what == Errand::GO || uses, fights = e.what == Errand::HIT || e.what == Errand::KILL || e.what == Errand::THROW;
    bool done = false;
    const float *f = g.me.feet;
    if (fights) {
        b.stuck = fabsf(f[0] - b.stood[0]) + fabsf(f[1] - b.stood[1]) < 20 * dt && !free_to_shoot(g, b.form) ? b.stuck + dt : fmaxf(b.stuck - dt * 0.5f, 0.0f);
        if (b.since <= dt) g.battle.met = 0;
        done = (e.what != Errand::KILL && g.battle.met == b.form) || (g.story.is(b.form, Kind::PLACED) && g.story.placed_now(b.form).flags & story::DEAD);
    }
    memcpy(b.stood, f, sizeof b.stood);
    if (e.what == Errand::PUT && !g.story.halted() && g.story.is(b.form, Kind::PLACED)) {
        const story::PlacedNow &to = g.story.placed_now(b.form);
        const float at[3] = {to.at[0] + sinf(to.yaw) * 70, to.at[1] + cosf(to.yaw) * 70, to.at[2] + 5};
        done = play_go(g, to.place, at, turned(to.yaw) + PI);
    }
    if (e.what == Errand::USE) done = b.form && g.used == b.form;
    if (e.what == Errand::PICK) done = g.story.is(b.form, Kind::PLACED) && !(g.story.placed_now(b.form).flags & story::LOCKED);
    if (b.trades >= 0 && g.story.count_of(player(g), b.form) != b.trades) done = true;
    b.trades = -1;
    if (e.what == Errand::STAGE) done = g.story.stage_of(b.form) >= e.number;
    if (e.what == Errand::GOAL) done = g.story.goal(b.form, e.number) & story::GOAL_SHOWN;
    if (e.what == Errand::WAIT) done = b.since * 10.0f >= float(e.number);
    if (e.what == Errand::WEAR) done = !page && g.story.has_on(player(g), b.form) == (e.number == 0);
    const Form foe = page || g.story.halted() || !weapon_can(g) ? Form(0) : threat(g);
    const float health = g.story.value(player(g), story::HEALTH), most = g.story.health_most(player(g));
    const bool saves = e.what == Errand::SAVE, loads = e.what == Errand::LOAD;
    if ((saves || loads) && (page ? g.menus.page == Page::PAUSE || (loads && g.menus.page == Page::TITLE) : !foe)) done = keeps(b, g, saves, e.number == 1, in);
    else if (page && !done) done = on_page(b, g, e, in);
    else if (e.what == Errand::BEAR) {
        if (b.since <= dt) b.borne = g.battle.borne;
        const bool dead = g.story.is(b.form, Kind::PLACED) && g.story.placed_now(b.form).flags & story::DEAD; // while it waited to save
        done = dead || g.battle.borne - b.borne >= uint32_t(e.number < 0 ? -e.number : e.number);
        if (!g.story.halted() && !done) bear(b, g, b.form, e.number < 0, in, dt);
    } else if (e.what == Errand::THROW && !done && !g.story.halted()) {
        toss(b, g, b.form, in, dt);
    } else if (!done && !g.story.halted() && !foe && b.beat <= 0 && health < most * 0.8f && menus_cure(g.story)) {
        press_up(b, g, in); // whoever has time heals before the next fight, not in it
    } else if (aiming_plays(g.aiming)) { // the shots leave by themselves
    } else if (!done && foe) {
        attack(b, g, foe, false, in, dt);
        if (health < most * 0.4f && b.beat <= 0) press_up(b, g, in);
    } else if (fights && !done && !g.story.halted()) {
        float at[3], middle[3];
        if (where(g, b.form, at, middle)) attack(b, g, b.form, e.number == 1, in, dt);
        else go(b, g, b.form, false, in, dt);
    } else if (moves && !done && !g.story.halted()) done = go(b, g, b.form, uses, in, dt);
    if (e.what == Errand::SNEAK && !(done = g.me.low == (e.number != 0)) && !page && b.beat <= 0) in.pressed |= BUTTON_L3, b.beat = 4 * BEAT;
    if ((e.what == Errand::LEARN || e.what == Errand::WEAR) && !done && !page && b.beat <= 0) in.pressed |= BUTTON_SELECT, b.beat = 4 * BEAT;
    if (g.me.low && minds_know(g) != story::NOT_ASKED) in.move_x *= SOFTLY, in.move_y *= SOFTLY;
    if ((page && moves) || b.waits) b.since -= dt;
    if (e.what == Errand::HURRY) b.hurries = e.number != 0, done = true;
    if (e.what == Errand::AIM) b.aims = e.number != 0, b.failed = b.aims && !g.aims, done = !b.failed; // without its table there is none
    if (e.what == Errand::SKILL) {
        done = e.number >= 0 && e.number <= story::SKILL_LAST - story::BARTER - 1; // one of them is nobody's
        if (done) b.wishes |= uint16_t(1u << e.number);
        else b.failed = true;
    }
    // One press too many, on everything that has just come or gone: down in every second step, as long as it may not count.
    if (b.hurries && !menus_hears(g.menus) && g.menus.since + 2 * dt < HEARS && ++b.hasty % 2) in.pressed |= b.hasty & 2 ? BUTTON_START : BUTTON_CROSS;
    if (done) ++b.at, b.since = 0, b.form = 0, b.heads = 0, b.asked = false;
    else if (b.since > LONGEST) b.failed = true;
    if (b.at >= b.count && b.wishes & ~b.granted) // no page of skills came: the first errand that asked in vain
        for (b.failed = true, b.at = 0; b.list[b.at].what != Errand::SKILL || b.granted >> b.list[b.at].number & 1;) ++b.at;
    in.held |= in.pressed;
    return in;
}

} // namespace play
