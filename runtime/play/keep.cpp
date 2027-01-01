// The last good moment, and back to it when the player has died. All that a story has come to is one block, so it is copied whole.
#include "play.h"
#include "save.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;

namespace {

constexpr float FALLS = 1.6f, DARKENS = 0.9f, CLEARS = 0.8f; // seconds: from death to the way back, of it into the dark; and out of it
constexpr float BACK_WITH = 0.25f; // of the whole health, at least: the last calm moment can be one right after a fight

void back(Game &g) {
    story::Story &s = g.story;
    const bool behind = s.state->player.behind;
    memcpy(static_cast<void *>(s.state), g.kept, story::Story::needs(s.file));
    s.state->player.behind = behind;
    s.resume();
    s.persons->damage = fminf(s.persons->damage, (1 - BACK_WITH) * s.health_most(player(g)));
    s.harm_ends(); // it may be what they died of
    people_clear(g.people);
    minds_clear(g.battle);
    sever_clear(g.sever);
    shake_clear(g.shake);
    g.battle.arms = {};
    g.eyes = {};
    g.talker = 0;
    const Options options = g.menus.options;
    const Quick quick = g.menus.quick;
    const bool ended = g.menus.ended;
    const uint8_t learned = g.hints.learned;
    menus_start(g.menus);
    g.menus.options = options;
    g.menus.quick = quick;
    g.menus.ended = ended;
    hints_clear_fight(g.hints);
    g.hints.learned = learned;
    g.hints.enabled = options.hints;
    lock_drop_load(g.lock, g.lock.l1);
    day_fade_reset(g.day_fade);
    g.calm_since = 0.0f;
    g.ending_won = ending_check(s);
    menus_died(g.menus, s, s.placed_now(player(g)).place, g.by_hand);
    g.dying = 0;
    g.dark = CLEARS;
    ++g.deaths;
    hear_line(g, Heard::HUSH, 0, 0);
    const story::PlacedNow &now = s.placed_now(player(g));
    play_resume(g, now.at, turned(now.yaw), 0);
}

void keeps(Game &g) {
    save_copy(g, g.kept);
    g.save = false;
    ++g.keeps;
}

} // namespace

void keep_step(Game &g, float dt) {
    g.dark = fmaxf(g.dark - dt, 0.0f);
    const Form me = player(g);
    // Who is marked as dead stays so, even if a level gained at that moment has given them health.
    if (g.story.placed_now(me).flags & story::DEAD || g.story.value(me, story::HEALTH) <= 0) {
        if ((g.dying += dt) >= FALLS && g.keeps) back(g);
        return;
    }
    g.dying = 0;
    if (!g.save || !save_can(g)) return;
    keeps(g);
    if (!g.again) g.by_hand = false;
    g.again = false;
}

void keep_now(Game &g) {
    if (!save_can(g)) return;
    keeps(g);
    g.by_hand = true;
}

float keep_dark(const Game &g) {
    const float how = g.dying > 0 ? (g.dying - FALLS + DARKENS) / DARKENS : g.dark / CLEARS;
    return how < 0 ? 0 : how > 1 ? 1 : how;
}

} // namespace play
