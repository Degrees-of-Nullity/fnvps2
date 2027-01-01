#include "limbs.h"
#include "menu_inner.h"
#include "play.h"

#include <bit>
#include <math.h>

namespace play {

using story::Form;

namespace {

constexpr float BLAST_TRUNK = 1.0f / 30, BLAST_LEFT = 0.16f, BLAST_RIGHT = 0.08f; // as the reference engine measured it: of a blast's harm, in points
constexpr float FELLED = 0.8f;                           // seconds that somebody stands for it
constexpr float THROWN_OFF = 0.6f, ASIDE = 0.07f, UP = 0.035f; // of the player: seconds without an attack; how far the view goes, in radians
constexpr float SWAY = 0.0262f, ROUND = 2.5f;            // radians with one arm, seconds for one figure of eight
constexpr float PI = 3.14159265f;

uint8_t bit(int value) { return uint8_t(1 << (value - story::LIMB_FIRST)); }
bool one_hand(const story::Weapon &w) { return w.kind == story::WEAPON_BLOW || w.kind == story::WEAPON_PISTOL || w.kind >= story::WEAPON_THROWN; }

// Percent of all health that breaks it. The player's body is no entry of the table: these are a person's.
int share_of(Game &g, Form who, uint8_t limb) {
    if (const Walker *w = who == player(g) ? nullptr : people_find(g, who); w && w->file)
        if (const AimBody *b = aim_body(g.aims, w->file->id, w->file->bones))
            for (int i = 0; i < b->parts; ++i)
                if (const AimPart &p = aim_parts(g.aims)[b->first + i]; p.limb == limb) return p.share;
    return limb == story::LIMB_FIRST ? 20 : limb == story::LIMB_FIRST + 1 ? 60 : 25;
}

// Who is not steady any more: somebody stands still for a moment, and the player's view and blow go astray.
void staggers(Game &g, Form who, bool now) {
    if (who != player(g)) {
        if (const Walker *w = people_find(g, who))
            if (Foe &f = g.battle.foes[w - g.people.list]; f.who == who && (now || f.flinch > 0)) f.flinch = FELLED, f.lands = 0;
        return;
    }
    Arms &a = g.battle.arms;
    if (!now && a.reels > 0) return;
    a.reels = g.aims->limbs.rests;
    a.lands = a.winds = 0, a.wait = fmaxf(a.wait, THROWN_OFF);
    if (aiming_plays(g.aiming)) return; // the picture is led there
    g.me.yaw += (2 * chance(g.battle) - 1) * ASIDE;
    g.me.pitch = fminf(fmaxf(g.me.pitch + (2 * chance(g.battle) - 1) * UP, -1.3f), 1.3f);
}

bool loses(Game &g, Form who, uint8_t limb, float points) {
    const bool now = g.story.hurt_limb(who, limb, points);
    if (now && who == player(g)) menus_refuse(g.menus, g.story, TOLD_BROKEN + limb - story::LIMB_FIRST);
    return now;
}

} // namespace

void limb_fells(Game &g, Form who) { staggers(g, who, true); }

uint8_t limb_part(Game &g, const Struck &s) {
    const Walker *w = g.aims && s.what == Struck::PERSON && s.form != player(g) ? people_find(g, s.form) : nullptr;
    const AimBody *b = w && w->file ? aim_body(g.aims, w->file->id, w->file->bones) : nullptr;
    return b && s.bone < b->bones ? b->of[s.bone] : NO_PART;
}

uint8_t limb_hit(Game &g, const Struck &s) {
    if (!g.aims || s.what != Struck::PERSON) return 0;
    if (s.form == player(g)) { // by the height, and by the side that it is on
        if (s.head) return story::LIMB_FIRST;
        const float x = s.at[0] - g.me.feet[0], y = s.at[1] - g.me.feet[1], left = cosf(g.me.yaw) * y - sinf(g.me.yaw) * x;
        if (s.at[2] - g.me.feet[2] < 0.5f * player_height(g.me)) return uint8_t(story::LIMB_FIRST + (left > 0 ? 4 : 5));
        return fabsf(left) < 9 ? uint8_t(story::LIMB_FIRST + 1) : uint8_t(story::LIMB_FIRST + (left > 0 ? 2 : 3));
    }
    const Walker *w = people_find(g, s.form);
    const AimBody *b = w && w->file ? aim_body(g.aims, w->file->id, w->file->bones) : nullptr;
    if (!b) return 0;
    if (s.bone >= b->bones) { // a blow that met nobody's skin: the trunk, of who has one
        for (int i = 0; i < b->parts; ++i)
            if (aim_parts(g.aims)[b->first + i].limb == story::LIMB_FIRST + 1) return story::LIMB_FIRST + 1;
        return 0;
    }
    return b->of[s.bone] == NO_PART ? uint8_t(0) : aim_parts(g.aims)[b->first + b->of[s.bone]].limb;
}

float limb_loses(float harm, int limbs, float mine, const story::Change &odds, float most, int share) {
    const float feels = fmaxf(harm * float(limbs) / 100 * mine * odds.times + odds.plus, 0), pool = most * float(share) / 100;
    return pool > 0 ? feels / pool * 100 : 0;
}

bool limb_hurt(Game &g, Form who, Form by, uint8_t limb, float harm, Form weapon) {
    if (!g.aims || !limb || !(harm > 0)) return false;
    const AimWeapon *w = aim_weapon(g.aims, g.story.forms[weapon].id);
    const bool me = who == player(g);
    const float points = limb_loses(harm, w ? w->limbs : 100, me ? g.aims->limbs.mine : 1, me ? g.story.odds(story::POINT_LIMB, 0) : story::Change{1, 0}, g.story.health_most(who), share_of(g, who, limb));
    const bool now = loses(g, who, limb, points);
    if (now || g.story.broken(who) & (bit(limb) | story::TRUNK)) staggers(g, who, now);
    const Form falls = g.story.wields(who);
    if (const Walker *there = people_find(g, who); now && bit(limb) & (story::LEFT_ARM | story::RIGHT_ARM) && g.story.disarm(who) && there) happens(g, Cue::PUT_AWAY, number_of(g, falls), there->body.feet);
    if (now && by == player(g)) battle_set_limbs(g.battle, bit(limb));
    return now;
}

void battle_set_limbs(Battle &b, uint8_t mask) {
    mask &= 0x7fu;
    if (!mask) return;
    uint8_t single = 0;
    if (!(mask & (mask - 1))) {
        for (int k = 0; k < 7; ++k)
            if (mask & (1u << k)) single = uint8_t(story::LIMB_FIRST + k);
    }
    b.hit_tag |= 4;
    b.hit_limb = single ? single : uint8_t(0x80u | mask);
    b.hit_tag_left = 1.5f;
}

void limbs_blast(Game &g, Form who, float harm) {
    if (!g.aims) return;
    bool now = loses(g, who, story::LIMB_FIRST + 1, harm * BLAST_TRUNK);
    now |= loses(g, who, story::LIMB_FIRST + 4, harm * BLAST_LEFT);
    now |= loses(g, who, story::LIMB_FIRST + 5, harm * BLAST_RIGHT);
    if (now) staggers(g, who, true);
}

void limbs_fall(Game &g, Form who, float harm) {
    if (g.aims && g.aims->limbs.falls > 0) loses(g, who, uint8_t(story::LIMB_FIRST + (chance(g.battle) < 0.5f ? 4 : 5)), harm * g.aims->limbs.falls);
}

void limb_after(Game &g, const LimbHit &h) {
    g.battle.limb = h;
    g.sever.death_pending = 0;
    if (h.dies && g.sever.death_handled) {
        g.sever.death_handled = 0;
        return;
    }
    if (h.dead) sever_from_limb_hit(g, h);
}

float broken_spread(const AimLimbs &l, uint8_t b, const story::Weapon &w) {
    const bool left = b & story::LEFT_ARM, right = b & story::RIGHT_ARM, one = one_hand(w);
    const float arms = left && right ? (one ? l.arms_short : l.arms_long) : one ? (right ? l.arm_short : 0.0f) : left || right ? l.arm_long : 0.0f;
    return arms + (b & story::HEAD ? l.head : 0.0f);
}

float limb_spread(const Game &g, Form who, const story::Weapon &w) { return g.aims ? broken_spread(g.aims->limbs, g.story.broken(who), w) : 0; }

float limb_arm(const Game &g, Form who, const story::Weapon &w) { return broken_arm(g.story.broken(who), w); }

float broken_arm(uint8_t b, const story::Weapon &w) {
    const int left = !!(b & story::LEFT_ARM), right = !!(b & story::RIGHT_ARM);
    return one_hand(w) ? float(1 - right) : 1 - 0.5f * float(left + right);
}

float limb_speed(const Game &g, Form who) {
    const uint8_t b = g.aims ? g.story.broken(who) & (story::LEFT_LEG | story::RIGHT_LEG) : 0;
    return !b ? 1.0f : b == (story::LEFT_LEG | story::RIGHT_LEG) ? g.aims->limbs.legs : g.aims->limbs.leg;
}

// Where a figure of eight that lies on its side is at that time: far * sin(p), and far / 2 * sin(2p), which is far * sin(p) * cos(p).
static void eight_at(float clock, float far, float out[2]) {
    const float p = 2 * PI * clock / ROUND;
    out[0] = far * sinf(p), out[1] = out[0] * cosf(p);
}

void limb_sway(Game &g, float dt, float &yaw, float &pitch) {
    Arms &a = g.battle.arms;
    yaw = pitch = 0;
    const int broken = a.aim > 0.5f ? std::popcount(unsigned(g.story.broken(player(g)) & (story::LEFT_ARM | story::RIGHT_ARM))) : 0;
    if (!broken) return void(a.sway = 0);
    // Both ends come from the clock itself: each step begins where the last one ended, and a whole round comes to nothing.
    float before[2], after[2];
    eight_at(a.sway, SWAY * float(broken), before);
    a.sway = fmodf(a.sway + dt, ROUND);
    eight_at(a.sway, SWAY * float(broken), after);
    yaw = after[0] - before[0], pitch = after[1] - before[1];
}

} // namespace play
