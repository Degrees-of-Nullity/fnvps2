#include "playing.h"

using namespace play;
using story::Form;

extern "C" {
const char *aimed_wrong(const AimHeader *f, uint32_t size) { return aim_check(f, size); }
float aimed_cone(const float *set, const story::Weapon *w, const story::Ammo *rounds, float skill, float strength, const story::Change *odds, float broken) {
    return aim_cone(set, *w, rounds, skill, strength, *odds, broken);
}
float aimed_chance(const AimRules *r, const Aimed *a, const story::Change *odds) { return aim_chance(*r, *a, *odds); }
int aimed_burst(const story::Weapon *w, float seconds) { return aim_burst(*w, seconds); }
void aimed_beside(const float *at, float a, float b, float *out) { aim_beside(at, a, b, out); }
void aimed_miss(const float *eye, const float *at, float a, float b, float *out) { aim_miss(eye, at, a, b, out); }
float aimed_reach(const float *set, const AimRules *r, const story::Weapon *w) { return aim_reach(set, *r, *w); }
float aimed_back(const AimRules *r, float missing, float all, float seconds) { return aim_back(*r, missing, all, seconds); }
uint32_t aimed_queue_size() { return sizeof(AimQueue); }
int aimed_add(AimQueue *q, uint16_t who, uint8_t part, float chance, float cost, float points, int loaded, int uses, int burst) {
    return int(aim_add(*q, {who, part, 0, chance, cost, false}, points, loaded, uses, burst));
}
void aimed_take(AimQueue *q) { if (q->count) --q->count; }
int aimed_count(const AimQueue *q) { return q->count; }
int aimed_rounds(const AimQueue *q, int i) { return q->shot[i].rounds; }
int aimed_next(const AimQueue *q, int loaded, int uses, int burst) { return aim_rounds(*q, loaded, uses, burst); }
float aimed_reserved(const AimQueue *q) { return aim_reserved(*q); }

struct AimingNow { // as in aimed.rs
    int32_t state, count, who, part, parts, skin, queued, rolls, hits, told, next, looked, page, lost[Aiming::WAYS];
    float chance[AIM_PARTS], at[AIM_PARTS][3];
    float points, all, sum, closer, yaw, pitch;
    float holds, speed, eye[3]; // of what is shown now
    int32_t whom, hit, last, beside, square;
    float burst[2];
    int32_t near;
};
void aimed_now(const Playing *p, AimingNow *n) {
    const Game &g = p->game;
    const Aiming &a = g.aiming;
    *n = {};
    n->state = a.state, n->count = a.count, n->queued = a.queue.count, n->rolls = int(a.rolls), n->hits = int(a.hits), n->next = a.next, n->sum = a.told;
    n->told = g.menus.notes ? int(g.menus.note[0].kind) << 8 | int(g.menus.note[0].number) : 0;
    n->points = g.hud.aim.points, n->all = g.hud.aim.all;
    n->burst[0] = g.hud.aim.burst[0], n->burst[1] = g.hud.aim.burst[1], n->near = g.hud.aim.near;
    for (int i = 0; i < a.count; ++i) n->looked += a.enemies[i].is != AimEnemy::UNKNOWN;
    const Camera c = camera_of(g);
    n->holds = a.state == Aiming::PLAYS ? a.holds : 0, n->speed = aiming_speed(a), n->whom = aiming_whom(g);
    n->hit = framed_hit(g), n->last = n->hit && a.framed.how == Framed::LAST, n->beside = n->hit && a.framed.beside, n->square = g.land ? g.land->now : -1;
    memcpy(n->eye, c.eye, sizeof c.eye);
    n->closer = c.closer, n->yaw = c.yaw, n->pitch = c.pitch;
    n->page = int(g.menus.page);
    memcpy(n->lost, a.lost, sizeof a.lost);
    if (a.state != Aiming::CHOOSES || a.enemy == a.count) return;
    const AimEnemy &e = a.enemies[a.enemy];
    n->who = e.who, n->part = a.part, n->parts = e.body->parts, n->skin = e.skin;
    memcpy(n->chance, e.chance, sizeof e.chance);
    memcpy(n->at, e.at, sizeof e.at);
}
// Where a part of one of them was aimed at last, and how likely it was to be hit then.
int aimed_at(const Playing *p, Form who, int part, float *at, float *chance) {
    const Aiming &a = p->game.aiming;
    for (int i = 0; i < a.count; ++i) {
        const AimEnemy &e = a.enemies[i];
        if (e.who != who || e.is == AimEnemy::UNKNOWN || part >= e.body->parts || !(e.skin >> part & 1)) continue;
        memcpy(at, e.at[part], sizeof e.at[part]);
        *chance = e.chance[part];
        return 1;
    }
    return 0;
}
// How many people are drawn with one part picked out; of the last one who, and which part.
int aimed_shown(const Playing *p, int *who, int *part) {
    const Game &g = p->game;
    int n = 0;
    uint32_t i = 0;
    for (const Walker &w : g.people.list) {
        Actor a = {};
        aiming_show(g, i++, a);
        if (a.parts) ++n, *who = w.who, *part = a.part;
    }
    return n;
}
// What may happen between two pictures (`World` in proofs/tla/Aim.tla).
void aimed_event(Playing *p, int what, Form form) {
    Game &g = p->game;
    story::State &s = *g.story.state;
    switch (what) {
    case 0: s.box[0] = {}, s.boxes = 1, s.menu = story::BOX_MENU; break;
    case 1: s.boxes = 0, s.menu = 0; break;
    case 2: memset(static_cast<void *>(&s.talk), 0, sizeof s.talk), s.talk.who = form; break;
    case 3: memset(static_cast<void *>(&s.talk), 0, sizeof s.talk); break;
    case 4: g.battle.arms.raise = 0; break; // the weapon does not come into the hand
    case 5: g.story.use(form); break;       // another one
    case 6: g.story.persons[0].seat = form; break;
    }
}
// The shot of the queue: whom, which part, how many rounds, the chance.
int aimed_shot(const Playing *p, int i, int *who, int *part, int *rounds, float *chance) {
    const AimQueue &q = p->game.aiming.queue;
    if (i >= q.count) return 0;
    *who = q.shot[i].who, *part = q.shot[i].part, *rounds = q.shot[i].rounds, *chance = q.shot[i].chance;
    return 1;
}
struct AimScene { // as in aimed.rs
    float eye[3], yaw, pitch, closer, target_h, target_mid[3], tint[3];
    int32_t quads, chosen_found, behind_shown, held_shown;
    uint8_t pick_rgb[3], pick_pad;
};
void aimed_scene(Playing *p, const void *style, AimScene *out) {
    *out = {};
    play::play_show(p->game, p->scene, *static_cast<const StyleHeader *>(style));
    const Camera &c = p->scene.camera;
    memcpy(out->eye, c.eye, sizeof c.eye);
    out->yaw = c.yaw, out->pitch = c.pitch, out->closer = c.closer;
    out->quads = int32_t(p->scene.quads.count);
    out->held_shown = p->scene.has_held;
    const Game &g = p->game;
    const Aiming &a = g.aiming;
    for (int i = 0; i < a.count && aiming_plays(a); ++i) { // PLAYS: only who it is, and where
        const Walker &w = g.people.list[a.enemies[i].place];
        if (!w.who || w.who != aiming_whom(g) || !w.file) continue;
        out->target_h = w.sits ? w.file->height * 0.72f : w.file->height;
        for (int k = 0; k < 3; ++k) out->target_mid[k] = w.body.feet[k] + (k == 2 ? out->target_h * 0.5f : 0);
    }
    if (a.state == Aiming::CHOOSES && a.enemy < a.count) {
        const AimEnemy &e = a.enemies[a.enemy];
        const Walker &w = g.people.list[e.place];
        if (w.who == e.who && w.file) {
            out->target_h = w.sits ? w.file->height * 0.72f : w.file->height;
            out->target_mid[0] = w.body.feet[0];
            out->target_mid[1] = w.body.feet[1];
            out->target_mid[2] = w.body.feet[2] + out->target_h * 0.5f;
        }
        for (uint32_t i = 0; i < p->scene.actor_count; ++i) {
            if (p->scene.actors[i].who == e.place) {
                memcpy(out->tint, p->scene.actors[i].lit.tint, sizeof out->tint);
                memcpy(out->pick_rgb, p->scene.actors[i].pick_rgb, sizeof out->pick_rgb);
                out->chosen_found = 1;
            }
            if (g.behind.body.file && p->scene.actors[i].who == PEOPLE) out->behind_shown = 1;
        }
    }
}
int aimed_quad(const Playing *p, int i, int *rect, uint32_t *color, int *texture) {
    if (i < 0 || uint32_t(i) >= p->scene.quads.count) return 0;
    const Quad &q = p->scene.quads.list[i];
    rect[0] = q.x, rect[1] = q.y, rect[2] = q.width, rect[3] = q.height;
    *color = q.color, *texture = q.texture;
    return 1;
}
int aimed_quad_uv(const Playing *p, int i, int *rect, uint32_t *color, int *texture, int *uv) {
    if (i < 0 || uint32_t(i) >= p->scene.quads.count) return 0;
    const Quad &q = p->scene.quads.list[i];
    rect[0] = q.x, rect[1] = q.y, rect[2] = q.width, rect[3] = q.height;
    *color = q.color, *texture = q.texture;
    uv[0] = q.u, uv[1] = q.v, uv[2] = q.across, uv[3] = q.down;
    return 1;
}
uint32_t aimed_style_accent(const void *style) {
    return style_color(static_cast<const StyleHeader *>(style), STYLE_ACCENT) & 0x00ffffffu;
}
uint32_t aimed_style_wrong(const void *style) {
    return style_color(static_cast<const StyleHeader *>(style), STYLE_WRONG) & 0x00ffffffu;
}
}
#include "limbs.h"

// Of limbs (tests/limbs.rs).
extern "C" {
float limbs_value(const Playing *p, Form who, int value) { return p->game.story.value(who, value); }
int limbs_broken(const Playing *p, Form who) { return p->game.story.broken(who); }
float limbs_most(const Playing *p, Form who) { return p->game.story.health_most(who); }
int limbs_hurt(Playing *p, Form who, int value, float points) { return p->game.story.hurt_limb(who, value, points); }
// One hit on the skin of a bone, or on the player at a point beside the feet; the harm to the health.
float limbs_strike(Playing *p, Form by, Form who, Form weapon, int bone, const float *at) {
    Game &g = p->game;
    const float before = g.story.value(who, story::HEALTH);
    const Walker *w = people_find(g, who);
    const AimBody *b = w && g.aims ? aim_body(g.aims, w->file->id, w->file->bones) : nullptr;
    Struck s{Struck::PERSON, b ? aim_is_head(w->file, *b, b->of[bone]) : at[2] > 0.85f * player_height(g.me), who, 100.0f, {}, {0, 0, 1}, uint8_t(bone)};
    const float *feet = w ? w->body.feet : g.me.feet;
    for (int k = 0; k < 3; ++k) s.at[k] = feet[k] + at[k];
    strike_hits(g, s, by, *g.story.weapon(weapon), nullptr);
    return before - g.story.value(who, story::HEALTH);
}
// What the first of somebody that a line meets is: whether of the head, and the condition that a hit there takes from.
int limbs_line(Playing *p, const float *from, const float *dir, Form by, int *head) {
    const Struck s = strike(p->game, from, dir, 5000, by);
    *head = s.head;
    return s.what == Struck::PERSON ? limb_hit(p->game, s) : -1;
}
void limbs_part(const Playing *p, Form who, int bone, int *limb, int *share) { // of the body in the table
    const Walker *w = people_find(const_cast<Playing *>(p)->game, who);
    const AimBody *b = w && p->game.aims ? aim_body(p->game.aims, w->file->id, w->file->bones) : nullptr;
    *limb = *share = 0;
    if (!b || bone >= b->bones || b->of[bone] == NO_PART) return;
    const AimPart &a = aim_parts(p->game.aims)[b->first + b->of[bone]];
    *limb = a.limb, *share = a.share;
}
void limbs_blow(Playing *p, Form who, int blast, float harm) { blast ? limbs_blast(p->game, who, harm) : limbs_fall(p->game, who, harm); }
void limbs_are(const Playing *p, Form who, Form weapon, float *out) {
    const story::Weapon &w = *p->game.story.weapon(weapon);
    out[0] = limb_spread(p->game, who, w), out[1] = limb_arm(p->game, who, w), out[2] = limb_speed(p->game, who);
}
// The last hit on anybody, as limb_after was told of it.
void limbs_last(const Playing *p, int *n, float *x) {
    const LimbHit &h = p->game.battle.limb;
    const int all[] = {h.who, h.by, h.weapon, h.bone, h.part, h.limb, h.dead, h.dies, h.broken, h.blast};
    for (int i = 0; i < 10; ++i) n[i] = all[i];
    x[0] = h.harm, x[1] = h.left;
    for (int k = 0; k < 3; ++k) x[2 + k] = h.at[k], x[5 + k] = h.way[k];
}
float worn_condition(const Playing *p, Form who, Form item) { return p->game.story.condition(who, item); }
void worn_set(Playing *p, Form who, Form item, float left) { p->game.story.set_worn(who, item, left); }
int limbs_wields(const Playing *p, Form who) { return p->game.story.wields(who); }
float limbs_flinch(const Playing *p, Form who) {
    const Foe *f = minds_of(p->game, who);
    return f ? f->flinch : p->game.battle.arms.reels;
}
}
