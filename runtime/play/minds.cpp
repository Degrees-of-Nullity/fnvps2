// Whom everybody but the player fights, and how. One of those who are here thinks in each picture: sees, chooses, gives up. What
// they do between two thoughts, going, aiming, striking, costs a few sums. The numbers behind it are what the reference engine measured.
#include "gait.h"
#include "limbs.h"
#include "play.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;
using story::Kind;
using story::PersonNow;
using story::PlacedNow;

namespace {

constexpr float PI = 3.14159265f, SEARCHES = 10, HELPS = 1500, BEATS = 1.2f, HITS = 0.4f, RESTS = 12, FLINCH = 0.35f, STEADFAST = 1.5f, HIDDEN = 0.7f;
constexpr float MAGAZINE_PAUSE = 0.6f, FAR_OFF = 3; // FAR_OFF: seconds after which who has no ground gives up
// Of guards, in seconds: the least that one is held, until a blow is seen, how long it goes on after that, and what who was stopped takes to strike again.
constexpr float GUARDS = 0.6f, SEES = 0.12f, SEES_MORE = 0.23f, GUARDS_ON = 0.3f, STOPPED = 1.0f;
// Of throws: how near and how far away who it is for may be, how far aside it goes in radians, and the least and the most seconds between two.
constexpr float THROWS_FROM = 550, THROWS_TO = 1500, ASIDE = 0.035f, THROWS_AGAIN = 1.6f, THROWS_MORE = 2.0f, THINKS_AGAIN = 0.5f;

float angle(float a) { return a > PI ? a - 2 * PI : a < -PI ? a + 2 * PI : a; }
float clamp(float v, float low, float high) { return v < low ? low : v > high ? high : v; }
float apart(const float *a, const float *b) {
    const float x = a[0] - b[0], y = a[1] - b[1];
    return sqrtf(x * x + y * y);
}

const story::Person &kind_of(const Game &g, Form who) { return story::table<story::Person>(g.story.file, story::PERSONS)[g.story.index(g.story.base_of(who))]; }

bool outdoors(const Game &g) {
    const Form at = g.story.state->place;
    return g.story.is(at, Kind::PLACE) && story::table<story::Place>(g.story.file, story::PLACES)[g.story.index(at)].world;
}

// Where somebody who is here stands; null: is not here.
const float *feet_of(Game &g, Form who) {
    if (who == player(g)) return g.me.feet;
    const Walker *w = people_find(g, who);
    return w ? w->body.feet : nullptr;
}

// Can be fought: is here, lives, and is no ghost.
bool fair(Game &g, Form who) {
    if (!g.story.is(who, Kind::PLACED) || !g.story.visible(who) || !feet_of(g, who)) return false;
    return !(g.story.placed_now(who).flags & (story::DEAD | story::GHOST | story::ASLEEP)) && g.story.value(who, story::HEALTH) > 0;
}

const story::Manner &manner_of(const Game &g, Form who) { return story::table<story::Manner>(g.story.file, story::MANNERS)[g.story.index(g.story.base_of(who))]; }

const float *settings(const Game &g) { return story::table<float>(g.story.file, story::SETTINGS); }

// How well somebody notices somebody else who is `far` from them or, when `by_act`, only what these did there. Nothing in the way is asked
// for only when it can matter: a wall makes it less.
struct Noticed {
    Aware how;
    bool clear; // the way there is free
};
struct Sound {
    const float *at;
    float act;
};
// All that counts for how well somebody notices somebody else, as if nothing were in the way. False: too far away.
bool meets(Game &g, const Walker &w, Form who, bool all_round, const Sound *sound, Noticing &n) {
    const float *set = settings(g), *me = w.body.feet, *feet = feet_of(g, who), *at = sound ? sound->at : feet;
    const float to[3] = {at[0] - me[0], at[1] - me[1], at[2] - me[2]};
    const story::Story &s = g.story;
    const bool out = outdoors(g), his = who == player(g);
    n.far = sqrtf(dot(to, to)), n.outdoors = out;
    if (n.far >= notice_reach(set, out)) return false;
    const Form enemy = s.person(w.who)->enemy;
    n.perception = clamp(s.value(w.who, story::PERCEPTION), 0, 10), n.level = float(kind_of(g, w.who).level);
    n.sees_in_dark = s.value(w.who, story::NIGHT_EYE) != 0;
    n.alert = enemy || g.battle.foes[&w - g.people.list].wary > 0, n.asleep = w.sits == 2, n.busy = enemy && enemy != who;
    const story::Item *worn = s.on_body(who);
    n.weight = worn ? worn->weight : 0, n.armour = uint8_t(worn ? worn->body : 0);
    n.unseen = s.value(who, story::INVISIBLE) >= 1 || s.value(who, story::CHAMELEON) >= 1;
    const Walker *other = his ? nullptr : people_find(g, who);
    const uint8_t flags = his ? uint8_t(0) : kind_of(g, who).flags;
    n.loud = flags & story::PERSON_LOUD ? set[story::NOTICE_LOUD] / set[story::NOTICE_NORMAL] : flags & story::PERSON_SILENT ? set[story::NOTICE_SILENT] / set[story::NOTICE_NORMAL] : 1;
    n.its_level = float(his ? s.state->player.level : kind_of(g, who).level);
    if (his && g.me.low) n.sneaks = true, n.sneak = clamp(s.value(who, story::SNEAK), 0, 100);
    if (sound) n.act = sound->act;
    else n.moves = his ? moves(g) : other->moves, n.runs = his ? runs(g) : other->moves && other->role == ANIMATION_RUN;
    n.light = brightness(g.glow, feet ? feet : at); // who threw what bursts now may be gone: then the light where it is heard
    n.ahead = all_round || fabsf(angle(atan2f(to[1], to[0]) - w.body.yaw)) <= set[story::NOTICE_ASIDE] * PI / 180;
    return n.clear = true;
}
Noticed notices(Game &g, const Walker &w, Form who, bool all_round, const Sound *sound = nullptr) {
    Noticing n{};
    if (!meets(g, w, who, all_round, sound, n)) return {Aware::HIDDEN, false};
    const float *set = settings(g), *me = w.body.feet, *at = sound ? sound->at : feet_of(g, who);
    const Aware most = aware(set, notice(set, n));
    if (most == Aware::HIDDEN) return {most, false};
    const Walker *other = who == player(g) ? nullptr : people_find(g, who);
    // The chest, else the head.
    const float eye[3] = {me[0], me[1], me[2] + w.file->height * 0.9f};
    const float high = other ? other->file->height * (other->sits ? 0.6f : 0.9f) : PLAYER_EYE - g.me.sinks * (PLAYER_EYE - PLAYER_LOW_EYE);
    n.clear = false;
    for (float part = 0.75f; part <= 1 && !n.clear; part += 0.25f) {
        const float there[3] = {at[0], at[1], at[2] + (sound ? 30 : high * part)};
        ++g.battle.rays;
        n.clear = free_way(g, eye, there, 10);
    }
    return n.clear ? Noticed{most, true} : Noticed{aware(set, notice(set, n)), false};
}
void knows(Game &g, const Walker &w, story::Knows how) { g.story.person(w.who)->knows = how; }
story::Knows known(Aware a) { return story::Knows(story::KNOWS_NOT + int(a)); }

// Whether somebody begins a fight with somebody else on their own.
bool minds_them(const Game &g, const Walker &w, Form who, float far) {
    const story::Person &p = kind_of(g, w.who);
    const float aggression = g.story.value(w.who, story::AGGRESSION);
    if (aggression < 1) return false;
    if (g.story.likes(w.who, who, story::ENEMY)) return true;
    if (g.story.likes(w.who, who, story::FRIEND) || g.story.likes(w.who, who, story::ALLY)) return false;
    // Strangers: only the very aggressive, and only near when their kind has a distance for it.
    return aggression >= 2 && (!p.alarm || far < float(p.alarm)) && !g.story.same(g.story.base_of(w.who), g.story.base_of(who));
}

bool stands_by(const Game &g, Form who, Form other) {
    const float helps = g.story.value(who, story::ASSISTANCE);
    if (helps < 1) return false;
    return g.story.likes(who, other, story::ALLY) || (helps >= 2 && g.story.likes(who, other, story::FRIEND)) || g.story.same(g.story.base_of(who), g.story.base_of(other));
}

// Whether somebody who has an enemy in sight leaves them for this one (law 11.46).
bool leaves_for(Game &g, const Walker &w, const Foe &f, Form who, float value, float far) {
    const Form enemy = g.story.person(w.who)->enemy;
    Noticing n{};
    if (f.unseen >= HIDDEN || !feet_of(g, enemy) || !meets(g, w, enemy, true, nullptr, n)) return true;
    return who != enemy && turns_to(notice(settings(g), n), n.far, value, far, f.turned);
}

// How strong somebody is, for the afraid.
float might(const Game &g, Form who) {
    const Form weapon = g.story.wields(who);
    const story::Item *i = g.story.item(weapon);
    float damage = i ? float(i->damage) : 0;
    if (who != player(g) && g.story.weapon(weapon)->kind == story::WEAPON_HANDS) damage = fmaxf(damage, float(kind_of(g, who).damage));
    return fmaxf(g.story.value(who, story::HEALTH), 0.0f) * fmaxf(damage, 2.0f);
}
bool afraid(const Game &g, Form who, Form of) {
    static const float LEAST[5] = {1e6f, 0.375f, 0.1875f, 0.0375f, 0};
    const float least = LEAST[int(clamp(g.story.value(who, story::CONFIDENCE), 0, 4))];
    return least > 0 && might(g, who) < least * might(g, of);
}

void begin(Game &g, Walker &w, Foe &f, Form with, bool tells);

// Whoever stands by somebody comes to their help.
void call(Game &g, const Walker &w, Form against) {
    for (Walker &v : g.people.list) {
        if (!v.who || v.who == w.who || v.who == against || g.story.person(v.who)->enemy || !fair(g, v.who) || apart(v.body.feet, w.body.feet) > HELPS) continue;
        if (against == player(g) && g.story.placed_now(v.who).flags & story::MATE) continue;
        if (stands_by(g, v.who, w.who) && !stands_by(g, v.who, against)) begin(g, v, g.battle.foes[&v - g.people.list], against, false);
    }
}

void begin(Game &g, Walker &w, Foe &f, Form with, bool tells) {
    if (f.who != w.who) f = {}, f.who = w.who, f.flinch = -STEADFAST;
    if (!fair(g, with) || !g.story.fight(w.who, with)) return;
    f.wary = 0, f.wary_me = false;
    memcpy(f.last, feet_of(g, with), sizeof f.last);
    if (const Form line = story::table<Form>(g.story.file, story::KNOWN)[story::FIGHT_LINE]) g.story.say(w.who, with, line, story::IN_PASSING);
    if (tells) call(g, w, with);
}

// Who fights sees others, too: whom they would fight anyway, and who fights them. The best noticed of them may be their next enemy.
bool turns(Game &g, Walker &w, Foe &f) {
    const Form enemy = g.story.person(w.who)->enemy;
    Form best = 0;
    float most = 0, far = 0;
    const auto consider = [&](Form who, const float *at) {
        if (!who || who == w.who || who == enemy || !fair(g, who)) return;
        if (!minds_them(g, w, who, apart(at, w.body.feet)) && (who == player(g) || g.story.person(who)->enemy != w.who)) return;
        Noticing n{};
        if (!meets(g, w, who, true, nullptr, n)) return;
        const float value = notice(settings(g), n);
        if (!best || value > most) best = who, most = value, far = n.far;
    };
    consider(player(g), g.me.feet);
    for (const Walker &v : g.people.list) consider(v.who, v.body.feet);
    if (!best || !leaves_for(g, w, f, best, most, far)) return false;
    const Noticed n = notices(g, w, best, true);
    if (!n.clear || n.how != Aware::SEEN) return false;
    begin(g, w, f, best, false);
    return true;
}

// The mates of the player fight whoever fights the player.
Form of_a_friend(Game &g, const Walker &w) {
    if (!(g.story.placed_now(w.who).flags & story::MATE)) return 0;
    for (const Walker &v : g.people.list)
        if (v.who && v.who != w.who && g.story.person(v.who)->enemy == player(g) && fair(g, v.who) && apart(v.body.feet, w.body.feet) < HELPS) return v.who;
    return 0;
}

// Goes to where something was, or halfway there when it was only suspected.
void go_and_see(Walker &w, Foe &f, const float *at, Aware how, bool about_me) {
    const float part = how == Aware::SEEN ? 1.0f : 0.5f;
    for (int k = 0; k < 3; ++k) f.last[k] = w.body.feet[k] + (at[k] - w.body.feet[k]) * part;
    f.wary = SEARCHES, f.wary_me = about_me;
}

void look_round(Game &g, Walker &w, Foe &f) {
    knows(g, w, story::NOT_ASKED);
    if (g.story.state->talk.who == w.who) return;
    if (const Form v = of_a_friend(g, w)) return begin(g, w, f, v, false);
    if (g.story.value(w.who, story::AGGRESSION) < 1) return;
    // The two nearest: the first may be hidden.
    Form best[2] = {};
    const float reach = notice_reach(settings(g), outdoors(g));
    float least[2] = {reach, reach};
    const auto consider = [&](Form who, const float *at) {
        const float far = apart(at, w.body.feet);
        if (far >= least[1] || !fair(g, who) || !minds_them(g, w, who, far)) return;
        if (who == player(g)) knows(g, w, story::KNOWS_NOT);
        const int k = far < least[0] ? 0 : 1;
        if (!k) best[1] = best[0], least[1] = least[0];
        best[k] = who, least[k] = far;
    };
    consider(player(g), g.me.feet);
    for (const Walker &v : g.people.list)
        if (v.who && v.who != w.who) consider(v.who, v.body.feet);
    for (const Form who : best) {
        if (!who) return;
        const Noticed n = notices(g, w, who, false);
        if (who == player(g)) knows(g, w, known(n.how));
        if (n.how == Aware::SEEN) return begin(g, w, f, who, true);
        // Where no ground is loaded nobody sees anybody (10.7), and who looked for them there would never go on.
        if (n.how == Aware::NOTICED && !w.waits) return go_and_see(w, f, feet_of(g, who), n.how, who == player(g));
    }
}

int full(const story::Item *i) { return i && i->rounds < 255 && i->rounds ? i->rounds : 1; }

// Who has several weapons in the body takes the one for this distance; `spent`: the one in use is empty. Whether it is another now.
bool changes(Game &g, const Walker &w, Foe &f, Form was, bool spent) {
    constexpr int MOST = 4;
    constexpr float AGAIN = 1.5f, TAKES = 0.6f;
    Form own[MOST];
    Grown all[MOST];
    const int n = g.story.grown(w.who, own, MOST);
    if (!n) return false;
    int now = -1;
    for (int i = 0; i < n; ++i) {
        const story::Weapon &a = *g.story.weapon(own[i]);
        const story::Item &it = *g.story.item(own[i]);
        const story::Throw *t = g.story.thrown(own[i]);
        all[i] = {float(a.least), float(a.most), t ? float(t->radius) : 0.0f, float(it.damage) * a.pellets / fmaxf(it.seconds, 0.01f)};
        if (own[i] == was) now = i;
    }
    f.weapon = now >= 0 && f.changed < AGAIN && !spent ? was : own[grown_for(all, n, apart(w.body.feet, f.last), now, spent)];
    if (f.weapon == was) return false;
    f.changed = 0, f.burst = 0, f.reload = 0, f.wait = fmaxf(f.wait, now >= 0 ? TAKES : 0.0f), f.loaded = uint8_t(full(g.story.item(f.weapon)));
    return true;
}

void think(Game &g, Walker &w, Foe &f) {
    PersonNow &mind = *g.story.person(w.who);
    uint16_t &flags = g.story.placed_now(w.who).flags;
    if (flags & story::ASLEEP && flags & story::UNDYING && !(flags & story::DEAD) && g.story.value(w.who, story::HEALTH) <= 0) {
        if (f.rests < RESTS) return;
        mind.damage = g.story.health_most(w.who) * 0.5f;
        flags &= uint16_t(~story::ASLEEP);
    }
    f.rests = 0;
    if (flags & (story::DEAD | story::ASLEEP | story::HELD)) return;
    if (!mind.enemy) return look_round(g, w, f);
    if (mind.enemy != f.enemy) { // a new one, maybe by a script: it knows where
        f.enemy = mind.enemy;
        f.unseen = f.steady = f.turned = 0;
        f.lands = 0, f.burst = 0, f.guard = f.reacts = 0;
        f.post = Foe::FREE, f.wants = Foe::NOTHING, f.runs = f.stood = f.none = 0, f.back = false;
        f.wait = 0.4f + 0.4f * chance(g.battle);
        if (const float *at = feet_of(g, mind.enemy)) memcpy(f.last, at, sizeof f.last);
    }
    if (!fair(g, mind.enemy) || f.unseen > (w.waits ? FAR_OFF : GIVES_UP)) return g.story.peace(w.who);
    const Form was = f.weapon;
    f.weapon = g.story.wields(w.who);
    changes(g, w, f, was, false);
    // Who fights looks about: for a while it makes no difference where the other goes.
    const Noticed n = notices(g, w, mind.enemy, f.unseen < 3);
    f.sees = n.clear && n.how == Aware::SEEN;
    if (f.sees) f.unseen = 0;
    if (turns(g, w, f)) return; // the next thought is about the new one
    if (f.sees) {
    } else if (n.how == Aware::SEEN) memcpy(f.last, feet_of(g, mind.enemy), sizeof f.last); // hears where
    if (mind.enemy == player(g)) mind.knows = known(n.how);
    else mind.knows = g.me.low && fair(g, player(g)) && minds_them(g, w, player(g), apart(g.me.feet, w.body.feet)) ? known(notices(g, w, player(g), false).how) : story::NOT_ASKED;
    // What is thrown is of use only so far away, and for who fights that way; nearer they have their hands.
    if (leaves_hand(*g.story.weapon(f.weapon)) && (!manner_of(g, w.who).throws || apart(w.body.feet, f.last) < THROWS_FROM)) f.weapon = story::table<Form>(g.story.file, story::KNOWN)[story::FISTS];
    if (g.story.value(w.who, story::CONFIDENCE) < 1 || (g.story.person(w.who)->damage > 0 && afraid(g, w.who, mind.enemy))) f.doing = Foe::FLEES;
    else if (!f.sees && f.unseen > (f.doing == Foe::SHOOTS && (f.post == Foe::HIDES || f.post == Foe::PEEKS) ? 6.0f : HIDDEN)) f.doing = Foe::SEARCHES;
    else f.doing = leaves_hand(*g.story.weapon(f.weapon)) ? Foe::THROWS : shoots(*g.story.weapon(f.weapon)) ? Foe::SHOOTS : Foe::STRIKES;
}

float face(Walker &w, const float *at, float dt) {
    const float to = atan2f(at[1] - w.body.feet[1], at[0] - w.body.feet[0]), off = angle(to - w.body.yaw);
    w.body.yaw = angle(w.body.yaw + clamp(off, -7 * dt, 7 * dt));
    return fabsf(off);
}

float blow_reach(const Game &g, const Walker &w, const story::Weapon &with) {
    const story::Person &p = kind_of(g, w.who);
    // From middle to middle: what the record says, and two bodies.
    if (p.flags & story::PERSON_CREATURE) return float(p.reach) + 54;
    return fminf(reach_of(story::table<float>(g.story.file, story::SETTINGS), with), 100.0f);
}

// Who strikes may guard themselves against who strikes too. True: does so now, and nothing else.
bool guards(Game &g, Walker &w, Foe &f, const float *there, float far, float reach, float dt) {
    const story::Manner &m = manner_of(g, w.who);
    const bool mine = f.enemy == player(g);
    const Foe *e = mine ? nullptr : minds_of(g, f.enemy);
    if (!m.guards_struck && !m.guards) return false;
    if ((!mine && !e) || !is_blow(*g.story.weapon(mine ? g.battle.arms.item : e->weapon))) return f.guard = 0, f.reacts = 0, false;
    const float lands = mine ? g.battle.arms.lands : e->lands;
    const bool comes = lands > 0 && far < reach + 40;
    const auto rolls = [&](uint8_t percent) { return chance(g.battle) * 100 < float(percent); };
    if (comes && !f.saw && f.guard <= 0 && f.lands <= 0 && fabsf(angle(atan2f(there[1] - w.body.feet[1], there[0] - w.body.feet[0]) - w.body.yaw)) < 1.3f && rolls(m.guards_struck)) f.reacts = SEES + SEES_MORE * chance(g.battle);
    f.saw = comes;
    if (f.guard <= 0 && f.lands <= 0) {
        if (f.reacts > 0) {
            if ((f.reacts -= dt) <= 0 && comes) f.guard = lands + GUARDS_ON * (1 + chance(g.battle));
        } else if (f.wait <= 0 && f.sees && far <= reach && rolls(comes ? m.guards_struck : m.guards)) {
            const float held = (float(m.least) + float(m.most - m.least) * chance(g.battle)) / 100;
            f.guard = fmaxf(held, GUARDS);
        }
    }
    if (f.guard <= 0) return false;
    face(w, there, dt);
    w.role = ANIMATION_STRIKE, w.time = GUARD_AT, w.game_time = GUARD_AT;
    return true;
}

void fire(Game &g, Walker &w, Foe &f, const story::Weapon &with, const float *at, float high) {
    const Form rounds = g.story.rounds_of(w.who, f.weapon);
    const story::Ammo *load = g.story.rounds(rounds);
    const story::Item *item = g.story.item(f.weapon);
    const float *set = story::table<float>(g.story.file, story::SETTINGS);
    float from[3];
    muzzle_of(w, w.body.feet, at, from);
    float dir[3] = {at[0] - from[0], at[1] - from[1], at[2] + high - from[2]};
    const float far = sqrtf(dot(dir, dir));
    if (far < 1) return;
    const story::Throw *flies = g.story.thrown(f.weapon);
    if (float slope; flies) { // in an arc; when it does not fly so far, as far as it does
        const float flat = fmaxf(sqrtf(dir[0] * dir[0] + dir[1] * dir[1]), 1.0f);
        if (!lob(flies->speed, flies->falls * set[story::THROW_FALLS], flat, dir[2], slope)) slope = 1;
        dir[2] = slope * flat;
    }
    const float all = sqrtf(dot(dir, dir));
    for (float &d : dir) d /= all;
    const Stance s{true, w.moves, false, false, false, item && item->skill ? g.story.value(w.who, item->skill) : 30.0f, g.story.value(w.who, story::STRENGTH), {1, 0}, limb_spread(g, w.who, with)};
    // Nobody hits well before they have aimed for a while.
    const float cone = cone_of(set, with, load, s) + 0.10f * clamp(1 - f.steady / 3, 0, 1);
    const int pellets = load && load->pellets ? load->pellets : with.pellets;
    for (int i = 0; i < pellets; ++i) {
        float out[3];
        scatter(dir, cone, chance(g.battle), chance(g.battle), out);
        if (flies) blast_throw(g, f.weapon, w.who, from, out, flies->speed);
        else strike_hits(g, strike(g, from, out, with.range > 0 ? float(with.range) : 10000.0f, w.who), w.who, with, load);
    }
    const float muzzle[3] = {from[0] + dir[0] * 40, from[1] + dir[1] * 40, from[2] + dir[2] * 40 - 4}, none[3] = {};
    sparks(g, Spark::EMBER, muzzle, none, 1, 0, 0.09f, 4.5f, 0);
    happens(g, Cue::FIRES_THERE, number_of(g, with.item), from);
    minds_hear(g, from, loudness(set, with.sound), w.who);
    f.strike = 0;
}

// Somebody stands so near to who it is for that the blast would reach them, too, and is nobody's enemy here.
bool spares(Game &g, const Walker &w, Form enemy, const float *at, float radius) {
    for (const Walker &v : g.people.list) {
        if (!v.who || v.who == w.who || v.who == enemy || !fair(g, v.who) || apart(v.body.feet, at) > radius) continue;
        if (g.story.person(v.who)->enemy != w.who && !g.story.likes(w.who, v.who, story::ENEMY)) return true;
    }
    return enemy != player(g) && apart(g.me.feet, at) < radius && !g.story.likes(w.who, player(g), story::ENEMY);
}

// How far this one throws, from the hand to the feet of somebody.
float throws_to(const Game &g, const story::Throw &t) {
    const float falls = t.falls * settings(g)[story::THROW_FALLS], fast = float(t.speed);
    return falls > 0 ? fminf(fast * fast / falls * 0.95f, THROWS_TO) : THROWS_TO;
}
bool throws(Game &g, Walker &w, Foe &f, const story::Throw &t, const float *at) {
    const float from[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + w.file->height * 0.9f};
    const float x = at[0] - from[0], y = at[1] - from[1], far = sqrtf(x * x + y * y);
    float slope, dir[3];
    if (far < 1 || spares(g, w, f.enemy, at, t.radius) || !lob(t.speed, t.falls * settings(g)[story::THROW_FALLS], far, at[2] - from[2], slope)) return false;
    const float n = 1 / sqrtf(1 + slope * slope), ahead[3] = {x / far * n, y / far * n, slope * n};
    scatter(ahead, ASIDE, chance(g.battle), chance(g.battle), dir);
    if (!blast_throw(g, t.item, w.who, from, dir, t.speed)) return false;
    happens(g, Cue::ATTACKS, number_of(g, t.item), from);
    g.story.give(w.who, t.item, -1);
    return true;
}

// How somebody stands to who hit them. Mates of the player are allies of the player and of each other.
story::Attitude stands_to(const Game &g, Form who, Form by) {
    const bool his = by == player(g), mate = g.story.placed_now(who).flags & story::MATE;
    if (g.story.value(who, story::AGGRESSION) >= 3 || (!his && g.story.value(by, story::AGGRESSION) >= 3)) return story::NEUTRAL; // knows no friends
    if (mate && (his || g.story.placed_now(by).flags & story::MATE)) return story::ALLY;
    if (g.story.likes(who, by, story::ALLY) || (!his && g.story.same(g.story.base_of(who), g.story.base_of(by)))) return story::ALLY;
    return g.story.likes(who, by, story::FRIEND) ? story::FRIEND : story::NEUTRAL;
}
// Whether somebody lets a hit by `by`, whom they do not fight, pass (laws 11.39 and 11.40), the rule that NVForever worked out.
bool forgives(Game &g, Form who, Foe &f, Form by) {
    const float *set = settings(g);
    const Form me = player(g), enemy = g.story.person(who)->enemy, his = by == me ? 0 : g.story.person(by)->enemy;
    const bool fights = enemy && enemy != by, mate = by != me && g.story.placed_now(by).flags & story::MATE;
    const story::Attitude a = stands_to(g, who, mate ? me : by);
    if (by != me) {
        if (stands_to(g, who, by) != story::NEUTRAL || (fights && his && his != who)) return true;
        // Not meant for this one: a stray hit by a mate is one by the player, in a fight.
        if (!mate || his == who || g.story.likes(by, who, story::ENEMY) || g.story.likes(who, me, story::ENEMY)) return false;
    } else if (a == story::NEUTRAL) {
        // In a fight that the player is in, too, it is one with the others that this one was not meant for.
        bool too = false;
        for (const Walker &v : g.people.list) too |= v.who && v.who != who && g.story.person(v.who)->enemy == me;
        return fights && too;
    }
    const float allowed = set[a == story::ALLY ? enemy || mate ? story::ALLY_HITS : story::ALLY_HITS_CALM : enemy || mate ? story::FRIEND_HITS : story::FRIEND_HITS_CALM];
    if (allowed >= 1000) return true;
    float *ago = f.hit[mate];
    uint8_t &hits = f.hits[mate];
    if (!hits || ago[0] >= set[story::FRIEND_HIT_APART]) {
        hits = uint8_t(hits < FRIEND_HITS_MOST ? hits + 1 : FRIEND_HITS_MOST);
        for (int i = hits - 1; i > 0; --i) ago[i] = ago[i - 1];
        ago[0] = 0;
    }
    if (float(hits) <= allowed) return true;
    hits = 0;
    return false;
}

void blow_lands(Game &g, Walker &w, const story::Weapon &with, Form enemy, const float *at) {
    const float x = at[0] - w.body.feet[0], y = at[1] - w.body.feet[1], far = sqrtf(x * x + y * y);
    const Walker *other = people_find(g, enemy);
    const float high = other ? other->file->height * 0.6f : player_height(g.me) * 0.6f;
    if (far > blow_reach(g, w, with) + 15 || fabsf(at[2] - w.body.feet[2]) > 90 || fabsf(angle(atan2f(y, x) - w.body.yaw)) > 1.0f) return;
    const float eye[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + w.file->height * 0.7f}, to[3] = {at[0], at[1], at[2] + high};
    if (!free_way(g, eye, to, 15)) return;
    const Struck s{Struck::PERSON, false, enemy, far, {at[0], at[1], at[2] + high}, {-x / fmaxf(far, 1), -y / fmaxf(far, 1), 0}};
    strike_hits(g, s, w.who, with, nullptr);
}

} // namespace

// Of a rest: whoever looked for somebody has given up.
void minds_hour(Game &g, float seconds) {
    for (Foe &f : g.battle.foes) {
        f.wary = 0;
        if (f.enemy == player(g)) f.unseen += seconds; // others who fight each other go on when time does
    }
}

bool minds_me(const Game &g, const Walker &w) { return g.story.person(w.who)->enemy == player(g) || minds_them(g, w, player(g), apart(g.me.feet, w.body.feet)); }
const Foe *minds_of(const Game &g, Form who) {
    for (uint32_t i = 0; i < PEOPLE; ++i)
        if (g.people.list[i].who == who && g.battle.foes[i].who == who) return &g.battle.foes[i];
    return nullptr;
}

// Out of sight, out of mind: a fight is over for who is no longer here with the player.
static void leaves(Game &g, const Foe &f) {
    const PersonNow *mind = f.who && f.enemy ? g.story.person(f.who) : nullptr;
    if (mind && mind->enemy == f.enemy) g.story.peace(f.who);
}

void minds_leave(Game &g) {
    blast_leave(g);
    for (const Foe &f : g.battle.foes) leaves(g, f);
    for (const Knocked &k : g.battle.knocked)
        if (k.form) memcpy(g.story.placed_now(k.form).at, k.from, sizeof k.from); // not to hang in the air
}

void minds_clear(Battle &b) {
    for (Foe &f : b.foes) f = {};
    for (Spark &s : b.sparks) s.life = 0;
    for (Fireball &f : b.fireballs) f.size = 0;
    for (Knocked &k : b.knocked) k.form = 0;
    for (Flying &f : b.flying) f.item = 0;
    b.target = 0;
    b.target_left = b.target_health = 0.0f;
    b.target_dead = false;
    b.hit_tag_left = 0.0f;
    b.hit_tag = 0;
    b.hit_limb = 0;
}

void minds_hear(Game &g, const float at[3], float act, Form by) {
    if (act <= 0) return;
    const Sound sound{at, act};
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        Walker &w = g.people.list[i];
        if (!w.who || w.who == by || !fair(g, w.who) || g.story.placed_now(w.who).flags & story::HELD) continue;
        if (g.story.person(w.who)->enemy || g.story.state->talk.who == w.who || !minds_them(g, w, by, apart(w.body.feet, at))) continue;
        Foe &f = g.battle.foes[i];
        const Aware how = notices(g, w, by, false, &sound).how;
        if (how == Aware::HIDDEN) continue;
        if (f.wary > 0) begin(g, w, f, by, true); // the second time it knows
        else go_and_see(w, f, at, how, by == player(g));
    }
}

bool minds_see_me(Game &g, const Walker &w) {
    return fair(g, player(g)) && notices(g, w, player(g), g.story.person(w.who)->enemy == player(g) && g.battle.foes[&w - g.people.list].unseen < 3).how == Aware::SEEN;
}

story::Knows minds_know(const Game &g) {
    story::Knows most = story::NOT_ASKED;
    for (const Walker &w : g.people.list) {
        if (!w.who || g.story.placed_now(w.who).flags & (story::DEAD | story::ASLEEP)) continue;
        const auto k = story::Knows(g.story.person(w.who)->knows);
        if (k > most) most = k;
    }
    return most;
}

Sneak minds_sneak(const Game &g) {
    const Form me = player(g);
    Sneak most = Sneak::HIDDEN;
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        if (!w.who || !g.story.visible(w.who)) continue;
        const uint16_t flags = g.story.placed_now(w.who).flags;
        if (flags & (story::DEAD | story::GHOST | story::ASLEEP)) continue;
        if (g.story.value(w.who, story::HEALTH) <= 0.0f) continue;
        const PersonNow *mind = g.story.person(w.who);
        const Foe &f = g.battle.foes[i];
        const bool matched = f.who == w.who;
        const bool mate = (flags & story::MATE) != 0;
        if (mind->enemy == me) {
            if (w.waits && !(matched && f.enemy == me && (f.sees || f.doing == Foe::SHOOTS || f.doing == Foe::STRIKES || f.doing == Foe::THROWS))) continue;
            if (matched && f.enemy == me && f.doing == Foe::SEARCHES) {
                if (!mate && most < Sneak::CAUTION) most = Sneak::CAUTION;
            } else return Sneak::DANGER;
            continue;
        }
        if (mate || (flags & story::HELD)) continue;
        if (matched && f.wary > 0.0f && f.wary_me) {
            if (most < Sneak::CAUTION) most = Sneak::CAUTION;
            continue;
        }
        if (mind->knows == story::KNOWS && most < Sneak::DETECTED) most = Sneak::DETECTED;
    }
    return most;
}

void minds_struck(Game &g, Form who, Form by, float health) {
    if (who == player(g)) return;
    Walker *w = people_find(g, who);
    if (!w) return;
    Foe &f = g.battle.foes[w - g.people.list];
    if (f.who != who) f = {}, f.who = who, f.flinch = -STEADFAST;
    f.hurt = 1;
    if (is_creature(g, who) && !(g.story.placed_now(who).flags & story::DEAD)) happens(g, Cue::HURT, number_of_body(g, who), w->body.feet);
    if (f.flinch <= -STEADFAST) f.flinch = FLINCH;
    const story::Person &kind = kind_of(g, who);
    if (by == player(g)) f.harmed += health;
    if (g.story.placed_now(who).flags & story::DEAD) {
        // Who did little of it learns nothing from it.
        const float share = story::table<float>(g.story.file, story::SETTINGS)[story::KILL_SHARE] / 100;
        if (f.harmed > 0 && f.harmed >= share * g.story.health_most(who) && kind.experience) g.story.award(float(kind.experience));
        f.harmed = 0;
        return;
    }
    const PersonNow &mind = *g.story.person(who);
    if (mind.enemy == by || who == by) return;
    const float *at = feet_of(g, by), *his = mind.enemy ? feet_of(g, mind.enemy) : nullptr;
    const bool minds = minds_them(g, *w, by, apart(w->body.feet, at ? at : w->body.feet));
    if (!minds && forgives(g, who, f, by)) return;
    // Has enough to do with whom it fights already, unless this one is much nearer. The player and their mates are noticed at once by who had nothing against them.
    if (at && his && (minds || (by != player(g) && !(g.story.placed_now(by).flags & story::MATE)))) {
        Noticing n{};
        if (mind.enemy != f.enemy || !meets(g, *w, by, true, nullptr, n) || !leaves_for(g, *w, f, by, notice(settings(g), n), n.far)) return;
    }
    begin(g, *w, f, by, true);
}

void minds_step(Game &g, float dt) {
    Battle &b = g.battle;
    b.looks = LOOKS, b.cast = b.rays;
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        Foe &f = b.foes[i];
        if (f.who != g.people.list[i].who) {
            leaves(g, f);
            f = {}, f.who = g.people.list[i].who, f.flinch = -STEADFAST;
        }
        f.hurt = fmaxf(f.hurt - dt * 4, 0.0f);
        f.flinch = fmaxf(f.flinch - dt, -STEADFAST);
        f.strike += dt;
        f.changed += dt;
        f.turned += dt;
        f.rests += dt;
        for (int k = 0; k < 2; ++k) {
            for (int j = 0; j < f.hits[k]; ++j) f.hit[k][j] += dt;
            while (f.hits[k] && f.hit[k][f.hits[k] - 1] >= settings(g)[story::FRIEND_HIT_LASTS]) --f.hits[k];
        }
        f.wary = fmaxf(f.wary - dt, 0.0f);
        if (f.wary <= 0.0f) f.wary_me = false;
        f.guard = f.doing == Foe::STRIKES ? fmaxf(f.guard - dt, 0.0f) : 0.0f;
        if (f.who && !g.story.person(f.who)->enemy) f.enemy = 0, f.guard = 0, f.lands = 0, f.doing = f.wary > 0 ? Foe::WARY : Foe::CALM;
    }
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        b.next_mind = (b.next_mind + 1) % int(PEOPLE);
        if (!g.people.list[b.next_mind].who) continue;
        think(g, g.people.list[b.next_mind], b.foes[b.next_mind]);
        break;
    }
}

void minds_face(Walker &w, const float *at, float dt) { face(w, at, dt); }

bool minds_lead(Game &g, Walker &w, float dt) {
    Foe &f = g.battle.foes[&w - g.people.list];
    if (f.who == w.who && !g.story.person(w.who)->enemy && f.wary > 0 && !(g.story.placed_now(w.who).flags & story::HELD)) {
        people_rise(g, w);
        w.plan = 0;
        if (people_walk(g, w, f.last, 60, false, dt) != Walk::GOES) w.stuck = 0, w.body.yaw = angle(w.body.yaw + 1.2f * dt); // looks round
        return true;
    }
    if (f.who != w.who || !f.enemy || f.doing == Foe::CALM || g.story.person(w.who)->enemy != f.enemy) return false;
    const float *there = feet_of(g, f.enemy);
    if (!there || !fair(g, f.enemy)) return false; // the next thought ends it
    people_rise(g, w);
    w.plan = 0; // begins anew afterwards
    f.unseen += dt;
    f.wait = fmaxf(f.wait - dt, 0.0f);
    if (f.sees) memcpy(f.last, there, sizeof f.last);
    const float at[3] = {f.last[0], f.last[1], f.last[2]};
    const float *me = w.body.feet, far = apart(at, me);
    if (GAIT_ON) {
        const float to = atan2f(at[1] - me[1], at[0] - me[0]);
        w.gait_view = angle(w.gait_view + clamp(angle(to - w.gait_view), -7.0f * dt, 7.0f * dt));
    }
    const story::Weapon &with = *g.story.weapon(f.weapon);
    w.holds = with.kind;
    const auto go = [&](const float *to, float within, bool runs) {
        const Walk how = people_walk(g, w, to, within, runs, dt);
        if (how == Walk::STUCK) w.stuck = 0;
        return how;
    };
    if (f.flinch > 0 && f.lands <= 0) {
        w.role = ANIMATION_HIT;
        return true;
    }
    switch (f.doing) {
    case Foe::FLEES: {
        const float n = fmaxf(far, 1.0f), to[3] = {me[0] + (me[0] - at[0]) / n * 400, me[1] + (me[1] - at[1]) / n * 400, me[2]};
        if (far < 2500) go(to, 40, true);
        else face(w, at, dt);
        return true;
    }
    case Foe::SEARCHES:
        if (go(at, 60, true) != Walk::GOES) w.body.yaw = angle(w.body.yaw + 1.2f * dt); // looks round
        return true;
    case Foe::STRIKES: {
        const story::Person &p = kind_of(g, w.who);
        const bool own = with.kind == story::WEAPON_HANDS;
        const float hits = own && p.strikes ? float(p.strikes) / 100 : HITS, beat = own && p.pause ? float(p.pause) / 100 : BEATS;
        const float reach = blow_reach(g, w, with);
        if (f.lands > 0) {
            face(w, at, dt * 0.4f);
            w.role = ANIMATION_STRIKE;
            if ((f.lands -= dt) <= 0) f.lands = 0, blow_lands(g, w, with, f.enemy, there);
            return true;
        }
        if (guards(g, w, f, there, far, reach, dt)) return true;
        if (far > reach - 6) go(at, fminf(reach - 8, 59), true); // from 60 on the end of the map would be near enough for people_walk, and it stops there
        else if (face(w, at, dt) < 0.4f && f.wait <= 0 && f.sees) {
            f.lands = hits, f.strike = 0, f.wait = fmaxf(beat, hits) + 0.2f + 0.7f * chance(g.battle);
            w.role = ANIMATION_STRIKE, w.time = 0, w.game_time = 0;
            happens(g, Cue::ATTACKS, is_creature(g, w.who) && own ? number_of_body(g, w.who) : number_of(g, with.item), me);
        }
        if (!w.moves && (f.strike < beat || !w.creature)) w.role = uint8_t(f.strike < beat ? ANIMATION_STRIKE : ANIMATION_AIM); // to its end, then ready for the next
        return true;
    }
    case Foe::THROWS: {
        const story::Throw *t = g.story.thrown(f.weapon);
        if (!t) return true;
        if (!f.sees || far > throws_to(g, *t)) go(at, 60, true);
        else if (face(w, at, dt) < 0.15f && f.wait <= 0) {
            if (throws(g, w, f, *t, at)) f.wait = THROWS_AGAIN + THROWS_MORE * chance(g.battle), f.strike = 0, w.role = ANIMATION_STRIKE, w.time = 0, w.game_time = 0;
            else f.wait = THINKS_AGAIN;
        }
        if (!w.moves) w.role = uint8_t(f.strike < BEATS ? ANIMATION_STRIKE : ANIMATION_AIM);
        return true;
    }
    default: break;
    }
    // With something that shoots.
    const story::Item *item = g.story.item(f.weapon);
    const float keep = clamp(float(with.range) * 0.8f, 250, 1100), reach = with.range > 0 ? float(with.range) : 10000.0f;
    const Walker *other = people_find(g, f.enemy);
    const float high = other ? other->file->height * (other->sits ? 0.45f : 0.6f) : player_height(g.me) * 0.65f;
    w.role = ANIMATION_AIM;
    if (f.reload > 0 && (f.reload -= dt) <= 0) f.reload = 0, f.loaded = uint8_t(full(item));
    if (stand_step(g, w, f, at, high, dt)) {
        f.steady = f.stood = 0, f.burst = 0;
        if (!f.loaded && f.reload <= 0) { // on the way behind something
            f.reload = with.reload;
            happens(g, Cue::RELOADS, number_of(g, with.item), me);
        }
        return true;
    }
    const bool peeks = f.post == Foe::PEEKS;
    const bool halts = f.halts > 0 && f.post != Foe::FREE; // for a shot, on the way to its post
    if (!peeks && !halts && (!f.sees || far > keep || f.nears > 0)) {
        // On the way it stops for some shots, again and again, and looks for cover before it is there.
        if (f.sees && far < keep + 500 && f.strike < 3) stand_moves_on(g, w, f, false);
        f.runs -= dt;
        if (!f.sees || far > reach || f.runs > 0 || f.reload > 0 || !f.loaded || f.nears > 0) {
            f.steady = f.stood = 0;
            go(at, f.sees ? fminf(keep, fmaxf(far, 230.0f)) - 30 : 60, true);
            if (f.reload > 0 || f.loaded) return true;
        }
    }
    f.steady += dt, f.stood += dt;
    if (f.reload > 0) return true;
    if (!f.loaded) {
        if (changes(g, w, f, f.weapon, true)) return true;
        f.reload = with.reload;
        happens(g, Cue::RELOADS, number_of(g, with.item), me);
        return true;
    }
    // From very near one step aside is a large turn: there it is enough that the line goes past close by.
    if (face(w, at, dt) > fmaxf(0.15f, 9.0f / fmaxf(far, 30.0f)) || f.wait > 0 || !f.sees) return true;
    const story::Ammo *load = g.story.rounds(g.story.rounds_of(w.who, f.weapon));
    if (g.battle.rays - g.battle.cast + 4 + uint32_t(load && load->pellets ? load->pellets : with.pellets) > RAYS_MOST) return true;
    float aim = high;
    if (stand_aims(g, w, f, at, aim) != Blocked::NO) {
        if (halts) f.halts = 0;
        else stand_blocked(f), f.wait = 0.25f;
        f.burst = 0;
        return true;
    }
    if (const story::Throw *t = g.story.thrown(f.weapon); t && (far < t->radius || spares(g, w, f.enemy, at, t->radius))) {
        f.burst = 0, f.wait = THINKS_AGAIN;
        return true;
    }
    fire(g, w, f, with, at, f.aims = aim);
    --f.loaded;
    if (!f.burst) f.burst = uint8_t(with.flags & story::WEAPON_AUTOMATIC ? 3 + int(chance(g.battle) * 5) : 1);
    const float next = item ? item->seconds : 0.5f;
    f.wait = --f.burst ? next : next + MAGAZINE_PAUSE + chance(g.battle);
    if (f.burst) return true;
    if (far > keep) f.runs = 0.9f + 0.7f * chance(g.battle);
    else if (f.stood > 0.6f) stand_moves_on(g, w, f, true);
    return true;
}

void minds_stopped(Game &g, Form who) {
    Walker *w = people_find(g, who);
    if (!w) return;
    Foe &f = g.battle.foes[w - g.people.list];
    f.lands = 0, f.wait = fmaxf(f.wait, STOPPED);
    if (f.flinch <= 0) f.flinch = FLINCH;
}

void minds_show(const Game &g, Scene &out) {
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        const Foe &f = g.battle.foes[i];
        if (!w.who || f.who != w.who || !f.enemy || !f.weapon || w.down > 0) continue;
        bool shown = false;
        for (uint32_t k = 0; k < out.actor_count; ++k) shown |= out.actors[k].who == i;
        if (shown) people_hold(g, w, g.story.weapon(f.weapon)->part, out);
    }
}

} // namespace play
