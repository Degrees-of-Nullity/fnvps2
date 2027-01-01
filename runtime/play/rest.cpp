// Sleeping and waiting: when it may be, and its hours one after the other (docs/invariants.md, chapter 28).
// What an hour is for the story stands in story/hours.cpp, for people in people_hour, for the page in menu_rest.cpp.
#include "play.h"

#include <math.h>

namespace play {

using story::Form;

namespace {
constexpr float EVERY = 0.5f;                     // seconds for an hour: a day and night is over in twelve
constexpr float NEAR_IN = 2000, NEAR_OUT = 3000;  // units: fHostileActorInteriorDistance and ...Exterior..., of which the plugins say nothing else
constexpr uint16_t HOLDS = 1 | 2;                 // story::Player::held_controls: walking, the wrist computer

bool enemy_near(const Game &g) {
    const Form at = g.story.state->place;
    const bool outdoors = g.story.is(at, story::Kind::PLACE) && story::table<story::Place>(g.story.file, story::PLACES)[g.story.index(at)].world;
    const float reach = outdoors ? NEAR_OUT : NEAR_IN;
    for (const Walker &w : g.people.list) {
        if (!w.who || !g.story.visible(w.who) || g.story.placed_now(w.who).flags & (story::DEAD | story::GHOST | story::ASLEEP | story::HELD) || g.story.value(w.who, story::HEALTH) <= 0) continue;
        const float x = w.body.feet[0] - g.me.feet[0], y = w.body.feet[1] - g.me.feet[1], z = w.body.feet[2] - g.me.feet[2];
        if (x * x + y * y + z * z < reach * reach && minds_me(g, w)) return true;
    }
    return false;
}

// Who dies falls while time goes; nobody hangs in the air for a night.
bool body_falls(const Game &g) {
    for (const RagdollSlot &r : g.people.ragdolls)
        if (r.who) return true;
    for (const Walker &w : g.people.list)
        if (w.who && !w.waits && w.down > 0 && w.down < 1) return true;
    return false;
}

// Somebody else's: a kind of person's, or a faction's that the player is not in.
bool of_others(const Game &g, Form bed) {
    const Form owner = placed(g, bed).key, me = player(g);
    if (g.story.is(owner, story::Kind::PERSON)) return !g.story.same(owner, g.story.base_of(me));
    return g.story.is(owner, story::Kind::FACTION) && g.story.rank_in(me, owner) < 0;
}

bool busy(const Game &g) {
    return g.travels || !g.room || g.dying > 0 || g.story.value(player(g), story::HEALTH) <= 0 || g.story.halted() || g.story.state->talk.who || g.eyes.sight || g.aiming.state != Aiming::OFF ||
           g.story.state->player.held_controls & HOLDS;
}
} // namespace

bool rest_in_bed(const Game &g) { return seat_of(g) && placed(g, seat_of(g)).count == 2; }

Told rest_refused(const Game &g, bool sleeps) {
    if (busy(g) || (sleeps && !rest_in_bed(g))) return TOLD_NO_REST; // a script may have put the sleeper elsewhere
    if (!g.me.grounded && !seat_of(g)) return TOLD_NO_REST_AIR;
    bool flies = blast_waits(g) || g.battle.arms.lands > 0 || g.battle.arms.winds > 0 || body_falls(g) || (g.sever.piece.active && !g.sever.piece.resting);
    for (const Knocked &k : g.battle.knocked) flies |= k.form != 0;
    if (flies) return TOLD_NO_REST_FLIES;
    if (enemy_near(g)) return TOLD_NO_REST_ENEMY;
    return sleeps && of_others(g, seat_of(g)) ? TOLD_NO_REST_BED : TOLD_NOTHING;
}

void rest_ask(Game &g) {
    const bool sleeps = rest_in_bed(g);
    if (const Told why = rest_refused(g, sleeps)) return menus_refuse(g.menus, g.story, why);
    g.menus.hours = {};
    g.menus.hours.sleeps = sleeps;
    menus_open(g.menus, Page::REST);
}

void rest_step(Game &g, float real) {
    Menus &m = g.menus;
    Menus::Hours &h = m.hours;
    const bool up = m.own == Page::REST && m.page == Page::REST;
    if (h.gone && !up) { // however it ended: the hours that have gone by are worth keeping, once it is calm
        h.gone = 0;
        g.save = true;
    }
    if (!up || !h.goes || (h.next -= real) > 0) return;
    h.next += EVERY;
    if (const Told why = rest_refused(g, h.sleeps)) { // asked before every hour: the last one may have brought somebody
        menus_open(m, Page::NONE);
        return menus_refuse(m, g.story, why);
    }
    const float seconds = g.story.hour_seconds();
    g.story.rest_hour(h.sleeps);
    aiming_hour(g, seconds);
    minds_hour(g, seconds);
    people_hour(g, seconds);
    ++h.gone;
    if (!--h.left || busy(g)) menus_open(m, Page::NONE);
}

} // namespace play
