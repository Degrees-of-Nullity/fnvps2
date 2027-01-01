// How those who fight do it (docs/fighters.md, F1 to F8), asked after each picture of a fight. Changes nothing in the game.
#pragma once
#include "fight.h"
#include "playing.h"

#include <math.h>
#include <string.h>
#include <vector>

class Fighters {
public:
    // IDLE to LATE as F1 to F8; NEAR_ONE is F4 for each instead of for any two, FRIEND and WALL are both F5.
    // NO_GROUND: stands because the ground there is not loaded; such seconds count nowhere else.
    enum What { IDLE, SHOOTS_LATE, OPEN, NEAR_ANY, NEAR_ONE, FRIEND, WALL, HITS_PLAYER, WALKS_AGAINST, STAYS_BEHIND, NO_GROUND, WHATS };
    struct Row { // as in fighters.rs. bad of all: seconds, shots or people; the longest or farthest, and who, when and where that was
        float bad, all, worst;
        uint32_t who;
        float when, at[3];
    };
    Row rows[2][WHATS] = {}; // the townspeople, and who comes for them
    uint32_t rays = 0, most_rays = 0, steps = 0;
    std::vector<story::Form> those; // who comes

    void step(play::Game &g, float dt) {
        if (g.deaths != deaths_ || g.travels || !g.room) end(g), deaths_ = g.deaths;
        const uint32_t cast = g.battle.rays - rays_;
        rays_ = g.battle.rays;
        const uint32_t borne = g.battle.borne - borne_;
        borne_ = g.battle.borne;
        if (g.travels || !g.room || g.dying > 0 || menus_hold(g.menus)) return;
        now_ += dt, ++steps, rays += cast, most_rays = cast > most_rays ? cast : most_rays;
        const bool asks = (ask_ -= dt) <= 0; // what costs lines, only ten times a second
        if (asks) ask_ += 0.1f;
        bool any_near[2] = {}, any[2] = {};
        const play::Walker *nearest[2] = {};
        for (uint32_t i = 0; i < play::PEOPLE; ++i) {
            const play::Walker &w = g.people.list[i];
            One &o = one_[i];
            if (w.who != o.who) o = {}, o.who = w.who;
            if (!w.who) continue;
            for (size_t k = 0; k < those.size(); ++k)
                if (those[k] == w.who) k < 32 ? fought_ |= uint32_t(lives(g, w.who) ? o.came : o.here) << k : 0u;
            const play::Foe &f = g.battle.foes[i];
            const int side = comes(w.who);
            if (!lives(g, w.who)) {
                o.came = o.came || o.fights < 10; // too short a life to blame
                continue;
            }
            if (!g.story.person(w.who)->enemy || f.who != w.who || !f.enemy) {
                o.idle = o.waits = o.open = o.near = o.against = 0, o.strike = f.strike;
                continue;
            }
            lasts(side, NO_GROUND, w, o.stands, w.waits, dt, 0);
            if (w.waits) {
                o.idle = o.waits = o.open = o.near = o.against = 0, o.could = false, o.strike = f.strike;
                continue;
            }
            o.fights += dt, o.side = side, o.here = true;
            memcpy(o.at, w.body.feet, sizeof o.at);
            const story::Weapon &with = *g.story.weapon(f.weapon);
            const bool gun = with.kind >= story::WEAPON_PISTOL && with.kind <= story::WEAPON_LAUNCHER, acts = f.strike < o.strike;
            o.strike = f.strike;
            const float *there = feet(g, f.enemy);
            const float far = there ? apart(there, w.body.feet) : 1e9f, reach = gun ? with.range > 0 ? float(with.range) : 1100.0f : 150.0f;
            if (acts) o.came = true;

            const bool idle = !w.moves && !acts && f.reload <= 0 && f.lands <= 0 && f.flinch <= 0 && !(f.sees && f.weapon);
            lasts(side, IDLE, w, o.idle, idle, dt, 3);

            // From the first sight, or from the end of a reload, to the shot.
            const bool could = gun && f.sees && far <= reach && f.reload <= 0 && f.doing != play::Foe::FLEES;
            if (could && !o.could) o.waits = 0, o.first = true, rows[side][SHOOTS_LATE].all += 1;
            if (could && o.first) {
                const float was = o.waits;
                o.waits += dt;
                if (was <= 2 && o.waits > 2) rows[side][SHOOTS_LATE].bad += 1;
                worst(rows[side][SHOOTS_LATE], o.waits, w);
            }
            if (acts) o.first = false;
            o.could = could;

            if (gun && asks) o.seen = in_the_open(g, w, f, side);
            if (gun) lasts(side, OPEN, w, o.open, !w.moves && o.seen, dt, 0);

            bool near = false;
            const bool more = others(g, w, side, near); // asked for each
            any[side] |= more;
            any_near[side] |= near;
            if (near) nearest[side] = &w;
            lasts(side, NEAR_ONE, w, o.near, near, dt, 0);

            if (acts && gun) shot(g, w, with, side, f.enemy, f.aims, borne > 0);

            if (!w.moves || apart(w.body.feet, o.from) > 30) memcpy(o.from, w.body.feet, sizeof o.from), o.against = 0;
            lasts(side, WALKS_AGAINST, w, o.against, w.moves, dt, 1);
        }
        for (int side = 0; side < 2; ++side)
            if (any[side]) lasts(side, NEAR_ANY, nearest[side] ? *nearest[side] : g.people.list[0], near_[side], any_near[side], dt, 0);
    }
    // The fight is over, or begins again.
    void end(const play::Game &g) {
        for (One &o : one_) {
            if (o.here && o.fights > 0 && !o.side) {
                Row &r = rows[o.side][STAYS_BEHIND];
                r.all += 1;
                if (!o.came) r.bad += 1, r.worst = o.fights, r.who = o.who, r.when = now_, memcpy(r.at, o.at, sizeof r.at);
            }
            o = {};
        }
        for (size_t k = 0; k < those.size() && now_ > begun_ + 30; ++k) {
            Row &r = rows[1][STAYS_BEHIND];
            r.all += 1;
            if (!(fought_ >> k & 1)) r.bad += 1, r.worst = now_ - begun_, r.who = those[k], r.when = now_, memcpy(r.at, g.story.placed_now(those[k]).at, sizeof r.at);
        }
        fought_ = 0, begun_ = now_;
        near_[0] = near_[1] = 0;
    }

private:
    struct One {
        story::Form who;
        int side;
        bool here, came, could, first, seen;
        float idle, waits, open, near, against, strike, fights, stands, from[3], at[3];
    };
    One one_[play::PEOPLE] = {};
    float near_[2] = {}, now_ = 0, ask_ = 0, begun_ = 0;
    uint32_t fought_ = 0; // bit k: those[k] did
    uint32_t deaths_ = 0, rays_ = 0, borne_ = 0;

    static float apart(const float *a, const float *b) { return hypotf(a[0] - b[0], a[1] - b[1]); }
    int comes(story::Form who) const {
        for (const story::Form f : those)
            if (f == who) return 1;
        return 0;
    }
    static bool lives(const play::Game &g, story::Form who) { return !(g.story.placed_now(who).flags & (story::DEAD | story::ASLEEP)) && g.story.value(who, story::HEALTH) > 0; }
    static const float *feet(const play::Game &g, story::Form who) {
        if (who == play::player(g)) return g.me.feet;
        for (const play::Walker &w : g.people.list)
            if (w.who == who) return w.body.feet;
        return nullptr;
    }
    void worst(Row &r, float value, const play::Walker &w) {
        if (value > r.worst) r.worst = value, r.who = w.who, r.when = now_, memcpy(r.at, w.body.feet, sizeof r.at);
    }
    // What goes on for longer than `most` seconds is bad from its beginning on.
    void lasts(int side, What what, const play::Walker &w, float &t, bool on, float dt, float most) {
        Row &r = rows[side][what];
        r.all += dt;
        const float was = t;
        t = on ? t + dt : 0;
        if (on) worst(r, t, w);
        if (t > most) r.bad += was > most ? dt : t;
    }
    // Somebody of the other side who fights has a free line from the eyes to the breast.
    bool in_the_open(const play::Game &g, const play::Walker &w, const play::Foe &f, int side) const {
        const float breast[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + w.file->height * 0.6f};
        const auto sees = [&](const float *at, float high) {
            const float eye[3] = {at[0], at[1], at[2] + high};
            return apart(at, w.body.feet) < 2500 && play::free_way(g, eye, breast, 10);
        };
        if ((side || f.enemy == play::player(g)) && sees(g.me.feet, player_height(g.me) * 0.9f)) return true;
        for (const play::Walker &v : g.people.list)
            if (v.who && v.who != w.who && lives(g, v.who) && (v.who == f.enemy || g.story.person(v.who)->enemy == w.who) && sees(v.body.feet, v.file->height * 0.9f)) return true;
        return false;
    }
    bool others(const play::Game &g, const play::Walker &w, int side, bool &near) const {
        bool any = false;
        for (const play::Walker &v : g.people.list) {
            if (!v.who || v.who == w.who || comes(v.who) != side || !lives(g, v.who) || !g.story.person(v.who)->enemy) continue;
            any = true;
            near |= apart(v.body.feet, w.body.feet) < 100 && fabsf(v.body.feet[2] - w.body.feet[2]) < PLAYER_HEIGHT;
        }
        return any;
    }
    // What a shot would meet that goes exactly from the muzzle to its aim, as fire() in minds.cpp has both.
    void shot(play::Game &g, const play::Walker &w, const story::Weapon &with, int side, story::Form enemy, float high, bool hit) {
        const float *there = feet(g, enemy);
        if (!there) return;
        float from[3];
        play::muzzle_of(w, w.body.feet, there, from);
        float dir[3] = {there[0] - from[0], there[1] - from[1], there[2] + high - from[2]};
        const float far = sqrtf(dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]);
        for (float &d : dir) d /= fmaxf(far, 1.0f);
        const uint32_t before = g.battle.rays;
        const play::Struck s = play::strike(g, from, dir, fminf(far - 12, with.range > 0 ? float(with.range) : 10000.0f), w.who, 8);
        g.battle.rays = before;
        const bool friends = s.what == play::Struck::PERSON && s.form != enemy && lives(g, s.form == play::player(g) ? enemy : s.form) && (s.form == play::player(g) ? 0 : comes(s.form)) == side;
        const bool wall = (s.what == play::Struck::ROOM || s.what == play::Struck::THING) && far - s.distance > 20;
        Row &a = rows[side][FRIEND], &b = rows[side][WALL];
        a.all += 1, b.all += 1;
        if (friends) a.bad += 1, worst(a, far, w);
        if (wall) b.bad += 1, worst(b, far, w);
        if (enemy == play::player(g)) {
            Row &h = rows[side][HITS_PLAYER];
            h.all += 1;
            if (hit) h.bad += 1, worst(h, far, w);
        }
    }
};
