// What is heard besides speech: who makes which noise, and when. What it sounds like is the bank's affair (core/bank.h).
#include "menu_inner.h"
#include "play.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;
using story::Kind;

namespace {

constexpr float HEARS = 2200.0f, JUMP = 100.0f; // units: steps from further away are not made; a longer way in one step is no walking
constexpr float FIGHT_NEAR = 2000.0f; // units; the game's setting for its music
constexpr float QUIET = 4.0f, QUIET_MORE = 9.0f; // seconds between what a creature lets be heard by itself
constexpr uint32_t PELLETS_HEARD = 3;            // of one shot

float some(Noisy &n) {
    n.random ^= n.random << 13;
    n.random ^= n.random >> 17;
    n.random ^= n.random << 5;
    return float(n.random >> 8) / 16777216.0f;
}

const story::Person *kind_of(const Game &g, Form who) {
    const Form base = g.story.is(who, Kind::PLACED) ? g.story.base_of(who) : Form(0);
    return g.story.is(base, Kind::PERSON) ? story::table<story::Person>(g.story.file, story::PERSONS) + g.story.index(base) : nullptr;
}

void click(Game &g, Click c) { happens(g, Cue(int(Cue::MENU) + c), 0, nullptr); }
void vats_click(Game &g, VatsClick c) { happens(g, Cue(int(Cue::VATS) + c), 0, nullptr); }

void walk(Game &g, float dt) {
    Noisy &n = g.noisy;
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        const float *feet = w.body.feet;
        const float x = feet[0] - n.stood[i][0], y = feet[1] - n.stood[i][1], gone = sqrtf(x * x + y * y);
        const bool same = n.who[i] == w.who;
        n.stood[i][0] = feet[0], n.stood[i][1] = feet[1];
        n.who[i] = w.who;
        if (!same) n.strode[i] = 0, n.idles[i] = QUIET * some(n);
        if (!w.who || !same || w.down > 0 || w.sits || gone > JUMP || !g.story.visible(w.who) || g.story.placed_now(w.who).flags & (story::DEAD | story::ASLEEP)) continue;
        const float dx = feet[0] - g.me.feet[0], dy = feet[1] - g.me.feet[1];
        if (dx * dx + dy * dy > HEARS * HEARS) continue;
        if (w.creature && (n.idles[i] -= dt) <= 0) {
            n.idles[i] = QUIET + QUIET_MORE * some(n);
            happens(g, Cue::IDLES, number_of_body(g, w.who), feet);
        }
        // A person's step is less than half their height; four feet come down more often.
        const float step = w.file->height * (w.creature ? 0.4f : 0.6f);
        if ((n.strode[i] += gone) < (step > 20 ? step : 20)) continue;
        n.strode[i] = 0;
        ++n.feet[i];
        if (w.creature) happens(g, Cue(int(Cue::FOOT) + n.feet[i] % 4), number_of_body(g, w.who), feet);
        else happens(g, n.feet[i] & 1 ? Cue::STEP_RIGHT : Cue::STEP, 0, feet);
    }
}

// The menus make no noise themselves: what has changed since the last step tells it.
void clicks(Game &g, const Input &in) {
    Noisy &n = g.noisy;
    const Menus &m = g.menus;
    const Form box = m.own == Page::CONTAINER && g.story.is(m.of, Kind::PLACED) && placed(g, m.of).type == story::PLACED_CONTAINER ? m.of : Form(0);
    if (box != n.box) {
        if (n.box) happens(g, Cue::CLOSES, number_of_kind(g, n.box), nullptr);
        if (box) happens(g, Cue::OPENS, number_of_kind(g, box), nullptr);
    } else if (m.page != n.page) {
        if (m.page == Page::AIM || n.page == Page::AIM) { // VATS emits its own Cue::VATS cues (23.21)
        } else if (m.page == Page::BOOK) click(g, CLICK_BOOK);
        else if (m.page == Page::BOX) click(g, CLICK_BOX);
        else if (n.page == Page::BOOK) click(g, CLICK_BOOK_SHUT);
        else if (m.page == Page::NONE && n.page != Page::TALK) click(g, in.pressed & BUTTON_CROSS ? CLICK_CHOOSE : CLICK_BACK);
        else if (m.page != Page::NONE && m.page != Page::TALK) click(g, CLICK_CHOOSE);
    } else if (m.page != Page::NONE && m.page != Page::AIM) {
        if (m.tab != n.tab || m.side != n.side) click(g, CLICK_TURN);
        else if (in.pressed & BUTTON_CROSS && (m.page != Page::TALK || m.choosing)) click(g, CLICK_CHOOSE);
        else if (m.visit == n.visit && memcmp(m.at, n.at, sizeof m.at)) click(g, CLICK_MOVE);
    }
    n.box = box, n.page = m.page, n.visit = m.visit, n.tab = m.tab, n.side = m.side;
    memcpy(n.at, m.at, sizeof n.at);
}

// Watch Aiming state transitions for dedicated VATS cues without editing aiming.cpp (23.21).
void vats_sounds(Game &g, const Input &in) {
    Noisy &n = g.noisy;
    const Aiming &a = g.aiming;
    const Menus &m = g.menus;
    const uint8_t st = uint8_t(a.state), was = n.vats_state;
    const uint8_t qn = uint8_t(a.queue.count);
    const bool new_note = m.notes && m.note[0].kind == menu::NOTE_TOLD && m.note_visit != n.vats_note && ((m.note[0].number >= float(TOLD_NOT_WITH_THIS) && m.note[0].number <= float(TOLD_NOBODY)) || m.note[0].number == float(TOLD_MINE));
    if (was < Aiming::CHOOSES && st == Aiming::CHOOSES) {
        vats_click(g, VATS_ENTER);
    } else if (was == Aiming::CHOOSES && st == Aiming::CHOOSES) {
        if (qn > n.vats_queued) vats_click(g, VATS_QUEUE);
        else if (in.pressed & BUTTON_R1 || (in.pressed & BUTTON_SQUARE && g.hud.aim.special_times > 0)) vats_click(g, VATS_REFUSE);
        else if (a.enemy != n.vats_enemy || a.part != n.vats_part || qn < n.vats_queued) vats_click(g, VATS_MOVE);
    } else if (was == Aiming::CHOOSES && st == Aiming::PLAYS) {
        vats_click(g, VATS_GO);
    } else if (st == Aiming::OFF && m.own == Page::NONE && (m.page == Page::NONE || m.page == Page::AIM)) {
        if (new_note && (was == Aiming::DRAWS || was == Aiming::LOOKS || (was == Aiming::OFF && (in.pressed & BUTTON_L2) && g.aims != nullptr))) vats_click(g, VATS_REFUSE);
        else if (was == Aiming::LOOKS || was == Aiming::CHOOSES) vats_click(g, VATS_EXIT);
    }
    n.vats_state = st, n.vats_enemy = a.enemy, n.vats_part = a.part, n.vats_queued = qn, n.vats_note = m.note_visit;
}

} // namespace

uint32_t number_of(const Game &g, Form f) { return f ? g.story.forms[f].id : 0; }
uint32_t number_of_kind(const Game &g, Form f) { return g.story.is(f, Kind::PLACED) ? number_of(g, g.story.base_of(f)) : 0; }
uint32_t number_of_body(const Game &g, Form who) {
    if (who == player(g)) return MY_BODY;
    const story::Person *p = kind_of(g, who);
    return p ? BODY | p->body : 0;
}
There things_there(const Game &g) {
    const auto is = [](const void *who, uint32_t form) {
        const story::Story &s = static_cast<const Game *>(who)->story;
        return s.is(Form(form), Kind::PLACED) && s.visible(Form(form));
    };
    return {is, &g};
}
Hears music_here(const Game &g, bool spoken) {
    Hears h{g.travels ? -1 : int(g.number), {g.me.feet[0], g.me.feet[1], g.me.feet[2]}, false, spoken, float(g.menus.options.music) / float(LOUDNESS)};
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Foe &f = g.battle.foes[i];
        const Walker &w = g.people.list[i];
        if (!w.who || f.who != w.who || !f.enemy || (f.doing != Foe::STRIKES && f.doing != Foe::SHOOTS && f.doing != Foe::THROWS)) continue;
        const float x = w.body.feet[0] - h.at[0], y = w.body.feet[1] - h.at[1];
        h.fight = h.fight || x * x + y * y < FIGHT_NEAR * FIGHT_NEAR;
    }
    return h;
}
bool is_creature(const Game &g, Form who) {
    const story::Person *p = kind_of(g, who);
    return p && who != player(g) && p->flags & story::PERSON_CREATURE;
}

void happens(Game &g, Cue cue, uint32_t what, const float *at, uint32_t on, const float *normal) {
    if (g.happen_count == HAPPENS || (cue == Cue::HITS && ++g.noisy.hits > PELLETS_HEARD)) return; // so many at once drown each other
    Happening &h = g.happens[g.happen_count++];
    h = {uint8_t(cue), !at, what, on, {}, {}};
    memcpy(h.at, at ? at : g.me.feet, sizeof h.at);
    if (normal) memcpy(h.normal, normal, sizeof h.normal);
}

void noises_told(Game &g, const story::Wanted &w) {
    using story::Do;
    const Form me = player(g);
    const Walker *who = w.who ? people_find(g, w.who) : nullptr;
    switch (w.what_to_do) {
    case Do::SOUND: {
        const bool here = g.story.is(w.who, Kind::PLACED) && w.who != me && room_of(g, g.story.placed_now(w.who).place) == g.number;
        return happens(g, Cue::ASKED, number_of(g, w.what), here ? g.story.placed_now(w.who).at : nullptr);
    }
    case Do::DIED:
        if (who && is_creature(g, w.who)) happens(g, Cue::DIES, number_of_body(g, w.who), who->body.feet);
        return;
    case Do::FIGHT:
        if (who && is_creature(g, w.who)) happens(g, Cue::NOTICES, number_of_body(g, w.who), who->body.feet);
        return;
    case Do::USED:
        if (w.who == me && g.story.is(w.what, Kind::PLACED) && placed(g, w.what).type != story::PLACED_DOOR) happens(g, Cue::USED, number_of_kind(g, w.what), g.story.placed_now(w.what).at);
        return;
    case Do::BELONGINGS: {
        if (w.who != me || g.steps < 2) return;
        for (int i = 0; i < g.happen_count; ++i)
            if (g.happens[i].cue == uint8_t(Cue::TAKEN) || g.happens[i].cue == uint8_t(Cue::DROPPED)) return; // many at once are one
        const story::Item *item = g.story.item(w.what);
        const Page page = g.menus.page;
        if (!item || w.number == 0) return;
        if (w.number > 0) return happens(g, Cue::TAKEN, number_of(g, w.what), nullptr);
        if (page == Page::RECIPES) return; // what comes of it is heard
        const bool gives = page == Page::CONTAINER || page == Page::TRADE;
        if (item->type == story::ITEM_AID && !gives) return happens(g, Cue::USED, number_of(g, w.what), nullptr);
        if (page == Page::BOOK || gives) happens(g, Cue::DROPPED, number_of(g, w.what), nullptr); // a shot takes rounds without one
        return;
    }
    default: return;
    }
}

void noises_step(Game &g, const Input &in, float dt, bool stands_still) {
    if (!stands_still) walk(g, dt);
    clicks(g, in);
    vats_sounds(g, in);
    g.noisy.hits = 0;
}

} // namespace play
