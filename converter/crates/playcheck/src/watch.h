// Laws about time, asked once a step of any game that runs (docs/trial-run-laws.md, D1 to D14). Changes nothing in the game.
#pragma once
#include "playing.h"
#include "ray.h"

#include <math.h>
#include <set>
#include <stdio.h>
#include <string>
#include <vector>

class Watcher {
public:
    std::vector<std::string> alarms;

    // After each picture; `now`: seconds of play, for the message.
    void step(const Playing *p, float dt, float now) {
        const play::Game &g = p->game;
        const story::Story &s = g.story;
        const story::State &st = *s.state;
        g_ = &g, now_ = now;
        if (g.travels || !g.room) return forget();
        if (p->loads != loads_) forget(), loads_ = p->loads;
        if (g.deaths != deaths_ || g.steps < steps_) grown_.clear(), deaths_ = g.deaths;
        steps_ = g.steps;
        if (g.lost > lost_) alarm(13, 0, "%u things or sounds left out", g.lost);
        if (s.faults > faults_) alarm(13, 1, "%u faults of scripts", s.faults);
        lost_ = g.lost, faults_ = s.faults;
        limits(g);
        if (menus_hold(g.menus)) return;
        if (play::aiming_plays(g.aiming)) dt *= play::AIM_SLOW; // all seconds are the world's

        const float dark = covered(g), quiet = st.speeches || st.talk.who || g.menus.page != Page::NONE || g.eyes.sight || dark > 0 || g.dying > 0 ? 0.0f : 1.0f;
        put_ |= p->bot.at < p->bot.count && p->bot.list[p->bot.at].what == play::Errand::PUT; // corrected: who is put past a door misses what its script gives back
        for (int bit = 0; bit < 7; ++bit)
            if (lasts(taken_[bit], quiet > 0 && !put_ && st.player.held_controls >> bit & 1, dt) > 20) alarm(1, 100 + bit, "control %d is held, and nothing goes on", bit);
        const story::Talk &t = st.talk;
        if (lasts(silent_, t.who && t.speaking != 1 && !t.answers && !st.menu && !st.boxes, dt) > 3) alarm(2, t.who, "a talk without line, choice or end");
        if (t.who) {
            const play::Walker *w = find(g, t.who);
            const float far = w ? apart(w->body.feet, g.me.feet) : -1;
            if (lasts(gone_, !w || far > 600 || !s.visible(t.who) || s.placed_now(t.who).flags & story::DEAD, dt) > 0.5f) alarm(2, t.who, "talks with the player from %g away (-1: is not here)", double(far));
        } else gone_ = 0;
        if (lasts(dark_, dark >= 0.9f, dt) > 20) alarm(4, 0, "the picture is covered");
        if (g.dying > 2.6f && g.keeps) alarm(5, 0, "dead for %g s", double(g.dying));
        grows(g);
        lines(st, g.menus.page == ::Page::NONE ? dt : 0); // a page of the player's stops them, too
        if (lasts(falls_, !g.me.grounded && !g.story.persons[0].seat && !g.eyes.sight, dt) > 5) alarm(10, play::player(g), "falls at %g %g %g", double(g.me.feet[0]), double(g.me.feet[1]), double(g.me.feet[2]));
        const float hands = s.halted() ? 0 : dt; // on a page of the story they do nothing
        ends(arms_[0], g.battle.arms.wait, hands, play::player(g), "the player's next shot");
        ends(arms_[1], g.battle.arms.reload, hands, play::player(g), "the player's reloading");
        ends(arms_[2], g.battle.arms.lands, hands, play::player(g), "the player's blow");
        if (g.menus.notes && g.menus.note_age > 15) alarm(14, 0, "a note for %g s", double(g.menus.note_age));
        const bool stands = st.menu || st.boxes;
        const Camera c = play::camera_of(g);
        for (uint32_t i = 0; i < play::PEOPLE; ++i) {
            const play::Walker &w = g.people.list[i];
            Body &b = body_[i];
            if (w.who != b.who) b = {}, b.who = w.who, b.fresh = true;
            if (!w.who) continue;
            const play::Foe &f = g.battle.foes[i];
            const story::PersonNow &mind = *s.person(w.who);
            const uint16_t flags = s.placed_now(w.who).flags;
            const bool still = stands || st.talk.who == w.who || w.waits || flags & (story::DEAD | story::ASLEEP | story::HELD);
            // D9
            const bool seen = in_picture(g, c, w) && dark < 0.9f;
            float at[4];
            play::people_seen(w, at);
            const float jump = b.fresh ? 0 : hypotf(apart(at, b.was), at[2] - b.was[2]);
            if (seen && b.seen && jump > 40) alarm(9, w.who, "jumps %g units, %g away; package %08x, helped %u", double(jump), double(apart(w.body.feet, g.me.feet)), id(mind.package), g.people.helped);
            memcpy(b.was, at, sizeof b.was), b.seen = seen, b.fresh = false;
            // D10
            if (lasts(b.falls, !w.body.grounded && !w.sits && !w.waits && !stands, dt) > 5) alarm(10, w.who, "in the air at %g %g %g, %g above the floor and %g from the player, package %08x", double(w.body.feet[0]), double(w.body.feet[1]), double(w.body.feet[2]), double(above(g, w)), double(apart(w.body.feet, g.me.feet)), id(w.plan));
            // D3
            const bool goes = w.stage == play::Walker::GOES && !w.sits && !still && !mind.enemy && f.doing == play::Foe::CALM;
            if (!goes || w.plan != b.plan || apart(w.body.feet, b.from) > 50) b.plan = w.plan, b.goes = 0, memcpy(b.from, w.body.feet, sizeof b.from);
            else if ((b.goes += dt) > 30) alarm(3, w.who, "on the way for 30 s and within 50 of %g %g %g; package %08x of type %d", double(b.from[0]), double(b.from[1]), double(b.from[2]), id(w.plan), type(g, w.plan));
            // D11, D12
            if (f.who == w.who && f.enemy && !stands && st.talk.who != w.who) {
                ends(b.ends[0], f.wait, dt, w.who, "somebody's next blow");
                ends(b.ends[1], f.lands, dt, w.who, "somebody's blow");
                ends(b.ends[2], f.reload, dt, w.who, "somebody's reloading");
            }
            if (!mind.enemy || still || f.doing == play::Foe::FLEES || mind.enemy != b.enemy || f.strike < b.strike || apart(w.body.feet, b.fought) > 50) b.enemy = mind.enemy, b.fights = 0, memcpy(b.fought, w.body.feet, sizeof b.fought);
            else if ((b.fights += dt) > 60) alarm(12, w.who, "fights %08x for 60 s without a blow or a way; doing %d, unseen %g", id(mind.enemy), int(f.doing), double(f.unseen));
            b.strike = f.strike;
        }
    }

private:
    struct Count { float for_, was; };
    struct Body {
        story::Form who, plan, enemy;
        bool fresh, seen;
        float was[3], from[3], fought[3], goes, falls, fights, strike;
        Count ends[3];
    };
    struct Line { story::Form who; uint16_t line; uint8_t response; float whole, for_, left; };
    const play::Game *g_ = nullptr;
    float now_ = 0, taken_[7] = {}, silent_ = 0, gone_ = 0, dark_ = 0, falls_ = 0;
    uint32_t deaths_ = 0, steps_ = 0, lost_ = 0, faults_ = 0;
    int loads_ = -1;
    bool put_ = false;
    Count arms_[3] = {};
    Body body_[play::PEOPLE] = {};
    std::vector<Line> said_;
    std::vector<double> grown_;
    std::vector<uint8_t> done_;
    std::set<std::pair<int, uint32_t>> told_;

    static float apart(const float *a, const float *b) { return hypotf(a[0] - b[0], a[1] - b[1]); }
    static float lasts(float &t, bool on, float dt) { return t = on ? t + dt : 0; }
    static const play::Walker *find(const play::Game &g, story::Form who) {
        for (const play::Walker &w : g.people.list)
            if (w.who == who) return &w;
        return nullptr;
    }
    static int type(const play::Game &g, story::Form f) { return g.story.is(f, story::Kind::PACKAGE) ? story::table<story::Package>(g.story.file, story::PACKAGES)[g.story.index(f)].type : -1; }
    uint32_t id(story::Form f) const { return f && f < story::count(g_->story.file, story::FORMS) ? g_->story.forms[f].id : 0; }
    void forget() {
        for (Body &b : body_) b = {};
        said_.clear();
        falls_ = 0;
    }
    template <class... A> void alarm(int law, uint32_t about, const char *what, A... a) {
        if (!told_.insert({law, about}).second) return;
        char text[256], all[400];
        if constexpr (sizeof...(a)) snprintf(text, sizeof text, what, a...);
        else snprintf(text, sizeof text, "%s", what);
        snprintf(all, sizeof all, "D%d at %.1f s, errand %d, place %08x, form %08x: %s", law, double(now_), errand, id(g_->story.state->place), about < 0x10000 ? id(story::Form(about)) : about, text);
        alarms.push_back(all);
    }
    void ends(Count &c, float left, float dt, story::Form who, const char *what) {
        c.for_ = left > 0 && left <= c.was ? c.for_ + dt : 0;
        c.was = left;
        if (c.for_ > 15) alarm(11, who, "%s: %g s left", what, double(left));
    }
    // How much of the picture one colour hides, as draw_fades and play_show do it.
    static float covered(const play::Game &g) {
        const story::State &st = *g.story.state;
        float most = play::keep_dark(g);
        for (int i = 0; i < st.fades; ++i) {
            const story::Fade &f = story::table<story::Fade>(g.story.file, story::FADES)[g.story.index(st.fade[i].fade)];
            if (!f.keys) continue;
            const story::FadeKey *k = story::table<story::FadeKey>(g.story.file, story::FADE_KEYS) + f.first_key;
            const float at = f.lasts ? 0 : f.seconds > 0 ? fminf(st.fade[i].age / f.seconds, 1) : 1;
            int b = 0;
            while (b < f.keys && k[b].at < at) ++b;
            const story::FadeKey &from = k[b ? b - 1 : 0], &to = k[b < f.keys ? b : f.keys - 1];
            const float part = to.at > from.at ? (at - from.at) / (to.at - from.at) : 1;
            most = fmaxf(most, (float(from.colour[3]) + (float(to.colour[3]) - float(from.colour[3])) * part) / 255);
        }
        return most;
    }
    static float above(const play::Game &g, const play::Walker &w) {
        const float from[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + PLAYER_STEP}, down[3] = {0, 0, -1};
        RayHit hit;
        return ray_room(g.room, from, down, 5000, hit) ? hit.distance - PLAYER_STEP : -1;
    }
    static bool in_picture(const play::Game &g, const Camera &c, const play::Walker &w) {
        const float far = apart(w.body.feet, c.eye);
        if (far > 1500 || far < 1) return false;
        const float to[2] = {(w.body.feet[0] - c.eye[0]) / far, (w.body.feet[1] - c.eye[1]) / far};
        if (to[0] * cosf(c.yaw) + to[1] * sinf(c.yaw) < 0.82f || fabsf(c.pitch) > 0.6f) return false; // 35 degrees to each side
        const float breast[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + 0.6f * w.file->height};
        return play::free_way(g, c.eye, breast, 20);
    }
    void limits(const play::Game &g) {
        const story::Story &s = g.story;
        const story::State &st = *s.state;
        const story::Form me = play::player(g);
        const float health = s.value(me, story::HEALTH), most = s.health_most(me);
        if (!(health <= most + 0.01f)) alarm(6, me, "health %g of %g", double(health), double(most));
        for (int i = 1; i < s.persons_count; ++i)
            if (const story::PersonNow &n = s.persons[i]; !(n.damage >= -0.01f)) alarm(6, n.placed, "more than all health: %g", double(-n.damage));
        if (const story::Item *w = s.item(g.battle.arms.item); w && w->rounds && g.battle.arms.loaded > w->rounds) alarm(6, g.battle.arms.item, "%d rounds loaded of %d", g.battle.arms.loaded, w->rounds);
        const story::Form *known = story::table<story::Form>(s.file, story::KNOWN);
        if (s.is(known[story::HOUR], story::Kind::GLOBAL))
            if (const float hour = s.globals[s.index(known[story::HOUR])]; !(hour >= 0 && hour < 24)) alarm(6, known[story::HOUR], "the hour is %g", double(hour));
        for (int i = 0; i < st.held; ++i)
            if (!st.item[i].count || st.item[i].count > 60000) alarm(6, st.item[i].item, "%d of them with %08x", st.item[i].count, id(st.item[i].who));
    }
    void grows(const play::Game &g) {
        const story::Story &s = g.story;
        std::vector<double> is{double(s.state->clock), double(s.state->player.experience)};
        const uint32_t quests = story::count(s.file, story::QUESTS), goals = story::count(s.file, story::GOALS);
        for (uint32_t i = 0; i < quests; ++i) is.push_back(s.quests[i].stage);
        std::vector<uint8_t> done(s.goals, s.goals + goals);
        const bool same = grown_.size() == is.size();
        for (size_t i = 0; same && i < is.size(); ++i)
            if (is[i] < grown_[i]) alarm(7, i < 2 ? uint32_t(0x70000 + i) : story::table<story::Quest>(s.file, story::QUESTS)[i - 2].form, "%s: %g after %g", i == 0 ? "the clock" : i == 1 ? "experience" : "a stage", is[i], grown_[i]);
        for (uint32_t i = 0; same && i < goals; ++i)
            if (done_[i] & story::GOAL_DONE && !(done[i] & story::GOAL_DONE)) alarm(7, 0x80000 + i, "the goal in place %u was done and is not (flags %d)", i, int(done[i]));
        grown_ = is, done_ = done;
    }
    void lines(const story::State &st, float dt) {
        std::vector<Line> now;
        for (int i = 0; i < st.speeches; ++i) {
            const story::Speech &x = st.speech[i];
            Line l{x.who, x.line, x.response, x.left, 0, x.left};
            for (const Line &b : said_)
                if (b.who == l.who && b.line == l.line && b.response == l.response && x.left <= b.left + 0.01f /* or it began again */) l.whole = b.whole, l.for_ = b.for_ + (st.menu || st.boxes || st.talk.who ? 0 : dt);
            if (l.for_ > l.whole + 1) alarm(8, l.who, "says response %d of line %d for %g s instead of %g", int(l.response), int(l.line), double(l.for_), double(l.whole));
            now.push_back(l);
        }
        said_ = now;
    }

public:
    int errand = 0;
};
